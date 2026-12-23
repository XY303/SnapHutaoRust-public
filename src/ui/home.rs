use super::*;
use crate::backend::features::{gacha_log::model::PoolStatistics, home::model::AnnouncementKind};
use chrono::Datelike;

pub struct Home {
    pub(super) accent: Option<Hsla>,
    week: usize,
    tab: usize,
    wall: Option<Arc<RenderImage>>,
    ambient: Option<Arc<RenderImage>>,
    previous: Option<Arc<RenderImage>>,
    fade: Tween,
    pub pools: Vec<PoolStatistics>,
    revision: u64,
}
impl Default for Home {
    fn default() -> Self {
        Self {
            accent: None,
            week: chrono::Local::now().weekday().num_days_from_monday() as usize,
            tab: 0,
            wall: None,
            ambient: None,
            previous: None,
            fade: Tween::fixed(1.),
            pools: vec![],
            revision: 0,
        }
    }
}

impl Shell {
    pub(super) fn load_home(&mut self, cx: &mut Context<Self>) {
        self.job(
            "options",
            cx,
            |api| async move { api.launch_game.get_options().await },
            |s, data, _| s.options = data,
        );
        if self.offline {
            return;
        }
        self.detect(cx);
        self.news(cx);
        self.job(
            "background",
            cx,
            |api| async move { api.home.list_launcher_backgrounds().await },
            |s, data, cx| {
                s.backgrounds = data;
                if !s.backgrounds.is_empty() {
                    s.wallpaper(s.prefs.background.min(s.backgrounds.len() - 1), cx)
                }
            },
        );
    }
    pub(super) fn news(&mut self, cx: &mut Context<Self>) {
        if self.offline {
            return;
        }
        self.job(
            "announcements",
            cx,
            |api| async move { api.home.list_announcements(None).await },
            |s, data, _| s.announcements = data,
        );
    }
    pub(super) fn detect(&mut self, cx: &mut Context<Self>) {
        self.job(
            "detect",
            cx,
            |api| async move { api.launch_game.detect_installation().await },
            |s, data, _| s.installation = data,
        );
    }
    pub(super) fn set_video_paused(&mut self, paused: bool, cx: &mut Context<Self>) {
        self.prefs.pause_video = paused;
        self.save();
        #[cfg(windows)]
        if paused {
            self.video.stop();
        }
        if !paused && !self.backgrounds.is_empty() {
            self.wallpaper(self.prefs.background.min(self.backgrounds.len() - 1), cx)
        }
        cx.notify();
    }
    fn wallpaper(&mut self, index: usize, cx: &mut Context<Self>) {
        let Some(bg) = self.backgrounds.get(index) else {
            return;
        };
        let url = bg.background_url.clone();
        let video = bg.video_url.clone();
        self.prefs.background = index;
        self.save();
        self.home.revision += 1;
        let rev = self.home.revision;
        #[cfg(windows)]
        {
            self.video.stop();
            if let Some(video) = video
                && !self.prefs.pause_video
                && !self.offline
            {
                let home = self.api.home.clone();
                let decode = tokio::spawn(async move { home.cache_background_video(&video).await });
                cx.spawn(async move |weak, cx| {
                    if let Ok(Ok(path)) = decode.await {
                        let _ = weak.update(cx, |s, cx| {
                            if s.home.revision == rev && !s.prefs.pause_video {
                                s.video.play(path, cx);
                                cx.notify()
                            }
                        });
                    }
                })
                .detach();
            }
        }
        let api = self.api.clone();
        let task = tokio::spawn(async move {
            let path = api.home.background_path(url).await.ok()?;
            tokio::task::spawn_blocking(move || {
                Some((
                    media::decode(&path, 1920, false)?,
                    media::decode(&path, 220, true)?,
                ))
            })
            .await
            .ok()
            .flatten()
        });
        cx.spawn(async move |weak, cx| {
            if let Ok(Some((main, ambient))) = task.await {
                let _ = weak.update(cx, |s, cx| {
                    if s.home.revision != rev {
                        return;
                    }
                    s.home.accent = media::accent(&main);
                    s.paint = Paint::sampled(s.paint.light, s.home.accent);
                    s.home.previous = s.home.wall.replace(main);
                    s.home.ambient = Some(ambient);
                    s.home.fade = Tween::fixed(0.);
                    s.home.fade.go(1., 520);
                    cx.notify();
                });
            }
        })
        .detach();
    }
    pub(super) fn background(&mut self, w: &mut Window) -> Div {
        let mut layer = div().absolute().inset_0().overflow_hidden();
        let t = self.home.fade.sample(w);
        if self.home.fade.done()
            && let Some(prev) = self.home.previous.take()
        {
            let _ = w.drop_image(prev);
        }
        let ambient = self.ambient.sample(w);
        #[cfg(windows)]
        let current = self.video.for_display(w, ambient, self.paint.light);
        if ambient < 1. {
            if let Some(prev) = &self.home.previous {
                layer = layer.child(
                    img(prev.clone())
                        .absolute()
                        .inset_0()
                        .size_full()
                        .object_fit(ObjectFit::Cover),
                )
            }
            let wall = self.home.wall.as_ref();
            #[cfg(windows)]
            let wall = current.sharp.as_ref().or(wall);
            if let Some(wall) = wall {
                layer = layer
                    .child(
                        img(wall.clone())
                            .size_full()
                            .object_fit(ObjectFit::Cover)
                            .opacity(t * (1. - ambient)),
                    )
                    .child(
                        div()
                            .absolute()
                            .inset_0()
                            .bg(rgba(0x080b141e).opacity(1. - ambient)),
                    );
            }
        }
        let blurred = self.home.ambient.as_ref();
        #[cfg(windows)]
        let blurred = current.blurred.as_ref().or(blurred);
        if ambient > 0.
            && let Some(blurred) = blurred
        {
            let (opacity, scrim) = if self.paint.light {
                (0.42, 0xf2f5fb8a)
            } else {
                (0.56, 0x0e121b70)
            };
            layer = layer
                .child(
                    img(blurred.clone())
                        .absolute()
                        .left(relative(-0.02))
                        .top(relative(-0.02))
                        .w(relative(1.04))
                        .h(relative(1.04))
                        .object_fit(ObjectFit::Cover)
                        .opacity(opacity * t * ambient),
                )
                .child(
                    div()
                        .absolute()
                        .inset_0()
                        .bg(rgba(scrim).opacity(ambient * t)),
                );
        }
        layer
    }
    pub(super) fn sign(&mut self, resign: bool, cx: &mut Context<Self>) {
        let Some(uid) = self.uid() else {
            self.open_accounts(cx);
            return;
        };
        self.job(
            "signin",
            cx,
            move |api| async move {
                if resign {
                    api.home.resign(uid).await
                } else {
                    api.home.sign_in(uid, false).await
                }
            },
            |s, data, cx| {
                if s.uid().as_ref() != Some(&data.uid) {
                    return;
                }
                s.status_epoch += 1;
                s.signed = data;
                s.toast("已更新签到状态", cx)
            },
        );
    }
    pub(super) fn refresh_notes(&mut self, uid: Option<String>, cx: &mut Context<Self>) {
        if self.users.is_empty() {
            self.open_accounts(cx);
            return;
        }
        if self.busy.contains("notes") {
            return;
        }
        self.daily.refresh_uid = uid.clone();
        self.job(
            "notes",
            cx,
            move |api| async move { api.daily_note.refresh(uid).await },
            |s, notes, cx| {
                for note in notes {
                    s.notes.retain(|n| n.uid != note.uid);
                    s.notes.push(note)
                }
                s.toast("实时便笺已刷新", cx)
            },
        );
    }
}
const WEEK: [(&str, &str, [u32; 6]); 7] = [
    (
        "一",
        "当天没有角色过生日",
        [104309, 104318, 104328, 114004, 114016, 114028],
    ),
    (
        "二",
        "今日寿星：温迪",
        [104337, 104346, 104355, 114040, 114052, 114064],
    ),
    (
        "三",
        "当天没有角色过生日",
        [104308, 104317, 104326, 114004, 114028, 114052],
    ),
    (
        "四",
        "今日寿星：纳西妲",
        [104309, 104318, 104328, 114016, 114040, 114064],
    ),
    (
        "五",
        "当天没有角色过生日",
        [104337, 104346, 104355, 114004, 114016, 114028],
    ),
    (
        "六",
        "当天没有角色过生日",
        [104309, 104318, 104328, 104337, 104346, 104355],
    ),
    (
        "日",
        "全天赋与武器材料秘境开放",
        [104309, 104318, 104328, 104337, 104346, 104355],
    ),
];
fn item(id: u32, n: f32) -> Img {
    picture(format!("home/UI_ItemIcon_{id}.png"), n)
}
fn head(icon: Img, title: &'static str) -> Div {
    row(6.)
        .h(px(20.))
        .child(icon)
        .child(strong(title, 12.))
        .child(space())
}
fn date(ms: i64) -> String {
    chrono::DateTime::from_timestamp_millis(ms)
        .map(|d| d.with_timezone(&chrono::Local).format("%m-%d").to_string())
        .unwrap_or_default()
}

impl Shell {
    fn glass(&self) -> Div {
        self.paint
            .card()
            .bg(self.paint.glass)
            .p(px(10. * self.paint.scale))
            .gap(px(8. * self.paint.scale))
            .rounded(px(17. * self.paint.scale))
            .shadow_sm()
    }
    fn quick_card(&self, i: usize, w: &mut Window, cx: &mut Context<Self>) -> Button {
        let p = self.paint;
        let card = self.glass().id(("quick", i)).when(i != 4, |c| {
            c.cursor_pointer()
                .relative()
                .child(HoverTint(p.inset, 16.))
                .when(
                    i == 0
                        && self.busy.contains("notes")
                        && self
                            .daily
                            .refresh_uid
                            .as_ref()
                            .is_none_or(|id| Some(id) == self.uid().as_ref()),
                    |card| card.child(shimmer("note-loading")),
                )
                .on_click(act(cx, move |s, _, cx| {
                    s.go(if i == 3 { Page::Gacha } else { Page::Daily }, cx)
                }))
        });
        match i {
            0 => {
                let note = self
                    .notes
                    .iter()
                    .find(|n| Some(&n.uid) == self.active().map(|a| &a.uid));
                let resin = note
                    .map(|n| n.current_resin.to_string())
                    .unwrap_or("--".into());
                let max = note.map_or(200, |n| n.max_resin);
                let ratio = note.map_or(0., |n| n.current_resin as f32 / max.max(1) as f32);
                let mut cells = row(5.);
                let nums = note.map(|n| {
                    [
                        n.home_coin.to_string(),
                        format!("{}/{}", n.finished_tasks, n.total_tasks),
                        n.remain_discounts.to_string(),
                        if !n.transformer_obtained {
                            "未获取".into()
                        } else if n.transformer_ready {
                            "就绪".into()
                        } else {
                            n.transformer_recovery_text.clone()
                        },
                    ]
                });
                for (j, icon) in [
                    item(204, 15.),
                    picture("home/UI_MarkQuest_Events_Proce.png", 15.),
                    picture("home/UI_MarkTower.png", 15.),
                    item(220021, 15.),
                ]
                .into_iter()
                .enumerate()
                {
                    cells = cells.child(
                        col(2.)
                            .flex_1()
                            .items_center()
                            .justify_center()
                            .h(px(41.))
                            .bg(p.inset)
                            .rounded(px(6.))
                            .child(icon)
                            .child(
                                text(
                                    nums.as_ref().map(|a| a[j].clone()).unwrap_or("--".into()),
                                    10.,
                                )
                                .truncate()
                                .max_w_full(),
                            ),
                    );
                }
                card.child(
                    head(navpic("DailyNote", 16.), "实时便笺").child(
                        center()
                            .id("refresh-note")
                            .size(px(25.))
                            .cursor_pointer()
                            .relative()
                            .child(HoverTint(p.hover, 6.))
                            .child(glyph("refresh", 14.).text_color(p.sub))
                            .on_click(act(cx, |s, _, cx| s.refresh_notes(s.uid(), cx))),
                    ),
                )
                .child(
                    row(8.)
                        .h(px(38.))
                        .rounded(px(6.))
                        .bg(p.inset)
                        .px(px(8.))
                        .child(item(106, 24.))
                        .child(
                            col(4.)
                                .flex_1()
                                .child(
                                    row(3.)
                                        .child(strong(resin, 14.))
                                        .child(p.hint(format!("/ {max}"))),
                                )
                                .child(p.bar("quick-resin", ratio, p.accent).h(px(4.))),
                        ),
                )
                .child(cells)
            }
            1 => {
                let uid = self
                    .uid()
                    .map(|uid| {
                        format!(
                            "UID {}",
                            uid.get(uid.len().saturating_sub(4)..).unwrap_or(&uid)
                        )
                    })
                    .unwrap_or("未登录".into());
                let mut c = card.child(
                    head(
                        picture("home/UI_TravelersDiary_Logo.png", 16.),
                        "旅行者札记",
                    )
                    .child(p.hint(uid)),
                );
                let mut body = col(4.);
                for label in ["今日", "本月"] {
                    body = body.child(
                        row(5.)
                            .h(px(26.))
                            .rounded(px(6.))
                            .px(px(7.))
                            .bg(p.inset)
                            .child(p.hint(label))
                            .child(space())
                            .child(item(201, 13.))
                            .child(strong("--", 11.))
                            .child(item(202, 13.))
                            .child(strong("--", 11.)),
                    );
                }
                c = c.child(body);
                c
            }
            2 => {
                let signed = self.signed.total_days as usize;
                let rewards = &self.signed.rewards;
                let first = signed
                    .saturating_sub(1)
                    .min(rewards.len().saturating_sub(5));
                let mut c = card.child(
                    head(navpic("CheckIn", 16.), "每日签到")
                        .child(p.hint(format!("本月 {signed} 天"))),
                );
                if !rewards.is_empty() {
                    let mut strip = row(3.);
                    for (j, r) in rewards.iter().enumerate().skip(first).take(5) {
                        strip = strip.child(
                            center()
                                .gap(px(1.))
                                .flex_1()
                                .h(px(30.))
                                .rounded(px(5.))
                                .bg(if j < signed { p.tint } else { p.inset })
                                .child(media::remote(&r.icon, 18., w, cx))
                                .child(text(format!("×{}", r.count), 10.)),
                        );
                    }
                    c = c.child(strip);
                }
                let done = self.signed.signed_today;
                let busy = self.busy.contains("signin");
                c.child(
                    row(6.)
                        .child(
                            p.small(
                                "sign",
                                if done {
                                    "今日已签到"
                                } else if busy {
                                    "签到中…"
                                } else {
                                    "立即签到"
                                },
                            )
                            .flex_1()
                            .h(px(29.))
                            .bg(p.tint)
                            .text_color(p.accent_text)
                            .border_color(p.outline)
                            .when(busy, |b| {
                                b.overflow_hidden().child(shimmer("signin-loading"))
                            })
                            .when(!done && !busy, |b| {
                                b.on_click(act(cx, |s, _, cx| s.sign(false, cx)))
                            })
                            .when(done || busy, |b| {
                                b.on_click(|_, _, cx| cx.stop_propagation())
                            }),
                        )
                        .child(
                            p.small("resign", "补签")
                                .h(px(29.))
                                .on_click(act(cx, |s, _, cx| s.sign(true, cx))),
                        ),
                )
            }
            3 => {
                let mut c = card.child(head(navpic("GachaLog", 16.), "保底计数"));
                for (j, name) in ["角色活动", "神铸赋形", "奔行世间"].iter().enumerate()
                {
                    let pool = self.home.pools.get(j);
                    if pool.is_none() && !self.home.pools.is_empty() {
                        break;
                    }
                    c = c.child(
                        row(4.)
                            .child(
                                p.note(pool.map_or_else(|| name.to_string(), |v| v.name.clone()))
                                    .truncate()
                                    .flex_1(),
                            )
                            .child(p.badge(format!("5★ {}", pool.map_or(0, |v| v.pity5)), p.warn))
                            .child(p.badge(
                                format!("4★ {}", pool.map_or(0, |v| v.pity4)),
                                rgb(0xb47ad9).into(),
                            )),
                    );
                }
                c
            }
            _ => {
                let mut days = row(3.);
                let mut mats = row(4.);
                for (j, (label, _, _)) in WEEK.iter().enumerate() {
                    days = days.child(
                        p.small(("day", j), *label)
                            .flex_1()
                            .px(px(0.))
                            .when(self.home.week == j, |d| {
                                d.bg(p.tint).text_color(p.accent_text)
                            })
                            .on_click(act(cx, move |s, _, _| s.home.week = j)),
                    );
                }
                let (_, note, ids) = WEEK[self.home.week];
                for id in ids {
                    mats = mats.child(
                        center()
                            .flex_1()
                            .h(px(27.))
                            .bg(p.inset)
                            .rounded(px(6.))
                            .child(item(id, 18.)),
                    )
                }
                card.child(head(navpic("WikiAvatar", 16.), "周历与材料"))
                    .child(days)
                    .child(p.hint(note))
                    .child(mats)
            }
        }
    }
    fn play_dock(&self, cx: &Context<Self>) -> Div {
        let p = self.paint;
        let account = self.active();
        let busy = self.busy.contains("launch");
        let account_text = account
            .map(|a| format!("{} · Lv.{}", super::daily::region(&a.region), a.level))
            .unwrap_or("点击登录米哈游账号".into());
        let game_text = self
            .installation
            .as_ref()
            .map(|game| {
                format!(
                    "{} · {}",
                    channel_label(game.channel),
                    game.version.as_deref().unwrap_or("已就绪")
                )
            })
            .unwrap_or("点击检测或配置游戏路径".into());
        self.glass()
            .gap(px(9.))
            .shadow_lg()
            .child(
                row(6.)
                    .child(
                        row(8.)
                            .id("quick-login")
                            .flex_1()
                            .cursor_pointer()
                            .rounded(px(6.))
                            .p(px(5.))
                            .relative()
                            .child(HoverTint(p.inset, 6.))
                            .child(picture("home/UI_AvatarIcon_Side_Hutao.png", 28.).rounded_full())
                            .child(
                                col(0.)
                                    .flex_1()
                                    .child(
                                        strong(
                                            account
                                                .map(|a| a.nickname.clone())
                                                .unwrap_or("未登录账号".into()),
                                            12.,
                                        )
                                        .truncate(),
                                    )
                                    .child(p.hint(account_text).truncate()),
                            )
                            .on_click(act(cx, |s, w, cx| {
                                s.open_accounts(cx);
                                s.login.anchor = Some(w.mouse_position())
                            })),
                    )
                    .child(
                        p.icon("play-options", "settings", 36.)
                            .on_click(act(cx, |s, _, cx| s.go(Page::Launch, cx))),
                    ),
            )
            .child(
                col(1.)
                    .id("play")
                    .cursor_pointer()
                    .items_center()
                    .justify_center()
                    .rounded(px(6.))
                    .h(px(48.))
                    .bg(linear_gradient(
                        112.,
                        linear_color_stop(rgb(0xf9d77d), 0.),
                        linear_color_stop(rgb(0xe9b448), 1.),
                    ))
                    .text_color(rgb(0x251c0c))
                    .relative()
                    .child(HoverTint(white().opacity(0.20), 6.))
                    .active(|b| b.opacity(0.86))
                    .when(busy && !cx.reduce_motion(), |b| {
                        b.child(shimmer("play-loading"))
                    })
                    .child(strong(
                        if busy {
                            "正在启动游戏…"
                        } else {
                            "开始游戏"
                        },
                        15.,
                    ))
                    .child(text(
                        if busy {
                            "正在准备启动…".to_string()
                        } else {
                            game_text
                        },
                        10.,
                    ))
                    .on_click(act(cx, |s, _, cx| s.play(cx))),
            )
    }
    pub(super) fn home_page(&self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.paint;
        let width = p.width;
        let mut bottom = row(8.);
        if self.backgrounds.len() > 1 {
            let mut dots = row(6.).h(px(30.)).px(px(10.)).rounded_full().bg(p.glass);
            for i in 0..self.backgrounds.len() {
                let active = animate(
                    w,
                    cx,
                    ("bg-dot", i),
                    if self.prefs.background == i { 1. } else { 0. },
                    None,
                    230,
                );
                dots = dots.child(
                    center()
                        .id(("wall", i))
                        .h(px(15.))
                        .w(px(15. + 8. * active))
                        .cursor_pointer()
                        .child(
                            div()
                                .h(px(8.))
                                .w(px(8. + 8. * active))
                                .rounded_full()
                                .bg(p.muted.blend(Hsla::from(rgb(0xf3d286)).opacity(active))),
                        )
                        .on_click(act(cx, move |s, _, cx| s.wallpaper(i, cx))),
                );
            }
            bottom = bottom.child(dots)
        }
        if self
            .backgrounds
            .get(self.prefs.background)
            .is_some_and(|bg| bg.video_url.is_some())
        {
            let paused = self.prefs.pause_video;
            bottom = bottom.child(
                p.icon("pause-video", if paused { "play" } else { "pause" }, 30.)
                    .bg(p.glass)
                    .rounded_full()
                    .tooltip(move |w, cx| {
                        gpui_component::tooltip::Tooltip::new(if paused {
                            "播放动态背景"
                        } else {
                            "暂停动态背景，释放视频内存"
                        })
                        .build(w, cx)
                    })
                    .on_click(act(cx, |s, _, cx| {
                        s.set_video_paused(!s.prefs.pause_video, cx);
                    })),
            );
        }
        bottom = bottom.child(
            p.base("customize", false)
                .rounded_full()
                .bg(p.glass)
                .text_size(px(11.))
                .h(px(30.))
                .child(glyph("sliders", 13.))
                .child("自定义卡片")
                .on_click(act(cx, |s, _, cx| {
                    s.sections.insert("cards", Tween::fixed(1.));
                    s.go(Page::Settings, cx);
                    s.scroll
                        .entry(Page::Settings)
                        .or_default()
                        .set_offset(point(px(0.), px(-460.)));
                })),
        );
        let mut left = col(8.).flex_1().h_full().justify_end().items_start();
        if !self.announcements.is_empty() {
            let mut tabs = row(6.);
            let mut list = col(2.);
            for (i, title) in ["活动", "公告", "资讯"].iter().enumerate() {
                tabs = tabs.child(
                    p.small(("news", i), *title)
                        .when(i == self.home.tab, |b| {
                            b.text_color(p.accent_text).bg(p.tint)
                        })
                        .on_click(act(cx, move |s, _, _| s.home.tab = i)),
                );
            }
            let kind = [
                AnnouncementKind::Event,
                AnnouncementKind::Game,
                AnnouncementKind::News,
            ][self.home.tab];
            for (i, article) in self
                .announcements
                .iter()
                .enumerate()
                .filter(|(_, a)| a.kind == kind)
                .take(3)
            {
                list = list.child(
                    row(8.)
                        .id(("article", i))
                        .cursor_pointer()
                        .rounded(px(5.))
                        .p(px(5.))
                        .relative()
                        .child(HoverTint(p.hover, 7.))
                        .child(text(article.title.clone(), 12.).flex_1().truncate())
                        .child(p.hint(date(article.start_time)))
                        .on_click(act(cx, move |s, _, _| s.open(Dialog::Announcement(i)))),
                );
            }
            left = left.child(
                self.glass()
                    .w(px((width * 0.285).clamp(259. * p.scale, 392. * p.scale)))
                    .child(tabs)
                    .child(list),
            );
        }
        let mut rail = col(8. * p.scale)
            .flex_none()
            .h_full()
            .w(px((width * 0.225).clamp(224. * p.scale, 322. * p.scale)));
        let t = self.rail.progress.sample(w);
        let mut stack = col(8.).w_full().id("quick-stack").overflow_y_scroll();
        let mut height = 0.;
        for i in self.prefs.order.into_iter().filter(|&i| self.prefs.show[i]) {
            if t > 0. {
                stack = stack.child(self.quick_card(i, w, cx))
            }
            height += [
                151.,
                113.,
                if self.signed.rewards.is_empty() {
                    87.
                } else {
                    125.
                },
                142.,
                147.,
            ][i];
        }
        if height > 0. {
            let available = f32::from(w.viewport_size().height) - 238.;
            rail = rail.child(
                col(6. * t)
                    .id("rail")
                    .min_h_0()
                    .on_hover(
                        cx.listener(|s, v: &bool, _, cx| s.hover_reveal(false, *v, false, cx)),
                    )
                    .child(
                        stack
                            .max_h(px((height as f32 * p.scale).min(available) * t))
                            .opacity(t),
                    )
                    .child(
                        center()
                            .id("fold")
                            .h(px(25.))
                            .rounded(px(9.))
                            .border_1()
                            .border_color(p.line)
                            .cursor_pointer()
                            .bg(p.glass)
                            .relative()
                            .child(HoverTint(p.hover, 9.))
                            .child(
                                glyph("chevron-down", 13.)
                                    .text_color(p.sub)
                                    .with_transformation(Transformation::rotate(radians(
                                        t * std::f32::consts::PI,
                                    ))),
                            )
                            .on_click(act(cx, |s, _, _| {
                                s.prefs.collapse = !s.prefs.collapse;
                                s.rail.pin(!s.prefs.collapse);
                                s.save()
                            })),
                    ),
            );
        }
        row(14.)
            .size_full()
            .p(px(14. * p.scale))
            .pl(px((82. + 156. * self.inset.value()) * p.scale))
            .child(left.child(bottom))
            .child(rail.child(space()).child(self.play_dock(cx)))
    }
    pub(super) fn play(&mut self, cx: &mut Context<Self>) {
        if self.launch_busy() {
            return;
        }
        if self.installation.is_none() {
            self.go(Page::Launch, cx);
            self.toast("请先配置游戏路径", cx);
            return;
        }
        let uid = self.uid();
        self.launch.conversion = Default::default();
        let tx = self.conversion_updates(cx);
        self.request(
            "launch",
            cx,
            move |api| async move {
                api.launch_game
                    .launch(uid, |v| {
                        let _ = tx.try_send(v);
                    })
                    .await?;
                for _ in 0..90 {
                    tokio::time::sleep(Duration::from_secs(1)).await;
                    if api.launch_game.get_status().await?.window_ready {
                        return Ok(true);
                    }
                }
                Ok(false)
            },
            |s, result, cx| match result {
                Ok(ready) => {
                    s.detect(cx);
                    if s.dialog == Some(Dialog::Convert) {
                        s.close()
                    }
                    s.toast(
                        if ready {
                            "游戏窗口已就绪"
                        } else {
                            "未检测到游戏窗口，请检查游戏状态"
                        },
                        cx,
                    )
                }
                Err(e) => {
                    s.launch.conversion.failed(e.to_string());
                    s.toast(e.to_string(), cx)
                }
            },
        );
    }
}
pub(super) fn channel_label(
    c: crate::backend::features::launch_game::model::GameChannel,
) -> &'static str {
    use crate::backend::features::launch_game::model::GameChannel::*;
    match c {
        Official => "国服官服 (天空岛)",
        Bilibili => "国服 B服 (世界树)",
        Oversea => "国际服 (Global)",
    }
}
impl Shell {
    pub(super) fn article(&self, index: usize, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let Some(a) = self.announcements.get(index) else {
            return div();
        };
        let mut body = col(10.).child(self.paint.hint(format!("发布时间：{}", date(a.start_time))));
        if let Some(url) = &a.banner
            && let Some(image) = media::artwork((url.clone(), 1200), w, cx)
        {
            body = body.child(
                img(image)
                    .w_full()
                    .h(px(175.))
                    .object_fit(ObjectFit::Contain),
            );
        }
        if !a.content.is_empty() {
            body = body.child(
                gpui_component::text::TextView::html(("article-body", index), a.content.clone())
                    .selectable(true)
                    .scrollable(false)
                    .on_link_click(|url, _, _, _| {
                        let _ = crate::backend::features::app::AppService::open_external(url);
                    }),
            );
        } else {
            body = body.child(text(a.subtitle.clone(), 14.))
        }
        self.modal(
            a.title.clone(),
            680.,
            body,
            self.paint
                .primary("article-close", "关闭")
                .on_click(act(cx, |s, _, _| s.close())),
            cx,
        )
    }
}

#[cfg(feature = "visual-tests")]
impl Home {
    pub(super) fn load_fixture(&mut self, path: &std::path::Path) {
        self.wall = media::decode(path, 1920, false);
        self.ambient = media::decode(path, 220, true);
        self.accent = self.wall.as_deref().and_then(media::accent);
    }
}
