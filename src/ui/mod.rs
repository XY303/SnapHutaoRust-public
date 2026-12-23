use crate::backend::{core::events::Event, features::Services};
use gpui::{prelude::*, *};
use rust_embed::RustEmbed;
use std::{borrow::Cow, sync::Arc};

#[derive(RustEmbed)]
#[folder = "resources/ui/"]
struct Assets;

impl AssetSource for Assets {
    fn load(&self, path: &str) -> anyhow::Result<Option<Cow<'static, [u8]>>> {
        if let Some(file) = Self::get(path) {
            return Ok(Some(file.data));
        }
        gpui_kit_assets::Assets.load(path)
    }
    fn list(&self, path: &str) -> anyhow::Result<Vec<SharedString>> {
        Ok(Self::iter()
            .filter(|s| s.starts_with(path))
            .map(|s| s.into_owned().into())
            .collect())
    }
}

pub fn run(services: Arc<Services>, rx: async_channel::Receiver<Event>, offline: bool) {
    gpui_platform::application()
        .with_assets(Assets)
        .run(move |cx| {
            gpui_component::init(cx);
            cx.set_global(media::Library(
                services.clone(),
                offline,
                Default::default(),
            ));
            let min = size(px(1150.), px(682.));
            let bounds = Bounds::centered(None, min, cx);
            cx.on_window_closed(|cx, _| {
                if cx.windows().is_empty() {
                    cx.quit();
                }
            })
            .detach();
            cx.open_window(
                WindowOptions {
                    window_bounds: Some(WindowBounds::Windowed(bounds)),
                    titlebar: Some(TitlebarOptions {
                        title: Some("Snap Hutao · 胡桃工具箱".into()),
                        appears_transparent: true,
                        ..Default::default()
                    }),
                    window_min_size: Some(min),
                    ..Default::default()
                },
                move |window, cx| {
                    #[cfg(windows)]
                    touch::install(window, cx);
                    let view = cx.new(|cx| Shell::new(services, rx, offline, window, cx));
                    cx.new(|cx| gpui_component::Root::new(view, window, cx))
                },
            )
            .detach_and_log_err(cx);
            cx.activate(true);
        });
}

mod account;
mod characters;
mod daily;
mod gacha;
mod home;
mod launch;
mod media;
mod motion;
mod notifications;
mod settings;
mod shell;
mod state;
#[cfg(windows)]
mod touch;
#[cfg(windows)]
mod video;
#[cfg(feature = "visual-tests")]
mod visual;
mod widgets;
mod wiki;
use crate::backend::{
    core::{
        AppError, AppResult,
        config::{AppConfig, NotificationPosition, Theme},
        store,
    },
    features::{
        account::model::{GameAccount, MihoyoUser},
        daily_note::model::DailyNote,
        home::model::{Announcement, LauncherBackground, SignInStatus},
        launch_game::model::{GameInstallation, LaunchOptions},
    },
};
use gpui_component::{
    ThemeMode,
    input::{Input, InputEvent, InputState},
};
use motion::*;
use state::*;
use std::{
    collections::{HashMap, HashSet},
    future::Future,
    time::{Duration, Instant},
};
use widgets::*;

struct Shell {
    #[cfg(windows)]
    video: video::Player,
    api: Arc<Services>,
    offline: bool,
    config: AppConfig,
    prefs: Preferences,
    paint: Paint,
    menu: Option<Choices>,
    cache_bytes: u64,
    wiki: wiki::Wiki,
    copied: bool,
    feedback: Vec<crate::backend::features::feedback::model::ServerStatus>,
    page_since: Instant,
    login: account::Login,
    characters: characters::Characters,
    launch: launch::Launch,
    daily: daily::Daily,
    gacha: gacha::ArchiveView,
    home: home::Home,
    users: Vec<MihoyoUser>,
    accounts_epoch: u64,
    status_epoch: u64,
    notes: Vec<DailyNote>,
    signed: SignInStatus,
    installation: Option<GameInstallation>,
    options: LaunchOptions,
    announcements: Vec<Announcement>,
    backgrounds: Vec<LauncherBackground>,
    page: Page,
    next: Option<Page>,
    page_fade: Tween,
    dialog: Option<Dialog>,
    dialog_fade: Tween,
    nav: Reveal,
    rail: Reveal,
    theme_swap: Tween,
    pin_swap: Tween,
    inset: Tween,
    ambient: Tween,
    notices: notifications::Notices,
    busy: HashSet<&'static str>,
    inputs: HashMap<&'static str, Entity<InputState>>,
    sections: HashMap<&'static str, Tween>,
    scroll: HashMap<Page, ScrollHandle>,
    focus: FocusHandle,
}
impl Shell {
    fn new(
        api: Arc<Services>,
        rx: async_channel::Receiver<Event>,
        offline: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let config = api.ctx.config().get();
        let mut prefs: Preferences =
            store::load_json_or_default(&api.ctx.paths().data_dir.join("gpui.json"))
                .unwrap_or_default();
        prefs.sanitize();
        let light = config.theme == Theme::Light;
        apply_theme(light, window, cx);
        let mut s = Self {
            #[cfg(windows)]
            video: Default::default(),
            page: Page::Home,
            next: None,
            page_fade: Tween::fixed(1.),
            dialog: None,
            dialog_fade: Tween::fixed(0.),
            nav: Reveal::new(prefs.pinned),
            rail: Reveal::new(!prefs.collapse),
            theme_swap: Tween::fixed(1.),
            pin_swap: Tween::fixed(1.),
            inset: Tween::fixed(if prefs.pinned { 1. } else { 0. }),
            ambient: Tween::fixed(0.),
            menu: None,
            cache_bytes: 0,
            wiki: wiki::Wiki::default(),
            copied: false,
            feedback: vec![],
            page_since: Instant::now(),
            login: Default::default(),
            characters: Default::default(),
            launch: Default::default(),
            daily: Default::default(),
            gacha: Default::default(),
            home: home::Home::default(),
            paint: Paint::new(light),
            config,
            prefs,
            api,
            offline,
            users: vec![],
            accounts_epoch: 0,
            status_epoch: 0,
            notes: vec![],
            signed: Default::default(),
            installation: None,
            options: Default::default(),
            announcements: vec![],
            backgrounds: vec![],
            notices: Default::default(),
            busy: Default::default(),
            inputs: Default::default(),
            sections: Default::default(),
            scroll: Default::default(),
            focus: cx.focus_handle(),
        };
        window.focus(&s.focus, cx);
        s.apply_material(window);
        #[cfg(windows)]
        cx.observe_window_activation(window, |s, w, cx| {
            if !w.is_window_active() {
                s.video.stop()
            }
            cx.notify();
        })
        .detach();
        #[cfg(windows)]
        cx.observe_window_visibility(window, |s, v, _, cx| {
            if !v.is_visible() {
                s.video.stop()
            }
            cx.notify()
        })
        .detach();

        cx.spawn(async move |weak, cx| {
            while let Ok(event) = rx.recv().await {
                if weak.update(cx, |s, cx| s.event(event, cx)).is_err() {
                    break;
                }
            }
        })
        .detach();
        s.reload_users(cx);
        s.load_home(cx);
        s.load_notify(cx);
        #[cfg(feature = "visual-tests")]
        if offline {
            s.visual_checks(window, cx)
        }
        s
    }
    fn event(&mut self, (name, value): Event, cx: &mut Context<Self>) {
        match name {
            "game://island-error" => {
                self.launch.error = value["message"]
                    .as_str()
                    .unwrap_or("游戏运行错误")
                    .to_string();
                self.toast(self.launch.error.clone(), cx)
            }
            "game://island-status" => {
                self.launch.status = if value["connected"] == true {
                    self.launch.error.clear();
                    format!("已连接 (PID: {} · UID: {})", value["pid"], value["uid"])
                } else {
                    String::new()
                };
                cx.notify();
            }
            _ => {}
        }
    }
    fn active(&self) -> Option<&GameAccount> {
        self.users
            .iter()
            .flat_map(|u| u.game_accounts.iter())
            .find(|a| a.is_active)
    }
    fn uid(&self) -> Option<String> {
        self.active().map(|a| a.uid.clone())
    }
    fn reload_users(&mut self, cx: &mut Context<Self>) {
        // A completed login or switch can race an earlier startup read.
        // Let the newest read win rather than suppressing it as a duplicate.
        self.accounts_epoch += 1;
        let epoch = self.accounts_epoch;
        let api = self.api.clone();
        let task = tokio::spawn(async move {
            Ok::<_, AppError>((
                api.account.list_users().await?,
                api.daily_note.list().await?,
            ))
        });
        cx.spawn(async move |weak, cx| {
            let result = task
                .await
                .unwrap_or_else(|e| Err(AppError::internal(e.to_string())));
            let _ = weak.update(cx, |s, cx| {
                if s.accounts_epoch != epoch {
                    return;
                }
                let (users, notes) = match result {
                    Ok(v) => v,
                    Err(e) => {
                        s.error(e, cx);
                        return;
                    }
                };
                let prev = s.uid();
                s.users = users;
                s.notes = notes;
                if prev != s.uid() {
                    s.signed = Default::default();
                    s.home.pools.clear();
                    s.characters = Default::default();
                    s.daily.reset_selection();
                    if s.page == Page::Characters {
                        s.load_characters(false, cx)
                    }
                    s.gacha.follow_uid(s.uid());
                    if s.page == Page::Gacha && !s.busy.contains("refresh-gacha") {
                        s.load_archive(s.uid(), cx)
                    }
                }
                s.refresh_summary(cx);
                s.check_auto_sign(cx);
                cx.notify();
            });
        })
        .detach();
    }
    fn refresh_summary(&mut self, cx: &mut Context<Self>) {
        self.status_epoch += 1;
        let Some(uid) = self.uid() else { return };
        let epoch = self.status_epoch;
        let gacha = self.api.gacha_log.clone();
        let requested = uid.clone();
        let task = tokio::spawn(async move { gacha.get_statistics(requested).await });
        cx.spawn(async move |weak, cx| {
            if let Ok(Ok(stats)) = task.await {
                let _ = weak.update(cx, |s, cx| {
                    if s.uid().as_deref() != Some(&stats.uid) {
                        return;
                    }
                    s.home.pools = stats.pools;
                    cx.notify();
                });
            }
        })
        .detach();
        if self.offline {
            return;
        }
        let api = self.api.home.clone();
        let task = tokio::spawn(async move { api.get_sign_in_status(uid, false).await });
        cx.spawn(async move |weak, cx| {
            if let Ok(Ok(status)) = task.await {
                let _ = weak.update(cx, |s, cx| {
                    if s.status_epoch == epoch && s.uid().as_ref() == Some(&status.uid) {
                        s.signed = status;
                        cx.notify()
                    }
                });
            }
        })
        .detach();
    }
    /// Service futures run on Tokio; only this completion closure touches the GPUI entity.
    fn job<T: Send + 'static, F: Future<Output = AppResult<T>> + Send + 'static>(
        &mut self,
        key: &'static str,
        cx: &mut Context<Self>,
        op: impl FnOnce(Arc<Services>) -> F,
        done: impl FnOnce(&mut Self, T, &mut Context<Self>) + 'static,
    ) {
        self.request(key, cx, op, move |s, result, cx| match result {
            Ok(data) => done(s, data, cx),
            Err(e)
                if !matches!(
                    key,
                    "sign-status" | "announcements" | "background" | "detect"
                ) =>
            {
                s.error(e, cx)
            }
            Err(e) => log::debug!("{key}: {e}"),
        });
    }
    fn request<T: Send + 'static, F: Future<Output = AppResult<T>> + Send + 'static>(
        &mut self,
        key: &'static str,
        cx: &mut Context<Self>,
        op: impl FnOnce(Arc<Services>) -> F,
        done: impl FnOnce(&mut Self, AppResult<T>, &mut Context<Self>) + 'static,
    ) {
        if !self.busy.insert(key) {
            return;
        }
        cx.notify();
        let job = tokio::spawn(op(self.api.clone()));
        cx.spawn(async move |weak, cx| {
            let result = job
                .await
                .unwrap_or_else(|e| Err(AppError::internal(e.to_string())));
            let _ = weak.update(cx, |s, cx| {
                s.busy.remove(key);
                done(s, result, cx);
                cx.notify()
            });
        })
        .detach();
    }
    fn after(cx: &Context<Self>, ms: u64, f: impl FnOnce(&mut Self, &mut Context<Self>) + 'static) {
        cx.spawn(async move |weak, cx| {
            cx.background_executor()
                .timer(Duration::from_millis(ms))
                .await;
            let _ = weak.update(cx, |s, cx| {
                f(s, cx);
                cx.notify()
            });
        })
        .detach();
    }
    fn save(&self) {
        if let Err(err) = store::save_json(
            &self.api.ctx.paths().data_dir.join("gpui.json"),
            &self.prefs,
        ) {
            log::error!("保存界面设置失败：{err}")
        }
    }
    fn save_config(&mut self, cx: &mut Context<Self>) {
        let c = &self.config;
        match self.api.ctx.config().update(|config| {
            config.elevate_on_startup = c.elevate_on_startup;
            config.theme = c.theme;
            config.notification_position = c.notification_position;
            config.game.announcement_region = c.game.announcement_region.clone();
        }) {
            Ok(config) => self.config = config,
            Err(e) => self.error(e, cx),
        }
    }
    fn input(
        &mut self,
        id: &'static str,
        hint: &str,
        value: &str,
        secret: bool,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Input {
        let state = self.inputs.entry(id).or_insert_with(|| {
            let input = cx.new(|c| {
                InputState::new(w, c)
                    .placeholder(hint.to_owned())
                    .default_value(value.to_owned())
                    .masked(secret)
            });
            cx.subscribe(&input, move |s, _, event: &InputEvent, cx| match event {
                InputEvent::Change => {
                    if id == "install-dir" {
                        s.launch.package.invalidate()
                    }
                    cx.notify()
                }
                InputEvent::Blur | InputEvent::PressEnter { .. } => s.numeric_change(id, cx),
                _ => {}
            })
            .detach();
            input
        });
        Input::new(state)
    }
    fn value(&self, id: &str, cx: &App) -> String {
        self.inputs
            .get(id)
            .map(|i| i.read(cx).value().to_string())
            .unwrap_or_default()
    }
    fn open(&mut self, d: Dialog) {
        self.menu = None;
        self.dialog = Some(d);
        self.dialog_fade.go(1., 350);
        self.nav.generation += 1;
    }
    fn close(&mut self) {
        if self.dialog == Some(Dialog::Account) {
            self.stop_login()
        }
        self.menu = None;
        self.dialog_fade.go(0., 150);
        if self.nav.temporary && !self.prefs.pinned {
            self.nav.temporary = false;
            self.nav.progress.go(0., 250);
            self.nav.collapsed_at = Some(Instant::now());
        }
    }
    fn go(&mut self, page: Page, cx: &mut Context<Self>) {
        self.close();
        if self.page == page {
            self.next = None;
            self.ambient
                .go(if page == Page::Home { 0. } else { 1. }, 220);
            self.page_fade.go(1., 180);
            return;
        }
        self.next = Some(page);
        self.ambient
            .go(if page == Page::Home { 0. } else { 1. }, 400);
        self.page_fade.go(0., 150);
        self.load_page(page, cx);
    }
    fn hover_reveal(&mut self, side: bool, inside: bool, clicked: bool, cx: &mut Context<Self>) {
        if (if side {
            self.prefs.pinned
        } else {
            !self.prefs.collapse
        }) || self.dialog.is_some()
        {
            return;
        }
        let reveal = if side { &mut self.nav } else { &mut self.rail };
        if clicked && reveal.temporary {
            return;
        }
        let (generation, ms) = reveal.schedule(inside, clicked);
        Self::after(cx, ms, move |s, _| {
            if s.dialog.is_none() {
                (if side { &mut s.nav } else { &mut s.rail }).apply(generation)
            }
        })
    }
    fn theme(&mut self, w: &mut Window, cx: &mut Context<Self>) {
        let light = !self.paint.light;
        self.paint = Paint::sampled(light, self.home.accent);
        self.config.theme = if light { Theme::Light } else { Theme::Dark };
        self.theme_swap = Tween::fixed(0.);
        self.theme_swap.go(1., 200);
        apply_theme(light, w, cx);
        self.save_config(cx);
        self.toast(
            if light {
                "已切换至亮色主题"
            } else {
                "已切换至暗色主题"
            },
            cx,
        );
    }
    fn load_page(&mut self, page: Page, cx: &mut Context<Self>) {
        match page {
            Page::Characters => self.load_characters(false, cx),
            Page::Gacha => self.load_archive(None, cx),
            Page::Settings => self.job(
                "cache-stats",
                cx,
                |a| async move { a.app.get_cache_stats().await },
                |s, stats, _| s.cache_bytes = stats.total_bytes,
            ),
            Page::Feedback if !self.offline => self.job(
                "diagnostics",
                cx,
                |a| async move { a.feedback.check_servers().await },
                |s, data, _| s.feedback = data,
            ),
            _ => {}
        }
    }
    fn page_content(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        match self.page {
            Page::Characters => self.character_page(w, cx),
            Page::Launch => self.launch_page(w, cx),
            Page::Daily => self.daily_page(w, cx),
            Page::Gacha => self.gacha_page(w, cx),
            Page::Home => self.home_page(w, cx),
            Page::Settings => self.settings_page(w, cx),
            Page::Feedback => self.feedback_page(w, cx),
            Page::Avatars | Page::Weapons | Page::Monsters => self.wiki_page(w, cx),
        }
    }
    fn popup(&mut self, d: Dialog, w: &mut Window, cx: &mut Context<Self>) -> Div {
        match d {
            Dialog::Convert
            | Dialog::Risk
            | Dialog::Disclaimer
            | Dialog::Path
            | Dialog::Package => self.launch_dialog(d, w, cx),
            Dialog::Notify | Dialog::Webhook | Dialog::RemoveNote(_) => self.daily_dialog(d, w, cx),
            Dialog::Refresh | Dialog::Uigf => self.gacha_dialog(d, w, cx),
            Dialog::Announcement(index) => self.article(index, w, cx),
            Dialog::ClearCache => self.confirm(
                "清理缓存",
                "清理图像、动态背景及元数据缓存？祈愿记录将保留。",
                "清理缓存",
                cx,
                |s, cx| {
                    s.job(
                        "clear",
                        cx,
                        |a| async move { a.app.clear_cache().await },
                        |s, data, cx| {
                            s.cache_bytes = data.total_bytes;
                            s.toast("本地缓存已清理", cx);
                        },
                    );
                },
            ),
            Dialog::External => {
                const LINK: &str = "https://www.bilibili.com/toy/Komaniya";
                let body = format!(
                    "即将打开外部站点，该站点不由本工具开发者负责：更好的原神·狛荷屋\n{LINK}"
                );
                self.confirm("即将跳转外站", &body, "确认打开", cx, |s, cx| {
                    s.browse(LINK, cx)
                })
            }
            Dialog::Account | Dialog::RemoveUser => self.account_dialog(d, w, cx),
        }
    }
}
fn apply_theme(light: bool, w: &mut Window, cx: &mut App) {
    gpui_component::Theme::change(
        if light {
            ThemeMode::Light
        } else {
            ThemeMode::Dark
        },
        Some(w),
        cx,
    );
    gpui_component::Theme::update(cx, |theme| {
        theme.tokens.switch_thumb = Hsla::from(rgb(if light { 0xffffff } else { 0xcdd3de })).into();
    });
}
