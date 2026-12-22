//! Single-use loopback callback shared by the external browser login flows.
use crate::backend::core::{AppError, AppResult, hoyolab::random_alnum};
use axum::{
    Router,
    extract::DefaultBodyLimit,
    http::{HeaderMap, StatusCode},
    response::Html,
    routing::{get, post},
};
use tokio::{
    net::TcpListener,
    sync::mpsc,
    time::{Duration, timeout},
};

pub(super) struct Callback {
    pub url: String,
    listener: TcpListener,
    origin: String,
    path: String,
}

impl Callback {
    pub async fn bind() -> AppResult<Self> {
        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let origin = format!("http://{}", listener.local_addr()?);
        let path = format!("/{}/", random_alnum(40));
        Ok(Self {
            url: format!("{origin}{path}"),
            listener,
            origin,
            path,
        })
    }

    pub async fn geetest(html: String) -> AppResult<String> {
        let callback = Self::bind().await?;
        let url = callback.url.clone();
        callback.wait(&url, html).await
    }

    pub async fn wait(self, url: &str, html: impl Into<String>) -> AppResult<String> {
        self.wait_with(html.into(), || open::that(url)).await
    }

    async fn wait_with(
        self,
        html: String,
        open: impl FnOnce() -> std::io::Result<()>,
    ) -> AppResult<String> {
        let (tx, mut rx) = mpsc::channel(1);
        let origin = self.origin;
        let app = Router::new()
            .route(
                &self.path,
                get(move || async move {
                    (
                        [
                            ("Cache-Control", "no-store"),
                            ("Referrer-Policy", "no-referrer"),
                            ("X-Frame-Options", "DENY"),
                        ],
                        Html(html),
                    )
                }),
            )
            .route(
                &format!("{}submit", self.path),
                post(move |headers: HeaderMap, body: String| async move {
                    if headers.get("origin").and_then(|v| v.to_str().ok()) != Some(&origin)
                        || body.trim().is_empty()
                    {
                        return StatusCode::FORBIDDEN;
                    }
                    if tx.try_send(body).is_ok() {
                        StatusCode::OK
                    } else {
                        StatusCode::CONFLICT
                    }
                }),
            )
            .layer(DefaultBodyLimit::max(32 * 1024));
        let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
        tokio::spawn(async move {
            let _ = axum::serve(self.listener, app)
                .with_graceful_shutdown(async {
                    let _ = stopped.await;
                })
                .await;
        });
        open()?;
        let response = timeout(Duration::from_secs(180), rx.recv())
            .await
            .ok()
            .flatten();
        drop(stop);
        response.ok_or_else(|| AppError::internal("浏览器验证超时，请重试"))
    }
}

pub(super) const OAUTH: &str = r#"<!doctype html><meta charset="utf-8"><title>胡桃工具箱</title>
<p id="message">等待登录结果…</p><script>
const token = new URLSearchParams(location.search).get('token') || new URLSearchParams(location.hash.slice(1)).get('token');
history.replaceState(null, '', location.pathname);
const message = document.getElementById('message');
if(token) fetch('submit', {method:'POST', body:token}).then(r => {
message.textContent = r.ok ? '授权已提交，请返回胡桃。' : '授权失效，请重试。';
}).catch(() => message.textContent='连接已断开。');
else message.textContent='没有收到授权结果，请返回胡桃并选择其他登录方式。';
</script>"#;

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn browser_callback_accepts_scoped_response_without_a_real_login() {
        let handler = Callback::bind().await.unwrap();
        let origin = handler.origin.clone();
        let url = handler.url.clone();
        let response = tokio::spawn(handler.wait_with("verification page".to_string(), || Ok(())));
        let client = reqwest::Client::builder().no_proxy().build().unwrap();
        let page = client.get(&url).send().await.unwrap();
        assert_eq!(page.status(), StatusCode::OK);
        assert_eq!(page.headers()["cache-control"], "no-store");
        assert_eq!(page.text().await.unwrap(), "verification page");
        let submit = format!("{url}submit");
        let missing = client.post(&submit).body("ignored").send().await.unwrap();
        assert_eq!(missing.status(), StatusCode::FORBIDDEN);
        let accepted = client
            .post(submit)
            .header("origin", origin)
            .body("verified")
            .send()
            .await
            .unwrap();
        assert_eq!(accepted.status(), StatusCode::OK);
        assert_eq!(response.await.unwrap().unwrap(), "verified");
    }

    #[tokio::test]
    async fn cancelled_browser_session_releases_listener() {
        let callback = Callback::bind().await.unwrap();
        let addr = callback.listener.local_addr().unwrap();
        let task = tokio::spawn(callback.wait_with(String::new(), || Ok(())));
        tokio::task::yield_now().await;
        task.abort();
        let _ = task.await;
        for _ in 0..30 {
            if TcpListener::bind(addr).await.is_ok() {
                return;
            }
            tokio::time::sleep(Duration::from_millis(10)).await;
        }
        panic!("session listener remained open");
    }
}
