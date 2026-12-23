use super::*;
use crate::backend::features::account::{AccountService, model::*};
use gpui_component::tooltip::Tooltip;
use tokio::task::AbortHandle;

const FORM_KEYS: [&str; 6] = [
    "mobile",
    "sms-code",
    "os-account",
    "os-password",
    "os-code",
    "raw-cookie",
];
const PROVIDERS: [(&str, OverseaThirdPartyKind); 4] = [
    ("Google 账号登录", OverseaThirdPartyKind::Google),
    ("Apple ID 登录", OverseaThirdPartyKind::Apple),
    ("Facebook 登录", OverseaThirdPartyKind::Facebook),
    ("X / Twitter 登录", OverseaThirdPartyKind::Twitter),
];

#[derive(Default)]
pub struct Login {
    pub(super) add: bool,
    pub(super) os: bool,
    pub(super) tab: usize,
    pub(super) qr: Option<Arc<RenderImage>>,
    pub(super) message: String,
    show_hint: bool,
    session: u64,
    task: Option<AbortHandle>,
    qr_task: Option<AbortHandle>,
    mobile_action: String,
    cooldown: Option<Instant>,
    risk: Option<OverseaVerifyInfo>,
    provider: Option<(String, String)>,
    remove: String,
    auto_started: bool,
    pub(super) anchor: Option<Point<Pixels>>,
}
impl Login {
    fn cancel(&mut self) {
        self.session = self.session.wrapping_add(1);
        if let Some(job) = self.task.take() {
            job.abort()
        }
        if let Some(job) = self.qr_task.take() {
            job.abort()
        }
        self.qr = None;
        self.risk = None;
        self.provider = None;
        self.message.clear();
        self.mobile_action.clear();
        self.show_hint = false;
    }
}
impl Drop for Login {
    fn drop(&mut self) {
        self.cancel()
    }
}
fn cookie_hint(cookie: &str) -> (&'static str, bool) {
    if cookie.trim().is_empty() {
        return ("", false);
    }
    let fields = cookie
        .split(';')
        .filter_map(|part| part.trim().split_once('='))
        .filter(|(_, v)| !v.trim().is_empty())
        .map(|(k, _)| k.trim().to_ascii_lowercase())
        .collect::<HashSet<_>>();
    if !["stuid", "account_id", "account_id_v2", "ltuid", "ltuid_v2"]
        .iter()
        .any(|k| fields.contains(*k))
    {
        return ("缺少 stuid / account_id 字段", false);
    }
    if ![
        "stoken",
        "stoken_v2",
        "ltoken",
        "ltoken_v2",
        "cookie_token",
        "cookie_token_v2",
    ]
    .iter()
    .any(|k| fields.contains(*k))
    {
        return ("缺少 stoken / ltoken / cookie_token 字段", false);
    }
    ("已识别到账号 ID 与凭据字段", true)
}
impl Shell {
    pub(super) fn check_auto_sign(&mut self, cx: &mut Context<Self>) {
        if self.login.auto_started || !self.prefs.auto_sign || self.offline || self.users.is_empty()
        {
            return;
        }
        self.login.auto_started = true;
        let uids = self
            .users
            .iter()
            .flat_map(|user| user.game_accounts.iter().map(|a| a.uid.clone()))
            .collect::<Vec<_>>();
        self.job(
            "auto-sign",
            cx,
            move |a| async move {
                let mut result = vec![];
                let mut failed = 0;
                for uid in uids {
                    let status = match a.home.get_sign_in_status(uid.clone(), true).await {
                        Ok(status) if !status.signed_today => a.home.sign_in(uid, true).await,
                        other => other,
                    };
                    match status {
                        Ok(data) => result.push(data),
                        Err(_) => failed += 1,
                    }
                }
                Ok((result, failed))
            },
            |s, (statuses, failed), cx| {
                let total = statuses.len();
                if let Some(status) = statuses
                    .into_iter()
                    .find(|v| Some(&v.uid) == s.uid().as_ref())
                {
                    s.status_epoch += 1;
                    s.signed = status
                }
                s.toast(
                    format!("自动签到完成，已签到 {total} 个角色，失败 {failed} 个"),
                    cx,
                )
            },
        );
    }
    pub(super) fn open_accounts(&mut self, cx: &mut Context<Self>) {
        self.open(Dialog::Account);
        self.login.add = self.users.is_empty();
        if self.login.add {
            self.login_tab(false, 0, cx)
        }
        self.login.anchor = None;
    }
    pub(super) fn stop_login(&mut self) {
        self.login.cancel();
        for id in FORM_KEYS {
            self.inputs.remove(id);
        }
    }
    fn login_tab(&mut self, os: bool, tab: usize, cx: &mut Context<Self>) {
        self.stop_login();
        self.login.os = os;
        self.login.tab = tab;
        self.login.add = true;
        if !os && tab == 0 {
            self.qr_start(cx)
        }
    }
    fn logged_in(&mut self, cx: &mut Context<Self>) {
        self.stop_login();
        self.login.add = false;
        self.reload_users(cx);
        self.toast("账号登录成功", cx);
    }
    fn qr_start(&mut self, cx: &mut Context<Self>) {
        self.login.cancel();
        if self.offline {
            self.login.message = "离线预览，不请求登录二维码".into();
            return;
        }
        self.login.message = "正在生成二维码…".into();
        let api = self.api.account.clone();
        let rev = self.login.session;
        let task = tokio::spawn(async move { api.create_qr_login().await });
        self.login.qr_task = Some(task.abort_handle());
        cx.spawn(async move |weak, cx| {
            let Ok(result) = task.await else { return };
            let _ = weak.update(cx, |s, cx| {
                if s.login.session != rev {
                    return;
                }
                match result {
                    Ok(qr) => {
                        if let Ok(code) = qrcode::QrCode::new(qr.url.as_bytes()) {
                            let image = code
                                .render::<image::Rgba<u8>>()
                                .min_dimensions(360, 360)
                                .build();
                            s.login.qr = Some(media::frame(image));
                            s.login.message = "请使用米游社 App 扫描二维码".into();
                            s.poll_qr(qr.ticket, rev, cx)
                        } else {
                            s.login.message = "二维码生成失败".into()
                        }
                    }
                    Err(e) => s.login.message = e.to_string(),
                }
                cx.notify()
            });
        })
        .detach()
    }
    fn poll_qr(&mut self, ticket: String, rev: u64, cx: &mut Context<Self>) {
        let api = self.api.account.clone();
        let task = tokio::spawn(async move {
            tokio::time::sleep(Duration::from_secs(2)).await;
            (api.query_qr_login(ticket.clone()).await, ticket)
        });
        self.login.qr_task = Some(task.abort_handle());
        cx.spawn(async move |weak, cx| {
            let Ok((result, ticket)) = task.await else {
                return;
            };
            let _ = weak.update(cx, |s, cx| {
                if s.login.session != rev || s.dialog != Some(Dialog::Account) {
                    return;
                }
                match result.map(|r| r.status) {
                    Ok(QrLoginStatus::Confirmed) => s.logged_in(cx),
                    Ok(QrLoginStatus::Expired) => {
                        s.login.qr = None;
                        s.login.message = "二维码已过期，请点击刷新".into()
                    }
                    Ok(status) => {
                        if status == QrLoginStatus::Scanned {
                            s.login.message = "已扫码，请在手机端确认登录".into()
                        }
                        s.poll_qr(ticket, rev, cx);
                    }
                    Err(e) => {
                        s.login.qr = None;
                        s.login.message = e.to_string()
                    }
                }
                cx.notify();
            });
        })
        .detach()
    }
    /// Login requests are bound to the selected region and method. Changing either cancels
    /// the previous browser callback and discards credentials held by the form.
    fn auth<T: Send + 'static, F: Future<Output = AppResult<T>> + Send + 'static>(
        &mut self,
        cx: &mut Context<Self>,
        run: impl FnOnce(Arc<AccountService>) -> F,
        done: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        if self.offline {
            self.toast("当前为离线预览", cx);
            return;
        }
        if self.login.task.is_some() {
            return;
        }
        let rev = self.login.session;
        let task = tokio::spawn(run(self.api.account.clone()));
        self.login.task = Some(task.abort_handle());
        cx.spawn(async move |weak, cx| {
            let result = task
                .await
                .unwrap_or_else(|e| Err(AppError::internal(e.to_string())));
            let _ = weak.update(cx, |s, cx| {
                if s.login.session != rev {
                    return;
                }
                s.login.task = None;
                match result {
                    Ok(value) => done(s, value, cx),
                    Err(error) => s.toast(error.to_string(), cx),
                }
                cx.notify()
            });
        })
        .detach()
    }
    fn sms(&mut self, send: bool, cx: &mut Context<Self>) {
        let mobile = self.value("mobile", cx).trim().to_owned();
        let code = self.value("sms-code", cx).trim().to_owned();
        if mobile.is_empty() || (!send && code.is_empty()) {
            self.toast("请输入手机号与短信验证码", cx);
            return;
        }
        if send {
            if self.login.cooldown.is_some_and(|end| end > Instant::now()) {
                return;
            }
            self.auth(
                cx,
                move |api| async move {
                    let mut reply = api.create_login_captcha(mobile.clone(), None).await?;
                    if let Some(raw) = reply.aigis {
                        let proof = api.verify_geetest(raw, false).await?;
                        reply = api.create_login_captcha(mobile, Some(proof)).await?;
                    }
                    if reply.requires_captcha {
                        return Err(AppError::internal("人机验证未通过，请重试"));
                    }
                    Ok(reply.action_type)
                },
                |s, action, cx| {
                    s.login.mobile_action = action;
                    s.login.cooldown = Some(Instant::now() + Duration::from_secs(60));
                    s.refresh_cooldown(cx);
                    s.toast("验证码已发送", cx)
                },
            )
        } else {
            let action = if self.login.mobile_action.is_empty() {
                "login".into()
            } else {
                self.login.mobile_action.clone()
            };
            self.auth(
                cx,
                move |api| async move {
                    api.login_by_mobile_captcha(action, mobile, code, None)
                        .await
                },
                |s, _, cx| s.logged_in(cx),
            )
        }
    }
    fn refresh_cooldown(&self, cx: &Context<Self>) {
        if self.login.cooldown.is_some_and(|end| end > Instant::now())
            && self.dialog == Some(Dialog::Account)
        {
            Self::after(cx, 1000, |s, cx| s.refresh_cooldown(cx))
        }
    }
    fn third_party(&mut self, kind: OverseaThirdPartyKind, cx: &mut Context<Self>) {
        self.auth(
            cx,
            move |api| async move { api.open_third_party_login(kind).await },
            |s, pair, cx| {
                s.login.provider = Some(pair);
                s.overseas(None, cx)
            },
        )
    }
    fn overseas(&mut self, verify: Option<String>, cx: &mut Context<Self>) {
        let provider = self.login.provider.clone();
        let username = self.value("os-account", cx).trim().to_owned();
        let password = self.value("os-password", cx);
        if provider.is_none() && (username.is_empty() || password.is_empty()) {
            self.toast("请输入国际服账号与密码", cx);
            return;
        }
        self.auth(
            cx,
            move |api| async move {
                let result = if let Some((name, token)) = provider {
                    api.login_by_third_party_oversea(name, token, verify)
                        .await?
                } else {
                    let first = api
                        .login_by_password_oversea(
                            username.clone(),
                            password.clone(),
                            None,
                            verify.clone(),
                        )
                        .await?;
                    if let Some(raw) = first.aigis {
                        let proof = api.verify_geetest(raw, true).await?;
                        api.login_by_password_oversea(username, password, Some(proof), verify)
                            .await?
                    } else {
                        first
                    }
                };
                if let Some(raw) = result.verify {
                    return Ok(Some(api.parse_oversea_verify(raw).await?));
                }
                if result.requires_verify || result.user.is_none() {
                    return Err(AppError::internal("登录尚未完成，请重新验证"));
                }
                Ok(None)
            },
            |s, info, cx| {
                if let Some(info) = info {
                    s.login.risk = Some(info);
                    s.inputs.remove("os-code");
                    s.toast("需要邮箱验证，请发送并输入验证码", cx)
                } else {
                    s.logged_in(cx)
                }
            },
        )
    }
    fn email(&mut self, send: bool, cx: &mut Context<Self>) {
        let Some(info) = self.login.risk.clone() else {
            return;
        };
        if send {
            self.auth(
                cx,
                move |api| async move {
                    let mut r = api
                        .send_oversea_email_captcha(info.action_ticket.clone(), None)
                        .await?;
                    if let Some(raw) = r.aigis {
                        let proof = api.verify_geetest(raw, true).await?;
                        r = api
                            .send_oversea_email_captcha(info.action_ticket, Some(proof))
                            .await?;
                    }
                    if r.requires_captcha {
                        return Err(AppError::internal("请重新完成人机验证"));
                    }
                    Ok(())
                },
                |s, _, cx| s.toast("邮箱验证码已发送", cx),
            )
        } else {
            let code = self.value("os-code", cx).trim().to_owned();
            if code.is_empty() {
                self.toast("请输入邮箱验证码", cx);
                return;
            }
            self.auth(
                cx,
                move |api| async move {
                    api.submit_oversea_email_captcha(info.action_ticket, code, info.risk_ticket)
                        .await
                },
                |s, verify, cx| s.overseas(Some(verify), cx),
            )
        }
    }
    fn cookie_login(&mut self, cx: &mut Context<Self>) {
        let cookie = self.value("raw-cookie", cx);
        let (msg, ok) = cookie_hint(&cookie);
        if !ok {
            self.toast(
                if msg.is_empty() {
                    "请粘贴 Cookie"
                } else {
                    msg
                },
                cx,
            );
            return;
        }
        let os = self.login.os;
        self.auth(
            cx,
            move |a| async move { a.add_user_by_cookie(cookie, Some(os)).await },
            |s, _, cx| s.logged_in(cx),
        )
    }
    pub(super) fn account_dialog(
        &mut self,
        d: Dialog,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.paint;
        if d == Dialog::RemoveUser {
            let aid = self.login.remove.clone();
            return self.confirm(
                "移除账号",
                &format!("移除通行证 {aid} 及关联角色的本地数据？祈愿档案将保留。"),
                "移除",
                cx,
                move |s, cx| {
                    let aid = aid.clone();
                    s.job(
                        "remove-user",
                        cx,
                        move |a| async move { a.account.remove_user(aid).await },
                        |s, _, cx| {
                            s.reload_users(cx);
                            s.toast("已移除账号", cx)
                        },
                    )
                },
            );
        }
        if !self.login.add {
            return self.account_menu(w, cx);
        }
        let os = self.login.os;
        let tab = self.login.tab;
        let column = || {
            p.inset()
                .items_center()
                .p(px(7.))
                .gap(px(8.))
                .w(px(60.))
                .flex_none()
        };
        let option = |id: &'static str, i: usize, active: bool, help: &'static str| {
            center()
                .id((id, i))
                .size(px(44.))
                .rounded(px(6.))
                .cursor_pointer()
                .border_1()
                .border_color(if active {
                    p.outline
                } else {
                    transparent_black()
                })
                .when(active, |b| b.bg(p.tint))
                .relative()
                .child(HoverTint(p.hover, 7.))
                .tooltip(move |w, cx| Tooltip::new(help).build(w, cx))
        };
        let mut regions = column();
        for (i, label) in ["国服 (米游社)", "国际服 (HoYoLAB)"]
            .into_iter()
            .enumerate()
        {
            regions = regions.child(
                option("region", i, os == (i == 1), label)
                    .child(picture(
                        if i == 0 {
                            "icons/cn.svg"
                        } else {
                            "icons/os.svg"
                        },
                        28.,
                    ))
                    .on_click(act(cx, move |s, _, cx| {
                        if s.login.os != (i == 1) {
                            s.login_tab(i == 1, 0, cx)
                        }
                    })),
            )
        }
        let mut methods = column();
        let icons = if os {
            [
                ("lock", "邮箱密码"),
                ("globe", "第三方登录"),
                ("cookie", "Cookie / SToken"),
            ]
        } else {
            [
                ("qr-code", "米游社扫码"),
                ("smartphone", "短信验证码"),
                ("cookie", "Cookie / SToken"),
            ]
        };
        for (i, (icon, label)) in icons.into_iter().enumerate() {
            methods = methods.child(
                option("method", i, i == tab, label)
                    .child(glyph(icon, 20.).text_color(p.sub))
                    .on_click(act(cx, move |s, _, cx| {
                        if s.login.tab != i {
                            s.login_tab(os, i, cx)
                        }
                    })),
            )
        }
        let stage = self.login_stage(w, cx);
        let body = row(12.)
            .items_stretch()
            .min_h(px(264.))
            .child(regions)
            .child(methods)
            .child(p.inset().p(px(16.)).justify_center().flex_1().child(stage));
        let footer = row(8.)
            .w_full()
            .when(!self.users.is_empty(), |r| {
                r.child(
                    p.base("back-to-users", false)
                        .child(glyph("arrow-left", 14.))
                        .child("返回账号列表")
                        .on_click(act(cx, |s, _, _| {
                            s.stop_login();
                            s.login.add = false
                        })),
                )
            })
            .child(space())
            .child(
                p.button("close-login", "关闭")
                    .on_click(act(cx, |s, _, _| s.close())),
            );
        self.modal("添加米哈游 / HoYoLAB 账号", 714., body, footer, cx)
    }
    fn login_stage(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.paint;
        let os = self.login.os;
        let tab = self.login.tab;
        let busy = self.login.task.is_some();
        let mut stage = col(12.).justify_center();
        if let Some(info) = self.login.risk.clone() {
            let code = self.input("os-code", "6 位邮箱验证码", "", false, w, cx);
            stage = stage
                .child(p.badge(format!("安全风险验证：{}", info.email), p.warn))
                .child(
                    row(8.).child(div().flex_1().child(code)).child(
                        p.button("email-send", "发送验证码")
                            .on_click(act(cx, |s, _, cx| s.email(true, cx))),
                    ),
                )
                .child(
                    row(8.)
                        .child(
                            p.button("back-login", "返回")
                                .on_click(act(cx, |s, _, _| s.login.risk = None)),
                        )
                        .child(space())
                        .child(
                            p.primary(
                                "os-submit",
                                if busy {
                                    "验证中…"
                                } else {
                                    "验证并登录"
                                },
                            )
                            .on_click(act(cx, |s, _, cx| s.email(false, cx))),
                        ),
                );
        } else if tab == 2 {
            let hint = if os {
                "粘贴 HoYoLAB Cookie (ltuid_v2=…; ltoken_v2=…)"
            } else {
                "粘贴米游社 Cookie (stuid=…; stoken=…; mid=…)"
            };
            let input = self
                .input("raw-cookie", hint, "", true, w, cx)
                .h(px(68.))
                .mask_toggle();
            let (msg, ok) = cookie_hint(&self.value("raw-cookie", cx));
            stage = stage
                .child(input)
                .when(!msg.is_empty(), |r| {
                    r.child(text(msg, 12.).text_color(if ok { p.ok } else { p.warn }))
                })
                .child(
                    row(8.)
                        .child(
                            p.small(
                                "cookie-hint",
                                if self.login.show_hint {
                                    "收起格式说明"
                                } else {
                                    "查看格式说明"
                                },
                            )
                            .on_click(act(cx, |s, _, _| s.login.show_hint = !s.login.show_hint)),
                        )
                        .child(space())
                        .child(
                            p.primary(
                                "cookie-import",
                                if busy {
                                    "验证中…"
                                } else {
                                    "导入并验证"
                                },
                            )
                            .on_click(act(cx, |s, _, cx| s.cookie_login(cx))),
                        ),
                );
            if self.login.show_hint {
                stage=stage.child(p.note("支持包含 stuid / account_id 与 stoken / ltoken / cookie_token 的分号分隔 Cookie 字符串。国服仅需 stuid + stoken + mid 即可自动换取完整凭据。"))
            }
        } else if !os && tab == 0 {
            stage = stage.items_center().gap(px(8.));
            if let Some(qr) = &self.login.qr {
                stage = stage.child(picture(qr.clone(), 185.))
            }
            let message = if self.login.message.is_empty() {
                "等待扫码".into()
            } else {
                self.login.message.clone()
            };
            stage = stage.child(
                row(8.)
                    .child(p.badge(
                        message,
                        if self.login.qr.is_none() {
                            p.warn
                        } else {
                            p.accent_text
                        },
                    ))
                    .child(
                        p.icon("new-qr", "refresh", 28.)
                            .on_click(act(cx, |s, _, cx| s.qr_start(cx))),
                    ),
            );
        } else if !os {
            let mobile = self.input("mobile", "输入中国大陆手机号 (+86)", "", false, w, cx);
            let code = self.input("sms-code", "6 位短信验证码", "", false, w, cx);
            let remaining = self.login.cooldown.map_or(0, |end| {
                end.saturating_duration_since(Instant::now())
                    .as_secs_f32()
                    .ceil() as u32
            });
            stage = stage
                .child(mobile)
                .child(
                    row(8.).child(div().flex_1().child(code)).child(
                        p.button(
                            "sms-request",
                            if remaining > 0 {
                                format!("{remaining}s 后重发")
                            } else {
                                "发送验证码".into()
                            },
                        )
                        .when(remaining > 0, |b| b.opacity(0.5))
                        .on_click(act(cx, |s, _, cx| s.sms(true, cx))),
                    ),
                )
                .child(
                    p.primary("sms-submit", if busy { "登录中…" } else { "确认登录" })
                        .on_click(act(cx, |s, _, cx| s.sms(false, cx))),
                );
        } else if tab == 0 {
            let name = self.input("os-account", "HoYoLAB 邮箱或用户名", "", false, w, cx);
            let password = self
                .input("os-password", "密码", "", true, w, cx)
                .mask_toggle();
            stage = stage.child(name).child(password).child(
                p.primary(
                    "password-login",
                    if busy {
                        "登录中…"
                    } else {
                        "登录国际服账号"
                    },
                )
                .on_click(act(cx, |s, _, cx| s.overseas(None, cx))),
            );
        } else {
            stage = stage.child(p.note(if busy {
                "请在系统浏览器中完成验证，返回后会继续登录。"
            } else {
                "点击下方渠道将在系统浏览器中打开官方登录页："
            }));
            for (name, provider) in PROVIDERS {
                stage = stage.child(
                    p.button(name, name)
                        .on_click(act(cx, move |s, _, cx| s.third_party(provider, cx))),
                );
            }
        }
        stage.when(
            busy || self.login.message == "正在生成二维码…",
            |b| b.relative().child(shimmer("login-loading")),
        )
    }
    fn account_menu(&self, w: &Window, cx: &Context<Self>) -> Div {
        let p = self.paint;
        let count: usize = self.users.iter().map(|u| u.game_accounts.len()).sum();
        let head = row(8.)
            .px(px(12.))
            .h(px(46.))
            .flex_none()
            .border_b_1()
            .border_color(p.line)
            .child(strong("账号与角色", 14.))
            .child(p.hint(format!("{count} 个角色")))
            .child(space())
            .child(
                p.icon("add-user", "plus", 28.)
                    .bg(p.tint)
                    .on_click(act(cx, |s, _, cx| s.login_tab(false, 0, cx))),
            );
        let mut body = col(10.)
            .p(px(10.))
            .min_h_0()
            .max_h(px(420.))
            .id("account-scroll")
            .overflow_y_scroll();
        if self.users.is_empty() {
            body = body.child(
                col(8.)
                    .p(px(12.))
                    .items_center()
                    .child(p.badge("旅", p.accent_text))
                    .child(strong("尚未登录米哈游 / HoYoLAB 账号", 13.))
                    .child(p.note("登录后可同步祈愿记录、查看实时便笺、进行米游社每日签到"))
                    .child(
                        p.primary("first-account", "立即添加账号")
                            .on_click(act(cx, |s, _, cx| s.login_tab(false, 0, cx))),
                    ),
            );
        }
        for (index, user) in self.users.iter().enumerate() {
            let aid = user.aid.clone();
            let delete = aid.clone();
            let header = row(6.)
                .child(
                    center()
                        .size(px(30.))
                        .rounded_full()
                        .bg(p.tint)
                        .child(user.nickname.chars().next().unwrap_or('旅').to_string()),
                )
                .child(
                    col(1.)
                        .flex_1()
                        .child(
                            row(6.)
                                .child(strong(user.nickname.clone(), 13.).truncate())
                                .child(p.badge(
                                    if user.is_oversea {
                                        "国际服"
                                    } else {
                                        "国服"
                                    },
                                    p.sub,
                                )),
                        )
                        .child(p.hint(format!("通行证 ID：{}", user.aid))),
                )
                .child(p.icon(("user-sync", index), "refresh", 28.).on_click(act(
                    cx,
                    move |s, _, cx| {
                        let aid = aid.clone();
                        s.job(
                            "sync-user",
                            cx,
                            move |a| async move { a.account.refresh_user(aid).await },
                            |s, _, cx| {
                                s.reload_users(cx);
                                s.toast("角色列表已更新", cx)
                            },
                        )
                    },
                )))
                .child(p.icon(("user-remove", index), "trash", 28.).on_click(act(
                    cx,
                    move |s, _, _| {
                        s.login.remove = delete.clone();
                        s.open(Dialog::RemoveUser)
                    },
                )));
            let mut group = col(6.).flex_none().child(header);
            for role in &user.game_accounts {
                let uid = role.uid.clone();
                group = group.child(
                    row(6.)
                        .id(format!("role-{uid}"))
                        .p(px(9.))
                        .bg(if role.is_active { p.tint } else { p.inset })
                        .rounded(px(7.))
                        .cursor_pointer()
                        .relative()
                        .child(HoverTint(p.hover, 7.))
                        .child(
                            col(2.)
                                .flex_1()
                                .child(strong(role.nickname.clone(), 13.))
                                .child(p.hint(format!(
                                    "UID {uid} · {} · Lv.{}",
                                    daily::region(&role.region),
                                    role.level
                                ))),
                        )
                        .when(role.is_active, |b| {
                            b.child(glyph("check", 16.).text_color(p.accent_text))
                        })
                        .on_click(act(cx, move |s, _, cx| {
                            if s.uid().as_ref() != Some(&uid) {
                                s.switch_uid(uid.clone(), cx)
                            }
                            s.close()
                        })),
                );
            }
            body = body.child(group)
        }
        let foot = row(8.)
            .h(px(45.))
            .px(px(12.))
            .flex_none()
            .bg(p.inset)
            .child(glyph("calendar-check", 15.))
            .child(p.note("启动自动签到"))
            .child(space())
            .child(
                self.toggle("auto-sign", self.prefs.auto_sign, cx, |s, on, cx| {
                    s.prefs.auto_sign = on;
                    s.save();
                    s.login.auto_started = false;
                    if on {
                        s.check_auto_sign(cx)
                    } else {
                        s.toast("已关闭启动自动签到", cx)
                    }
                }),
            );
        let open = self.dialog_fade.value();
        let mut menu = col(0.)
            .absolute()
            .w(px(340.))
            .max_h(relative(0.96))
            .bg(p.pop)
            .rounded(px(14.))
            .border_1()
            .border_color(p.border)
            .occlude()
            .shadow_lg()
            .overflow_hidden()
            .child(head)
            .child(body)
            .child(foot);
        if let Some(anchor) = self.login.anchor {
            let x = f32::from(anchor.x);
            let y = f32::from(anchor.y);
            menu = menu.left(px(x
                .min(f32::from(w.viewport_size().width) - 360.)
                .max(12.)));
            if y < 240. {
                menu = menu.top(px((y - 18.).max(12.)))
            } else {
                menu = menu.bottom(px(f32::from(w.viewport_size().height) - y + 16.))
            }
        } else {
            menu = menu
                .left(px(if self.prefs.pinned || self.nav.temporary {
                    228.
                } else {
                    72.
                }))
                .bottom(px(65.))
        }
        menu = menu.w(px(340. * (0.975 + 0.025 * open))).opacity(open);
        menu
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn cookie_fields() {
        assert!(!cookie_hint("account_id=;stoken=x").1);
        assert!(cookie_hint("ltuid_v2=123; ltoken_v2=a=b").1);
        assert!(!cookie_hint("no_account_id=123;stoken=x").1);
    }
}

#[cfg(feature = "visual-tests")]
impl Login {
    pub(super) fn preview_verify(&mut self) {
        self.add = true;
        self.os = true;
        self.tab = 0;
        self.risk = Some(OverseaVerifyInfo {
            email: "t***@example.com".into(),
            risk_ticket: String::new(),
            action_ticket: String::new(),
        });
    }
}
