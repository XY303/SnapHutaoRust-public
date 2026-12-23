//! Run only with an isolated offline profile. Screenshots come from the D3D scene, never the desktop.
use super::*;
impl Shell {
    pub(super) fn visual_checks(&self, window: &Window, cx: &mut Context<Self>) {
        let Some(name) = std::env::var_os("HUTAO_VISUAL_TESTS") else {
            return;
        };
        let dir = self.api.ctx.paths().cache_dir.join("snapshots");
        std::fs::create_dir_all(&dir).expect("snapshot directory");
        let selected = name.to_string_lossy().to_string();
        cx.spawn_in(window, async move |weak, cx| {
            #[cfg(windows)]
            if selected == "background" {
                let path = std::env::var_os("HUTAO_TEST_VIDEO").expect("local WebM fixture");
                weak.update(cx, |s, cx| s.video.play(path.into(), cx))
                    .unwrap();
                let mut previous = None;
                for page in [Page::Home, Page::Settings, Page::Home] {
                    weak.update(cx, |s, cx| {
                        s.page = page;
                        s.ambient = Tween::fixed(if page == Page::Home { 0. } else { 1. });
                        cx.notify();
                    })
                    .unwrap();
                    redraw(cx).unwrap();
                    let mut advanced = false;
                    for _ in 0..30 {
                        tokio::time::sleep(Duration::from_millis(100)).await;
                        if let Some(frame) = weak.update(cx, |s, _| s.video.latest_frame()).unwrap()
                            && previous
                                .as_ref()
                                .is_none_or(|old| !Arc::ptr_eq(old, &frame))
                        {
                            previous = Some(frame);
                            advanced = true;
                            break;
                        }
                    }
                    assert!(advanced, "video stopped on {page:?}");
                    eprintln!("Frame advanced on {page:?}");
                    if page == Page::Settings {
                        // Compare only the exposed gutter between the sidebar and settings,
                        // so cursor effects or changing text cannot make the test pass.
                        let mut samples = Vec::new();
                        for index in 1..=2 {
                            tokio::time::sleep(Duration::from_millis(700)).await;
                            redraw(cx).unwrap();
                            let image = cx.update(|w, _| w.render_to_image()).unwrap().unwrap();
                            let (width, height) = image.dimensions();
                            let gutter = image::imageops::crop_imm(
                                &image,
                                width * 7 / 100,
                                height / 5,
                                width / 50,
                                height * 3 / 5,
                            )
                            .to_image();
                            samples.push(gutter);
                            image
                                .save(dir.join(format!("settings-video-{index}.png")))
                                .unwrap();
                        }
                        let diff = samples[0]
                            .pixels()
                            .zip(samples[1].pixels())
                            .filter(|(x, y)| x != y)
                            .count();
                        assert!(diff > 0, "settings background stayed static");
                        eprintln!("Settings: {diff} background pixels changed");
                    }
                }
                weak.update(cx, |s, cx| s.set_video_paused(true, cx))
                    .unwrap();
                tokio::time::sleep(Duration::from_millis(300)).await;
                assert!(
                    weak.update(cx, |s, _| s.video.latest_frame().is_none())
                        .unwrap()
                );
                eprintln!("Static mode stopped playback");
                let _ = cx.update(|w, _| w.remove_window());
                return;
            }
            if selected == "interactions" {
                let result = interactions(&weak, cx, &dir).await;
                if let Err(e) = &result {
                    eprintln!("Interaction test failed: {e:#}");
                }
                let _ = cx.update(|w, _| w.remove_window());
                result.expect("native interactions");
                return;
            }
            if std::env::var_os("HUTAO_WIDE").is_some() {
                let _ = cx.update(|w, _| w.resize(size(px(1500.), px(890.))));
            }
            if let Some(file) = std::env::var_os("HUTAO_TEST_WALLPAPER") {
                let _ = weak.update(cx, |s, cx| {
                    s.home.load_fixture(std::path::Path::new(&file));
                    s.paint = Paint::sampled(s.paint.light, s.home.accent);
                    cx.notify()
                });
            }
            let cases = [
                ("home", Page::Home, None),
                ("feedback", Page::Feedback, None),
                ("gacha", Page::Gacha, None),
                ("history", Page::Gacha, None),
                ("uigf", Page::Gacha, Some(Dialog::Uigf)),
                ("refresh", Page::Gacha, Some(Dialog::Refresh)),
                ("daily", Page::Daily, None),
                ("notify", Page::Daily, Some(Dialog::Notify)),
                ("webhook", Page::Daily, Some(Dialog::Webhook)),
                ("avatars", Page::Avatars, None),
                ("weapons", Page::Weapons, None),
                ("monsters", Page::Monsters, None),
                ("settings", Page::Settings, None),
                ("external", Page::Settings, Some(Dialog::External)),
                ("launch", Page::Launch, None),
                ("package", Page::Launch, Some(Dialog::Package)),
                ("convert", Page::Launch, Some(Dialog::Convert)),
                ("characters", Page::Characters, None),
                ("account", Page::Home, Some(Dialog::Account)),
                ("sms", Page::Home, Some(Dialog::Account)),
                ("password", Page::Home, Some(Dialog::Account)),
                ("cookie", Page::Home, Some(Dialog::Account)),
                ("providers", Page::Home, Some(Dialog::Account)),
                ("showcase", Page::Characters, None),
                ("daily-data", Page::Daily, None),
                ("role-menu", Page::Home, Some(Dialog::Account)),
                ("notifications", Page::Home, None),
                ("folded", Page::Home, None),
                ("light", Page::Home, None),
                ("light-settings", Page::Settings, None),
                ("home-options", Page::Home, None),
                ("package-progress", Page::Launch, Some(Dialog::Package)),
                ("conversion-progress", Page::Launch, Some(Dialog::Convert)),
                ("account-verify", Page::Home, Some(Dialog::Account)),
                ("gacha-empty", Page::Gacha, None),
                ("loading", Page::Home, None),
            ];
            for (name, page, dialog) in cases {
                if selected != "all" && !selected.split(',').any(|s| s == name) {
                    continue;
                }
                let _ = weak.update(cx, |s, cx| {
                    if name == "gacha-empty" {
                        s.gacha = Default::default();
                    } else if matches!(name, "showcase" | "daily-data" | "role-menu") {
                        sample_data(s)
                    } else {
                        s.load_page(page, cx)
                    }
                    s.next = None;
                    s.page = page;
                    if matches!(
                        name,
                        "light"
                            | "home-options"
                            | "package-progress"
                            | "conversion-progress"
                            | "account-verify"
                    ) {
                        s.notices = Default::default();
                    }
                    if name == "home-options" {
                        s.prefs.show = [true; 5];
                        s.announcements = vec![Announcement {
                            title: "示例活动公告".into(),
                            start_time: 1766400000000,
                            ..Default::default()
                        }]
                    }
                    if name == "package-progress" {
                        s.launch.preview_package()
                    }
                    s.busy.remove("convert");
                    if name == "conversion-progress" {
                        s.busy.insert("convert");
                        s.launch.preview_conversion()
                    }

                    s.ambient = Tween::fixed(if page == Page::Home { 0. } else { 1. });
                    s.inset = Tween::fixed(0.);
                    s.page_since = Instant::now();
                    s.dialog = None;
                    s.prefs.pinned = false;
                    s.nav.pin(false);
                    if name == "notifications" {
                        s.toast("已切换至暗色主题", cx);
                        s.toast("实时便笺已刷新", cx);
                        s.error("请稍后重试", cx)
                    }
                    if name == "folded" {
                        s.notices.fold();
                    }
                    if name == "loading" {
                        s.busy.insert("notes");
                        s.busy.insert("launch");
                        s.prefs.show = [true, true, true, false, false];
                        s.notices = Default::default();
                    }
                    if name == "history" {
                        s.gacha.tab = 1
                    }
                    if let Some(d) = dialog {
                        s.open(d)
                    }
                    if dialog == Some(Dialog::Account) {
                        s.login.add = name != "role-menu";
                        s.login.os = matches!(name, "password" | "providers");
                        s.login.tab = match name {
                            "sms" | "providers" => 1,
                            "cookie" => 2,
                            _ => 0,
                        };
                        s.login.message = "离线预览，不请求登录二维码".into();
                    }
                    if name == "account-verify" {
                        s.login.preview_verify()
                    }
                    cx.notify();
                });
                if matches!(name, "light" | "light-settings" | "home-options") {
                    let _ = cx.update(|w, cx| {
                        let _ = weak.update(cx, |s, cx| {
                            let light = name != "home-options";
                            s.paint = Paint::sampled(light, s.home.accent);
                            apply_theme(light, w, cx);
                        });
                    });
                }
                let _ = cx.update(|w, cx| {
                    w.refresh();
                    w.draw(cx).clear(cx)
                });
                tokio::time::sleep(Duration::from_millis(450)).await;
                // Async local data may first enter the scene here. Paint it once before
                // sampling the completed transitions, even in a hidden test window.
                let _ = redraw(cx);
                if name == "loading" {
                    let _ = weak.update(cx, |s, cx| {
                        s.busy.insert("signin");
                        cx.notify()
                    });
                    let _ = redraw(cx);
                }
                tokio::time::sleep(Duration::from_millis(if name == "loading" {
                    230
                } else {
                    460
                }))
                .await;
                let Ok(result) = cx.update(|w, cx| {
                    w.refresh();
                    w.draw(cx).clear(cx);
                    w.render_to_image()
                }) else {
                    return;
                };
                match result {
                    Ok(image) => {
                        let path = dir.join(format!("{name}.png"));
                        if let Err(err) = image.save(&path) {
                            eprintln!("Snapshot {name}: {err}")
                        } else {
                            eprintln!("Rendered {name}")
                        }
                    }
                    Err(e) => eprintln!("Render {name}: {e:?}"),
                }
            }
            let _ = cx.update(|w, _| w.remove_window());
        })
        .detach()
    }
}
/// All names and values below are synthetic. Never read real user credentials into a screenshot.
fn sample_data(s: &mut Shell) {
    use crate::backend::features::avatar_property::model::*;
    use crate::backend::features::daily_note::model::Expedition;
    let role = GameAccount {
        uid: "100000001".into(),
        nickname: "旅行者".into(),
        region: "cn_gf01".into(),
        level: 60,
        is_active: true,
        ..Default::default()
    };
    s.users = vec![MihoyoUser {
        aid: "1000001".into(),
        nickname: "示例账号".into(),
        game_accounts: vec![role],
        ..Default::default()
    }];
    s.notes = vec![DailyNote {
        uid: "100000001".into(),
        nickname: "旅行者".into(),
        region: "cn_gf01".into(),
        level: 60,
        current_resin: 125,
        max_resin: 200,
        resin_recovery_secs: 36000,
        home_coin: 1560,
        max_home_coin: 2400,
        home_coin_recovery_secs: 2400,
        finished_tasks: 3,
        total_tasks: 4,
        attendance_visible: true,
        stored_attendance: 32.5,
        remain_discounts: 2,
        resin_discount_limit: 3,
        transformer_obtained: true,
        transformer_ready: true,
        updated_at: chrono::Utc::now().timestamp_millis(),
        current_expedition_num: 2,
        max_expedition_num: 5,
        expeditions: vec![
            Expedition {
                finished: true,
                ..Default::default()
            },
            Expedition {
                remaining_secs: 3660,
                ..Default::default()
            },
        ],
        ..Default::default()
    }];
    s.characters.list = [
        "胡桃",
        "芙宁娜",
        "枫原万叶",
        "雷电将军",
        "纳西妲",
        "神里绫华",
        "钟离",
    ]
    .into_iter()
    .enumerate()
    .map(|(i, name)| AvatarSummary {
        name: name.into(),
        id: i as u32 + 1,
        element: ["Pyro", "Hydro", "Anemo", "Electro", "Dendro", "Cryo", "Geo"][i].into(),
        level: 90,
        constellation: i as u8,
        rarity: 5,
        fetter: 10,
        ..Default::default()
    })
    .collect();
    s.characters.selected = 1;
    let prop = |name: &str, v: &str, times| PropertyValue {
        name: name.into(),
        value: v.into(),
        times,
    };
    s.characters.detail = Some(AvatarDetail {
        summary: s.characters.list[0].clone(),
        weapon: Some(EquippedWeapon {
            name: "护摩之杖".into(),
            level: 90,
            refinement: 1,
            ..Default::default()
        }),
        properties: [
            ("生命值上限", "32,196"),
            ("攻击力", "1,203"),
            ("防御力", "958"),
            ("元素精通", "124"),
            ("暴击率", "72.6%"),
            ("暴击伤害", "225.7%"),
            ("元素充能效率", "108.4%"),
            ("火元素伤害加成", "46.6%"),
        ]
        .into_iter()
        .map(|(n, v)| prop(n, v, None))
        .collect(),
        skills: ["往生秘传枪法", "蝶引来生", "安神秘法"]
            .into_iter()
            .map(|n| SkillLevel {
                name: n.into(),
                level: 10,
                ..Default::default()
            })
            .collect(),
        reliquaries: [
            "魔女的炎之花",
            "魔女常燃之羽",
            "魔女破灭之时",
            "魔女的心之火",
            "焦灼的魔女帽",
        ]
        .into_iter()
        .enumerate()
        .map(|(i, n)| Reliquary {
            name: n.into(),
            set_name: "炽烈的炎之魔女".into(),
            position: i as u8 + 1,
            rarity: 5,
            level: 20,
            score: Some(37.2),
            main_property: prop(
                [
                    "生命值",
                    "攻击力",
                    "生命值百分比",
                    "火元素伤害加成",
                    "暴击率",
                ][i],
                ["4,780", "311", "46.6%", "46.6%", "31.1%"][i],
                None,
            ),
            sub_properties: vec![
                prop("暴击率", "10.5%", Some(2)),
                prop("暴击伤害", "14.2%", Some(1)),
                prop("元素精通", "42", Some(1)),
                prop("攻击力百分比", "4.7%", Some(0)),
            ],
            ..Default::default()
        })
        .collect(),
        recommended_sub_properties: vec!["生命值百分比".into(), "元素精通".into()],
        refreshed_at: 1766400000,
        total_score: Some(186.),
        ..Default::default()
    });
}
fn redraw(cx: &mut AsyncWindowContext) -> anyhow::Result<()> {
    cx.update(|w, cx| {
        w.simulate_next_frame(cx);
        w.refresh();
        w.draw(cx).clear(cx)
    })
}
fn click(cx: &mut AsyncWindowContext, x: f32, y: f32) -> anyhow::Result<()> {
    let position = point(px(x), px(y));
    cx.update(|w, cx| {
        w.simulate_mouse_move(position, cx);
        w.dispatch_event(
            PlatformInput::MouseDown(MouseDownEvent {
                button: MouseButton::Left,
                position,
                click_count: 1,
                ..Default::default()
            }),
            cx,
        );
        w.dispatch_event(
            PlatformInput::MouseUp(MouseUpEvent {
                button: MouseButton::Left,
                position,
                click_count: 1,
                ..Default::default()
            }),
            cx,
        );
    })?;
    redraw(cx)
}
async fn settle(cx: &mut AsyncWindowContext) -> anyhow::Result<()> {
    for ms in [170, 300] {
        tokio::time::sleep(Duration::from_millis(ms)).await;
        redraw(cx)?;
    }
    Ok(())
}
fn photo(cx: &mut AsyncWindowContext, dir: &std::path::Path, name: &str) -> anyhow::Result<()> {
    let frame = cx.update(|w, _| w.render_to_image())??;
    frame.save(dir.join(format!("{name}.png")))?;
    Ok(())
}
async fn interactions(
    weak: &WeakEntity<Shell>,
    cx: &mut AsyncWindowContext,
    dir: &std::path::Path,
) -> anyhow::Result<()> {
    use anyhow::ensure;
    weak.update(cx, |s, cx| {
        s.prefs.pinned = false;
        s.nav = Reveal::new(false);
        s.inset = Tween::fixed(0.);
        s.prefs.collapse = false;
        s.rail = Reveal::new(true);
        s.notices = Default::default();
        cx.notify();
    })?;
    redraw(cx)?;
    settle(cx).await?;
    click(cx, 22., 22.)?;
    ensure!(weak.update(cx, |s, _| s.prefs.pinned)?, "pin button");
    settle(cx).await?;
    ensure!(
        weak.update(cx, |s, _| s.nav.progress.value() == 1.)?,
        "expand navigation"
    );
    click(cx, 22., 22.)?;
    settle(cx).await?;
    ensure!(
        weak.update(cx, |s, _| !s.prefs.pinned && s.nav.progress.value() == 0.)?,
        "unpin navigation"
    );
    eprintln!("Interaction: sidebar pin/unpin OK");
    for (page, y) in [
        (Page::Feedback, 127.),
        (Page::Launch, 196.),
        (Page::Gacha, 238.),
        (Page::Daily, 280.),
        (Page::Characters, 324.),
        (Page::Avatars, 438.),
        (Page::Weapons, 478.),
        (Page::Monsters, 522.),
        (Page::Settings, 641.),
        (Page::Home, 81.),
    ] {
        click(cx, 40., if y < 580. { y - 8. } else { y })?;
        let pending = weak.update(cx, |s, _| s.next)?;
        ensure!(pending == Some(page), "route {page:?}, pending {pending:?}");
        cx.update(|w, cx| w.simulate_mouse_move(point(px(560.), px(450.)), cx))?;
        settle(cx).await?;
        ensure!(
            weak.update(cx, |s, _| s.page == page
                && s.next.is_none()
                && s.page_fade.value() == 1.)?,
            "route {page:?} didn't settle"
        );
        eprintln!("Interaction: {page:?} OK");
        match page {
            Page::Launch => {
                touch_scroll(weak, cx, Page::Launch).await?;
                click(cx, 361., 154.)?;
                settle(cx).await?;
                ensure!(
                    weak.update(cx, |s, _| s
                        .sections
                        .get("resources")
                        .is_some_and(|t| !t.target()))?,
                    "collapse install section"
                );
                click(cx, 361., 154.)?;
                settle(cx).await?;
                ensure!(
                    weak.update(cx, |s, _| s.sections["resources"].target())?,
                    "expand install section"
                );
                click(cx, 800., 78.)?;
                settle(cx).await?;
                ensure!(
                    weak.update(cx, |s, _| s.dialog == Some(Dialog::Package))?,
                    "open package"
                );
                click(cx, 190., 186.)?;
                settle(cx).await?;
                ensure!(
                    weak.update(cx, |s, _| s.dialog.is_none())?,
                    "dismiss package"
                );
            }
            Page::Gacha => {
                click(cx, 210., 133.)?;
                settle(cx).await?;
                ensure!(weak.update(cx, |s, _| s.gacha.tab == 1)?, "select history");
                click(cx, 1047., 78.)?;
                settle(cx).await?;
                ensure!(
                    weak.update(cx, |s, _| s.dialog == Some(Dialog::Uigf))?,
                    "open import dialog"
                );
                click(cx, 180., 200.)?;
                settle(cx).await?;
                ensure!(
                    weak.update(cx, |s, _| s.dialog.is_none())?,
                    "dismiss import dialog"
                );
            }
            Page::Settings => {
                let paused = weak.update(cx, |s, _| s.prefs.pause_video)?;
                click(cx, 1054., 400.)?;
                ensure!(
                    weak.update(cx, |s, _| s.prefs.pause_video != paused)?,
                    "toggle paused background"
                );
                click(cx, 1054., 400.)?;
                ensure!(
                    weak.update(cx, |s, _| s.prefs.pause_video == paused)?,
                    "restore paused background"
                );
                click(cx, 1024., 278.)?;
                settle(cx).await?;
                ensure!(weak.update(cx, |s, _| s.menu.is_some())?, "open theme menu");
                photo(cx, dir, "settings-menu")?;
                click(cx, 270., 89.)?;
                settle(cx).await?;
                ensure!(
                    weak.update(cx, |s, _| s.menu.is_none())?,
                    "dismiss dropdown"
                );
                let light = weak.update(cx, |s, _| s.paint.light)?;
                click(cx, 990., 21.)?;
                settle(cx).await?;
                ensure!(
                    weak.update(cx, |s, _| s.paint.light != light)?,
                    "switch theme"
                );
                photo(cx, dir, "theme-toggle")?;
                click(cx, 990., 21.)?;
                settle(cx).await?;
                ensure!(
                    weak.update(cx, |s, _| s.paint.light == light)?,
                    "restore theme"
                );
                weak.update(cx, |s, _| s.notices = Default::default())?;
                touch_scroll(weak, cx, Page::Settings).await?;
            }
            _ => {}
        }
    }
    click(cx, 997., 401.)?;
    settle(cx).await?;
    ensure!(
        weak.update(cx, |s, _| s.prefs.collapse)?,
        "collapse home cards"
    );
    click(cx, 1000., 65.)?;
    settle(cx).await?;
    ensure!(weak.update(cx, |s, _| !s.prefs.collapse)?, "restore cards");
    click(cx, 39., 596.)?;
    settle(cx).await?;
    ensure!(
        weak.update(cx, |s, _| s.dialog == Some(Dialog::Account) && s.login.add)?,
        "open login"
    );
    click(cx, 338., 312.)?;
    settle(cx).await?;
    ensure!(weak.update(cx, |s, _| s.login.tab == 1)?, "switch SMS");
    click(cx, 167., 190.)?;
    settle(cx).await?;
    ensure!(
        weak.update(cx, |s, _| s.dialog.is_none())?,
        "dismiss account"
    );
    eprintln!("Interaction: all checks passed");
    Ok(())
}

async fn touch_scroll(
    weak: &WeakEntity<Shell>,
    cx: &mut AsyncWindowContext,
    page: Page,
) -> anyhow::Result<()> {
    let handle = weak.update(cx, |s, _| s.scroll[&page].clone())?;
    let original = handle.offset();
    for (phase, y) in [
        (TouchPhase::Started, 490.),
        (TouchPhase::Moved, 450.),
        (TouchPhase::Moved, 390.),
        (TouchPhase::Moved, 310.),
        (TouchPhase::Cancelled, 310.),
    ] {
        cx.update(|w, cx| {
            w.dispatch_event(
                PlatformInput::Touch(TouchEvent {
                    id: TouchId(10),
                    phase,
                    position: point(px(520.), px(y)),
                    ..Default::default()
                }),
                cx,
            );
        })?;
        redraw(cx)?;
    }
    let moved = original.y - handle.offset().y;
    anyhow::ensure!(
        moved > px(24.),
        "touch scroll failed on {page:?}: {moved:?}"
    );
    eprintln!("Touch: {page:?} moved {moved:?}");
    handle.set_offset(original);
    redraw(cx)
}
