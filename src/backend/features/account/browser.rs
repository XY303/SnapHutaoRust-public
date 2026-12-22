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
        let html = html.into();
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
        open::that(url)?;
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
