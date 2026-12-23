use super::*;
use crate::backend::features::daily_note::model::NotifyOptions;

#[derive(Default)]
pub struct Daily {
    selected: usize,
    pub(super) refresh_uid: Option<String>,
    settings: NotifyOptions,
    draft: NotifyOptions,
    revision: u64,
    remove_uid: String,
}
pub fn region(code: &str) -> &str {
    match code {
        "cn_gf01" => "天空岛",
        "cn_qd01" => "世界树",
        "os_asia" => "亚服",
        "os_usa" => "美服",
        "os_euro" => "欧服",
        "os_cht" => "港澳台服",
        _ => code,
    }
}
fn duration(secs: u64) -> String {
    format!("{}时{:02}分", secs / 3600, secs / 60 % 60)
}
fn recovery(ms: i64, secs: u64) -> String {
    if secs == 0 {
        return "已完全恢复".into();
    }
    let now = chrono::Local::now();
    let target = chrono::DateTime::from_timestamp_millis(ms)
        .map(|v| v.with_timezone(&chrono::Local))
        .unwrap_or(now)
        + chrono::Duration::seconds(secs.min(86400 * 300) as i64);
    format!(
        "{} {} 恢复",
        if target.date_naive() == now.date_naive() {
            "今天"
        } else {
            "明天"
        },
        target.format("%H:%M")
    )
}
impl Daily {
    pub(super) fn reset_selection(&mut self) {
        self.selected = 0;
    }
}
impl Shell {
    pub(super) fn load_notify(&mut self, cx: &mut Context<Self>) {
        self.job(
            "notify-settings",
            cx,
            |api| async move { api.daily_note.get_notify_options().await },
            |s, settings, cx| {
                s.daily.settings = settings;
                s.schedule_daily(cx);
            },
        );
    }
    fn schedule_daily(&mut self, cx: &mut Context<Self>) {
        self.daily.revision += 1;
        if self.offline || !self.daily.settings.auto_refresh {
            return;
        }
        let rev = self.daily.revision;
        Self::after(
            cx,
            self.daily.settings.refresh_interval_secs.clamp(900, 14400) * 1000,
            move |s, cx| {
                if s.daily.revision == rev {
                    if !s.notes.is_empty() {
                        s.refresh_notes(None, cx)
                    }
                    s.schedule_daily(cx)
                }
            },
        );
    }
    fn add_note(&mut self, cx: &mut Context<Self>) {
        let accounts = self.untracked();
        let Some(a) = accounts.get(self.daily.selected).or(accounts.first()) else {
            self.open_accounts(cx);
            return;
        };
        let uid = a.uid.clone();
        self.job(
            "adding",
            cx,
            move |api| async move { api.daily_note.add(uid).await },
            |s, note, cx| {
                s.notes.retain(|n| n.uid != note.uid);
                s.notes.push(note);
                s.daily.selected = 0;
                s.toast("已添加便笺", cx)
            },
        );
    }
    fn untracked(&self) -> Vec<&GameAccount> {
        self.users
            .iter()
            .flat_map(|u| u.game_accounts.iter())
            .filter(|a| !self.notes.iter().any(|n| n.uid == a.uid))
            .collect()
    }

    fn edit_notify(&mut self, d: Dialog) {
        self.daily.draft = self.daily.settings.clone();
        for k in ["nt-resin", "nt-coin", "webhook"] {
            self.inputs.remove(k);
        }
        self.open(d);
    }
    fn save_notify(&mut self, d: Dialog, cx: &mut Context<Self>) {
        let mut data = self.daily.draft.clone();
        if d == Dialog::Webhook {
            let hook = self.value("webhook", cx);
            data.webhook_url = (!hook.trim().is_empty()).then(|| hook.trim().to_owned());
        } else {
            let resin = self
                .value("nt-resin", cx)
                .parse::<u32>()
                .ok()
                .filter(|n| (40..=200).contains(n));
            let coin = self
                .value("nt-coin", cx)
                .parse::<u32>()
                .ok()
                .filter(|n| (100..=2400).contains(n));
            if resin.is_none() || coin.is_none() {
                self.toast("树脂阈值应为 40–200，洞天宝钱应为 100–2400", cx);
                return;
            }
            data.resin_threshold = resin;
            data.home_coin_threshold = coin;
        }
        self.job(
            "save-notify",
            cx,
            move |api| async move {
                api.daily_note.save_notify_options(data.clone()).await?;
                Ok(data)
            },
            move |s, data, cx| {
                s.daily.settings = data;
                s.schedule_daily(cx);
                if s.dialog == Some(d) {
                    s.close()
                }
                s.toast("通知配置已保存", cx)
            },
        );
    }
    pub(super) fn daily_dialog(
        &mut self,
        d: Dialog,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.paint;
        if let Dialog::RemoveNote(_) = d {
            let uid = self.daily.remove_uid.clone();
            return self.confirm(
                "移除实时便笺",
                &format!("确定移除 UID {uid} 的实时便笺？"),
                "移除",
                cx,
                move |s, cx| {
                    let uid = uid.clone();
                    s.job(
                        "remove-note",
                        cx,
                        move |a| async move {
                            a.daily_note.remove(uid.clone()).await?;
                            Ok(uid)
                        },
                        |s, uid, cx| {
                            s.notes.retain(|n| n.uid != uid);
                            s.daily.selected = 0;
                            s.toast("便笺已移除", cx)
                        },
                    )
                },
            );
        }
        let options = self.daily.draft.clone();
        let mut body = col(10.);
        let title;
        if d == Dialog::Webhook {
            title = "配置 Webhook 推送";
            body=body.child(p.note("每次刷新实时便笺后，会自动将最新 JSON 数据 POST 到该地址（请求头附带 x-uid）。留空即可关闭推送。"))
              .child(self.input("webhook","https://…",options.webhook_url.as_deref().unwrap_or(""),true,w,cx));
        } else {
            title = "实时便笺通知配置";
            for (label, id, value) in [
                (
                    "原粹树脂提醒阈值",
                    "nt-resin",
                    options.resin_threshold.unwrap_or(160),
                ),
                (
                    "洞天宝钱提醒阈值",
                    "nt-coin",
                    options.home_coin_threshold.unwrap_or(2000),
                ),
            ] {
                body =
                    body.child(row(10.).justify_between().child(label).child(
                        div().w(px(104.)).child(self.input(
                            id,
                            "",
                            &value.to_string(),
                            false,
                            w,
                            cx,
                        )),
                    ));
            }
            const INTERVALS: [u64; 5] = [900, 1800, 3600, 7200, 14400];
            body = body.child(
                row(8.).justify_between().child("自动刷新间隔").child(
                    self.select(
                        "interval",
                        &["15 分钟", "30 分钟", "1 小时", "2 小时", "4 小时"],
                        INTERVALS
                            .iter()
                            .position(|v| *v == options.refresh_interval_secs)
                            .unwrap_or(1),
                        cx,
                        |s, i, _, _| s.daily.draft.refresh_interval_secs = INTERVALS[i],
                    ),
                ),
            );
            for (i, (label, on)) in [
                ("开启定时自动刷新", options.auto_refresh),
                ("参量质变仪就绪提醒", options.notify_transformer),
                ("每日委托未完成提醒", options.notify_daily_task),
                ("探索派遣完成提醒", options.notify_expedition),
                ("免打扰静音模式", options.silent),
            ]
            .into_iter()
            .enumerate()
            {
                body = body.child(row(8.).h(px(33.)).justify_between().child(label).child(
                    self.toggle(("notify", i), on, cx, move |s, v, _| {
                        let draft = &mut s.daily.draft;
                        match i {
                            0 => draft.auto_refresh = v,
                            1 => draft.notify_transformer = v,
                            2 => draft.notify_daily_task = v,
                            3 => draft.notify_expedition = v,
                            _ => draft.silent = v,
                        }
                    }),
                ))
            }
        }
        self.modal(
            title,
            520.,
            body,
            row(8.).child(self.cancel(cx)).child(
                p.primary("save-notify", "保存")
                    .on_click(act(cx, move |s, _, cx| s.save_notify(d, cx))),
            ),
            cx,
        )
    }
    pub(super) fn daily_page(&self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.paint;
        let accounts = self.untracked();
        let mut actions = row(8.);
        if !accounts.is_empty() {
            let options = accounts
                .iter()
                .map(|a| format!("{} ({} · {})", a.nickname, a.uid, region(&a.region)))
                .collect::<Vec<_>>();
            actions = actions
                .child(
                    self.select(
                        "untracked",
                        &options.iter().map(String::as_str).collect::<Vec<_>>(),
                        self.daily.selected.min(options.len() - 1),
                        cx,
                        |s, i, _, _| s.daily.selected = i,
                    )
                    .max_w(px(200.))
                    .overflow_hidden(),
                )
                .child(
                    p.base("add-note", false)
                        .child(glyph("plus", 14.))
                        .child(if self.busy.contains("adding") {
                            "添加中…"
                        } else {
                            "添加便笺"
                        })
                        .on_click(act(cx, |s, _, cx| s.add_note(cx))),
                );
        }
        let busy = self.busy.contains("notes") && self.daily.refresh_uid.is_none();
        actions = actions
            .child(
                p.button("notify", "通知设置")
                    .on_click(act(cx, |s, _, _| s.edit_notify(Dialog::Notify))),
            )
            .child(
                p.button("hook", "Webhook")
                    .on_click(act(cx, |s, _, _| s.edit_notify(Dialog::Webhook))),
            )
            .child(
                p.base("refresh", true)
                    .child(glyph("refresh", 14.).text_color(p.on_accent))
                    .when(busy, |b| {
                        b.overflow_hidden().child(shimmer("refresh-loading"))
                    })
                    .child("全部刷新")
                    .on_click(act(cx, |s, _, cx| s.refresh_notes(None, cx))),
            );
        let mut page = col(14.).child(p.header(
            "DailyNote",
            "实时便笺",
            "实时追踪原粹树脂、每日委托、洞天宝钱、探索派遣与参量质变仪",
            actions,
        ));
        if self.notes.is_empty() {
            let signed = !accounts.is_empty();
            return page.child(
                p.card()
                    .items_center()
                    .justify_center()
                    .h(px(238.))
                    .child(navpic("DailyNote", 56.))
                    .child(strong(
                        if signed {
                            "尚未添加任何角色的实时便笺"
                        } else {
                            "尚未登录米哈游 / HoYoLAB 账号"
                        },
                        15.,
                    ))
                    .child(p.note(if signed {
                        "点击下方按钮立即追踪当前角色的树脂、委托与派遣进度"
                    } else {
                        "请先登录账号，再添加角色实时便笺"
                    }))
                    .child(
                        p.primary(
                            "track",
                            if signed {
                                "追踪当前角色便笺"
                            } else {
                                "登录账号"
                            },
                        )
                        .mt(px(8.))
                        .on_click(act(cx, |s, _, cx| s.add_note(cx))),
                    ),
            );
        }
        let width = (f32::from(w.viewport_size().width)
            - if self.prefs.pinned { 260. } else { 104. })
            * 0.94;
        let cols = ((width + 12.) / ((width * 0.28).clamp(266., 336.) + 12.))
            .floor()
            .max(1.) as usize;
        for (r, chunk) in self.notes.chunks(cols).enumerate() {
            let mut line = row(12. * p.scale).items_stretch();
            for (i, note) in chunk.iter().enumerate() {
                let index = r * cols + i;
                line = line.child(
                    self.stagger(index, w)
                        .flex_1()
                        .child(self.note_card(index, note, w, cx)),
                )
            }
            for _ in chunk.len()..cols {
                line = line.child(space())
            }
            page = page.child(line)
        }
        page
    }
    fn note_card(&self, i: usize, n: &DailyNote, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.paint;
        let uid = n.uid.clone();
        let removing = uid.clone();
        let updated = chrono::DateTime::from_timestamp_millis(n.updated_at)
            .map(|v| {
                v.with_timezone(&chrono::Local)
                    .format("%H:%M 更新")
                    .to_string()
            })
            .unwrap_or_default();
        let mut card = p
            .card()
            .h_full()
            .child(
                row(4.)
                    .child(
                        strong(
                            if n.nickname.is_empty() {
                                "旅行者".to_string()
                            } else {
                                n.nickname.clone()
                            },
                            14.,
                        )
                        .flex_1()
                        .truncate(),
                    )
                    .child(p.badge(region(&n.region).to_owned(), p.accent_text))
                    .when(n.level > 0, |r| r.child(p.hint(format!("Lv.{}", n.level))))
                    .child(p.hint(updated))
                    .child(
                        p.icon(("note-refresh", i), "refresh", 25.)
                            .on_click(act(cx, move |s, _, cx| {
                                s.refresh_notes(Some(uid.clone()), cx)
                            })),
                    )
                    .child(p.icon(("note-remove", i), "close", 24.).on_click(act(
                        cx,
                        move |s, _, _| {
                            s.daily.remove_uid = removing.clone();
                            s.open(Dialog::RemoveNote(i))
                        },
                    ))),
            )
            .child(p.hint(format!("UID {}", n.uid)));
        if self.busy.contains("notes")
            && self
                .daily
                .refresh_uid
                .as_ref()
                .is_none_or(|uid| *uid == n.uid)
        {
            card = card
                .relative()
                .child(shimmer(format!("note-loading-{}", n.uid)))
        }
        let color = if n.current_resin >= self.daily.settings.resin_threshold.unwrap_or(160) {
            p.warn
        } else {
            p.accent_text
        };
        let max = if n.max_resin > 0 { n.max_resin } else { 200 };
        card = card.child(
            p.inset()
                .child(
                    row(8.)
                        .child(picture("home/UI_ItemIcon_106.png", 32.))
                        .child(
                            col(2.)
                                .flex_1()
                                .child(
                                    row(4.)
                                        .child(strong(n.current_resin.to_string(), 20.))
                                        .child(p.note(format!("/ {max}"))),
                                )
                                .child(p.hint(recovery(n.updated_at, n.resin_recovery_secs))),
                        )
                        .child(p.badge("原粹树脂", color)),
                )
                .child(p.bar(("resin", i), n.current_resin as f32 / max as f32, color)),
        );
        let limit = if n.resin_discount_limit == 0 {
            3
        } else {
            n.resin_discount_limit
        };
        let mut task = if n.is_extra_task_reward_received {
            "已领额外奖励"
        } else if n.total_tasks > 0 && n.finished_tasks >= n.total_tasks {
            "可领额外奖励"
        } else {
            "待完成"
        }
        .to_string();
        if n.attendance_visible {
            task += &format!(" · 历练点 {:.1}", n.stored_attendance)
        }
        let metrics = [
            (
                "UI_MarkQuest_Events_Proce",
                "每日委托",
                format!("{} / {}", n.finished_tasks, n.total_tasks),
                task,
            ),
            (
                "UI_ItemIcon_204",
                "洞天宝钱",
                if n.max_home_coin > 0 {
                    format!("{} / {}", n.home_coin, n.max_home_coin)
                } else {
                    "未解锁".into()
                },
                if n.max_home_coin == 0 {
                    "需解锁尘歌壶".into()
                } else if n.home_coin_recovery_secs > 0 {
                    format!("剩 {}", duration(n.home_coin_recovery_secs))
                } else {
                    "已满额".into()
                },
            ),
            (
                "UI_MarkTower",
                "周本减半",
                format!("{} / {limit}", limit.saturating_sub(n.remain_discounts)),
                format!("本周剩余 {} 次", n.remain_discounts),
            ),
            (
                "UI_ItemIcon_220021",
                "参量质变仪",
                if n.transformer_recovery_text.is_empty() {
                    if n.transformer_ready {
                        "已就绪"
                    } else {
                        "冷却中"
                    }
                    .into()
                } else {
                    n.transformer_recovery_text.clone()
                },
                if !n.transformer_obtained {
                    "尚未获取"
                } else if n.transformer_ready {
                    "可立即使用"
                } else {
                    "冷却倒计时"
                }
                .into(),
            ),
        ];
        for pair in metrics.chunks(2) {
            let mut line = row(8.).items_stretch();
            for (icon, label, v, sub) in pair {
                line = line.child(
                    p.inset()
                        .flex_1()
                        .child(
                            row(5.)
                                .child(picture(format!("home/{icon}.png"), 18.))
                                .child(p.note(*label)),
                        )
                        .child(strong(v.clone(), 14.))
                        .child(p.hint(sub.clone())),
                )
            }
            card = card.child(line)
        }
        let mut exp =
            p.inset().child(
                row(8.)
                    .justify_between()
                    .child(p.note("探索派遣"))
                    .child(strong(
                        format!(
                            "{} / {}",
                            n.current_expedition_num,
                            (n.max_expedition_num as usize).max(n.expeditions.len())
                        ),
                        14.,
                    )),
            );
        if n.expeditions.is_empty() {
            exp = exp.child(p.hint("暂无派遣中的角色"))
        } else {
            let mut line = row(6.).flex_wrap();
            for e in &n.expeditions {
                line = line.child(
                    col(3.)
                        .items_center()
                        .child(media::remote(&e.avatar_icon, 28., w, cx))
                        .child(if e.finished {
                            p.hint("已完成").text_color(p.ok)
                        } else {
                            p.hint(duration(e.remaining_secs))
                        }),
                )
            }
            exp = exp.child(line)
        }
        card.child(exp)
    }
}
