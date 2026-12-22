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
            ];
            for (name, page, dialog) in cases {
                if selected != "all" && !selected.split(',').any(|s| s == name) {
                    continue;
                }
                let _ = weak.update(cx, |s, cx| {
                    if matches!(name, "showcase" | "daily-data" | "role-menu") {
                        sample_data(s)
                    } else {
                        s.load_page(page, cx)
                    }
                    s.next = None;
                    s.page = page;
                    s.page_since = Instant::now();
                    s.dialog = None;
                    s.prefs.pinned = false;
                    s.nav.pin(false);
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
                    cx.notify();
                });
                let _ = cx.update(|w, cx| {
                    w.refresh();
                    w.draw(cx).clear(cx)
                });
                tokio::time::sleep(Duration::from_millis(820)).await;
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
