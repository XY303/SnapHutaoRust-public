//! Archive selection, live refresh and virtualized history.
use super::*;
use crate::backend::features::gacha_log::model::*;
use std::path::Path;

#[derive(Default)]
pub struct ArchiveView {
    archives: Vec<GachaArchive>,
    uid: String,
    stats: GachaStatistics,
    rows: Arc<Vec<GachaItem>>,
    indexes: [Arc<Vec<usize>>; 3],
    pub(super) tab: usize,
    revision: u64,
    import: bool,
    mode: usize,
    full: bool,
    progress: Option<GachaRefreshProgress>,
    totals: HashMap<u32, Tween>,
    new_fives: HashSet<String>,
    known: HashSet<String>,
    highlight: Option<Instant>,
    scroll: ScrollHandle,
    drag: Option<(Pixels, Pixels)>,
}
impl ArchiveView {
    pub(super) fn follow_uid(&mut self, uid: Option<String>) {
        if self.uid != uid.as_deref().unwrap_or_default() {
            let next = self.revision + 1;
            *self = Self {
                revision: next,
                uid: uid.unwrap_or_default(),
                tab: self.tab,
                ..Default::default()
            };
        }
    }
    fn bind_rows(&mut self, rows: Vec<GachaItem>) {
        let mut indexes: [Vec<usize>; 3] = Default::default();
        for (i, row) in rows.iter().enumerate() {
            indexes[0].push(i);
            match row.item_type.as_str() {
                "角色" => indexes[1].push(i),
                "武器" => indexes[2].push(i),
                _ => {}
            }
        }
        self.indexes = indexes.map(Arc::new);
        self.rows = Arc::new(rows);
    }
    fn bind_stats(&mut self, stats: GachaStatistics, live: bool) {
        for (k, total) in std::iter::once((0, stats.total_count))
            .chain(stats.pools.iter().map(|p| (p.gacha_type, p.total)))
        {
            self.totals
                .entry(k)
                .or_insert(Tween::fixed(0.))
                .go(total as f32, 360)
        }
        if live {
            for item in stats.pools.iter().flat_map(|p| &p.five_stars) {
                if self.known.insert(item.id.clone()) {
                    self.new_fives.insert(item.id.clone());
                    self.highlight = Some(Instant::now());
                }
            }
        }
        self.stats = stats;
    }
    fn count(&self, id: u32, w: &Window) -> u32 {
        self.totals
            .get(&id)
            .map_or(0, |t| t.sample(w).round() as u32)
    }
}
fn rarity(p: Paint, rank: u8) -> Hsla {
    match rank {
        5 => p.warn,
        4 => rgb(0xb47ad9).into(),
        _ => p.sub,
    }
}
fn meter(pool: u32, label: &'static str, num: String, ratio: f32, color: Hsla) -> Div {
    row(3.)
        .relative()
        .flex_1()
        .h(px(27.))
        .rounded_full()
        .overflow_hidden()
        .bg(color.opacity(0.12))
        .text_color(color)
        .child(GrowingBar {
            id: (label, pool).into(),
            ratio,
            color: color.opacity(0.22),
            round: 16.,
        })
        .child(text(label, 11.).pl(px(7.)))
        .child(space())
        .child(strong(num, 11.).pr(px(7.)))
}
impl Shell {
    pub(super) fn load_archive(&mut self, requested: Option<String>, cx: &mut Context<Self>) {
        self.gacha.revision += 1;
        let revision = self.gacha.revision;
        let desired = requested
            .or_else(|| (!self.gacha.uid.is_empty()).then(|| self.gacha.uid.clone()))
            .or_else(|| self.uid());
        let api = self.api.gacha_log.clone();
        let task = tokio::spawn(async move {
            let mut archives = api.list_archives().await?;
            let uid = desired
                .or_else(|| archives.first().map(|a| a.uid.clone()))
                .unwrap_or_default();
            if !uid.is_empty() && !archives.iter().any(|a| a.uid == uid) {
                archives.insert(
                    0,
                    GachaArchive {
                        uid: uid.clone(),
                        ..Default::default()
                    },
                )
            }
            let stats = api.get_statistics(uid.clone()).await?;
            let rows = api.list_items(uid.clone(), None).await?;
            Ok::<_, AppError>((archives, uid, stats, rows))
        });
        cx.spawn(async move |weak, cx| {
            let result = task
                .await
                .unwrap_or_else(|e| Err(AppError::internal(e.to_string())));
            let _ = weak.update(cx, |s, cx| {
                if s.gacha.revision != revision {
                    return;
                }
                match result {
                    Ok((archives, uid, stats, rows)) => {
                        if s.uid().as_ref() == Some(&uid) {
                            s.home.pools = stats.pools.clone()
                        }
                        if s.gacha.uid != uid {
                            s.gacha.scroll.set_offset(point(px(0.), px(0.)));
                            s.gacha.new_fives.clear()
                        }
                        s.gacha.archives = archives;
                        s.gacha.uid = uid;
                        s.gacha.bind_stats(stats, false);
                        s.gacha.bind_rows(rows);
                    }
                    Err(e) => s.toast(e.to_string(), cx),
                }
                cx.notify()
            });
        })
        .detach()
    }
    fn refresh_gacha(&mut self, mode: Option<RefreshMode>, full: bool, cx: &mut Context<Self>) {
        if self.busy.contains("refresh-gacha") {
            return;
        }
        let url = if mode == Some(RefreshMode::ManualUrl) {
            let link = self.value("gacha-url", cx);
            if link.trim().is_empty() {
                self.toast("请输入祈愿记录链接", cx);
                return;
            }
            self.inputs.remove("gacha-url");
            Some(link.trim().to_string())
        } else {
            None
        };
        self.close();
        self.gacha.full = full;
        self.gacha.known = self
            .gacha
            .stats
            .pools
            .iter()
            .flat_map(|p| p.five_stars.iter().map(|i| i.id.clone()))
            .collect();
        self.gacha.new_fives.clear();
        self.gacha.progress = None;
        let (tx, rx) = async_channel::unbounded::<GachaRefreshProgress>();
        cx.spawn(async move |weak, cx| {
            while let Ok(mut progress) = rx.recv().await {
                if weak
                    .update(cx, |s, cx| {
                        if !s.busy.contains("refresh-gacha") {
                            return;
                        }
                        if let Some(stats) = progress.statistics.take() {
                            s.gacha.bind_stats(stats, true)
                        }
                        s.gacha.progress = Some(progress);
                        cx.notify()
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        self.request(
            "refresh-gacha",
            cx,
            move |api| async move {
                let report = |v| {
                    let _ = tx.try_send(v);
                };
                let first = api
                    .gacha_log
                    .refresh(mode.unwrap_or(RefreshMode::SToken), url, full, report)
                    .await;
                if first.is_err() && mode.is_none() {
                    api.gacha_log
                        .refresh(RefreshMode::WebCache, None, full, report)
                        .await
                } else {
                    first
                }
            },
            move |s, result, cx| {
                s.gacha.progress = None;
                match result {
                    Ok(a) => {
                        s.toast(format!("祈愿已同步，共 {} 抽", a.item_count), cx);
                        s.load_archive(Some(a.uid), cx)
                    }
                    Err(_) if mode.is_none() => {
                        s.gacha.mode = 2;
                        s.open(Dialog::Refresh);
                        s.toast("SToken 与网页缓存均不可用，请手动粘贴祈愿记录链接", cx)
                    }
                    Err(e) => {
                        s.toast(e.to_string(), cx);
                        s.load_archive(None, cx)
                    }
                }
            },
        )
    }
    fn uigf(&mut self, cx: &mut Context<Self>) {
        let import = self.gacha.import;
        let path = self.value("uigf-path", cx).trim().to_owned();
        if Path::new(&path)
            .extension()
            .is_none_or(|e| !e.eq_ignore_ascii_case("json"))
        {
            self.toast("请指定 JSON 文件路径", cx);
            return;
        }
        if !import && Path::new(&path).exists() {
            self.toast("文件已存在，请选择新的导出文件名", cx);
            return;
        }
        let uid = self.gacha.uid.clone();
        if !import && uid.is_empty() {
            self.toast("尚无可导出的祈愿档案", cx);
            return;
        }
        self.job(
            "uigf",
            cx,
            move |api| async move {
                if import {
                    api.gacha_log.import_uigf(path).await
                } else {
                    api.gacha_log.export_uigf(vec![uid], path).await?;
                    Ok(vec![])
                }
            },
            move |s, archives, cx| {
                s.close();
                s.inputs.remove("uigf-path");
                if import {
                    s.toast(format!("已导入 {} 个祈愿档案", archives.len()), cx);
                    s.load_archive(archives.first().map(|a| a.uid.clone()), cx)
                } else {
                    s.toast("已导出 UIGF v4.0 JSON 文件", cx)
                }
            },
        )
    }
    pub(super) fn gacha_dialog(
        &mut self,
        d: Dialog,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.paint;
        let mut footer = row(8.).child(self.cancel(cx));
        if d == Dialog::Refresh {
            let i = self.gacha.mode;
            let mut body = col(12.)
                .child(p.segments(
                    "refresh-mode",
                    &["SToken", "网页缓存", "链接输入"],
                    i,
                    cx,
                    |s, j, _| s.gacha.mode = j,
                ))
                .child(p.note(
                    [
                        "使用当前已登录账号的 SToken 自动获取祈愿记录。",
                        "自动读取本地游戏网页缓存中的祈愿记录链接。",
                        "手动粘贴包含 authkey 的祈愿记录 URL。",
                    ][i],
                ));
            if i == 2 {
                body = body.child(self.input(
                    "gacha-url",
                    "粘贴包含 authkey 的祈愿记录 URL...",
                    "",
                    true,
                    w,
                    cx,
                ))
            }
            footer = footer.child(p.primary("sync", "开始刷新").on_click(act(
                cx,
                move |s, _, cx| {
                    s.refresh_gacha(
                        Some(
                            [
                                RefreshMode::SToken,
                                RefreshMode::WebCache,
                                RefreshMode::ManualUrl,
                            ][i],
                        ),
                        s.gacha.full,
                        cx,
                    )
                },
            )));
            self.modal("刷新祈愿记录", 530., body, footer, cx)
        } else {
            let import = self.gacha.import;
            let input = self.input(
                "uigf-path",
                "输入文件路径，例如 D:\\uigf_v4.json",
                "",
                false,
                w,
                cx,
            );
            let body = col(12.)
                .child(p.segments(
                    "exchange",
                    &["导出 UIGF v4.0", "导入 UIGF JSON"],
                    import as usize,
                    cx,
                    |s, i, _| {
                        s.gacha.import = i == 1;
                        s.inputs.remove("uigf-path");
                    },
                ))
                .child(
                    row(8.).child(div().flex_1().child(input)).child(
                        p.icon("path", "folder", 32.)
                            .on_click(act(cx, move |s, w, cx| {
                                let dialog =
                                    rfd::FileDialog::new().add_filter("UIGF JSON", &["json"]);
                                let path = if import {
                                    dialog.pick_file()
                                } else {
                                    dialog.set_file_name("uigf_v4.json").save_file()
                                };
                                if let Some(path) = path
                                    && let Some(field) = s.inputs.get("uigf-path")
                                {
                                    field.update(cx, |field, cx| {
                                        field.set_value(path.display().to_string(), w, cx)
                                    })
                                }
                            })),
                    ),
                );
            footer = footer.child(
                p.primary("exchange-go", if import { "导入" } else { "导出" })
                    .on_click(act(cx, |s, _, cx| s.uigf(cx))),
            );
            self.modal("UIGF 导入 / 导出", 540., body, footer, cx)
        }
    }

    pub(super) fn gacha_page(&self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.paint;
        let g = &self.gacha;
        let busy = self.busy.contains("refresh-gacha");
        let sync = animate(
            w,
            cx,
            "gacha-sync",
            if busy { 1. } else { 0. },
            Some(0.),
            180,
        );
        let mut controls = row(8.);
        if !g.archives.is_empty() {
            let a = g
                .archives
                .iter()
                .map(|a| format!("{} ({} 抽)", a.uid, a.item_count))
                .collect::<Vec<_>>();
            let labels = a.iter().map(String::as_str).collect::<Vec<_>>();
            controls = controls.child(self.select(
                "archive",
                &labels,
                g.archives.iter().position(|a| a.uid == g.uid).unwrap_or(0),
                cx,
                |s, i, _, cx| {
                    if !s.busy.contains("refresh-gacha")
                        && let Some(a) = s.gacha.archives.get(i)
                    {
                        s.load_archive(Some(a.uid.clone()), cx)
                    }
                },
            ));
        }
        let split = row(0.)
            .child(
                p.base("gacha-refresh", true)
                    .rounded_r_none()
                    .child(glyph("refresh", 14.).text_color(p.on_accent))
                    .when(busy, |b| {
                        b.overflow_hidden().child(shimmer("refresh-loading"))
                    })
                    .child(if busy {
                        "正在刷新…"
                    } else {
                        "刷新祈愿"
                    })
                    .on_click(act(cx, |s, _, cx| s.refresh_gacha(None, false, cx)))
                    .on_mouse_down(
                        MouseButton::Right,
                        cx.listener(|s, _, _, cx| s.refresh_gacha(None, true, cx)),
                    ),
            )
            .child(
                self.select(
                    "refresh-choices",
                    &["SToken 刷新", "网页缓存刷新", "手填链接刷新"],
                    usize::MAX,
                    cx,
                    |s, i, _, cx| {
                        s.gacha.mode = i;
                        s.gacha.full = false;
                        if i == 2 {
                            s.open(Dialog::Refresh)
                        } else {
                            s.refresh_gacha(
                                Some([RefreshMode::SToken, RefreshMode::WebCache][i]),
                                false,
                                cx,
                            )
                        }
                    },
                )
                .w(px(27.))
                .p_0()
                .gap_0()
                .rounded_l_none()
                .bg(p.accent)
                .text_size(px(1.))
                .text_color(transparent_black()),
            );
        controls = controls.child(split).child(
            p.button("open-uigf", "导入 / 导出")
                .on_click(act(cx, |s, _, _| s.open(Dialog::Uigf))),
        );
        let title = format!(
            "档案 UID：{} · 共计 {} 抽",
            if g.uid.is_empty() { "暂无" } else { &g.uid },
            g.count(0, w)
        );
        let mut page = col(14.).child(p.header("GachaLog", "祈愿记录", title, controls));
        if busy {
            let mut strip = row(6.).bg(p.tint).rounded(px(8.)).p(px(8.));
            if let Some(v) = &g.progress {
                strip = strip
                    .child(p.note(format!(
                        "正在同步：{} · 第 {} 页 · 已抓取 {} 条",
                        v.pool_name, v.page, v.fetched_count
                    )))
                    .child(space());
                let rare = v.recent_items.iter().any(|i| i.rank >= 4);
                for r in v
                    .recent_items
                    .iter()
                    .filter(|r| !rare || r.rank >= 4)
                    .take(5)
                {
                    strip = strip.child(p.badge(r.name.clone(), rarity(p, r.rank)))
                }
            } else {
                strip = strip.child(p.note("正在连接祈愿记录接口…"))
            }
            page = page
                .child(sweep(p, "gacha-sync-bar").opacity(sync))
                .child(strip.opacity(sync));
        }
        page = page.child(p.segments(
            "gacha-tabs",
            &["概览", "历史记录", "角色统计", "武器统计"],
            g.tab,
            cx,
            |s, i, _| s.gacha.tab = i,
        ));
        let height = f32::from(w.viewport_size().height) - 176. - if busy { 71. } else { 0. };
        if g.tab != 0 {
            return page.child(self.history(height));
        }
        if g.stats.pools.is_empty() {
            return page.child(p.empty(
                "暂无祈愿记录",
                "点击右上角「刷新祈愿」同步数据，或导入 UIGF 档案。",
            ));
        }
        let width = p.width - (104. + 156. * self.inset.value()) * p.scale;
        let count = g.stats.pools.len() as f32;
        let card_width = ((width * 0.94 - 12. * p.scale * (count - 1.)) / count)
            .max((width * 0.24).clamp(280., 336.));
        let mut cards = row(12. * p.scale)
            .items_stretch()
            .w_full()
            .h(px(height))
            .id("gacha-pools")
            .track_scroll(&g.scroll)
            .overflow_x_scroll()
            .on_mouse_down(
                MouseButton::Left,
                cx.listener(|s, e: &MouseDownEvent, _, _| {
                    s.gacha.drag = Some((e.position.x, s.gacha.scroll.offset().x))
                }),
            )
            .on_mouse_move(cx.listener(|s, e: &MouseMoveEvent, _, cx| {
                if e.pressed_button == Some(MouseButton::Left)
                    && let Some((x, offset)) = s.gacha.drag
                {
                    s.gacha
                        .scroll
                        .set_offset(point(offset + e.position.x - x, px(0.)));
                    cx.notify();
                }
            }))
            .on_mouse_up(
                MouseButton::Left,
                cx.listener(|s, _, _, _| s.gacha.drag = None),
            )
            .on_mouse_up_out(
                MouseButton::Left,
                cx.listener(|s, _, _, _| s.gacha.drag = None),
            );
        for (index, pool) in g.stats.pools.iter().enumerate() {
            let total = g.count(pool.gacha_type, w);
            let current = g
                .progress
                .as_ref()
                .is_some_and(|v| v.gacha_type == pool.gacha_type);
            let emphasis = animate(
                w,
                cx,
                ("sync-pool", pool.gacha_type),
                if current { 1. } else { 0. },
                None,
                180,
            );
            let max = pool.max_pity.max(1) as f32;
            let mut card = p
                .card()
                .w_full()
                .h_full()
                .border_color(p.line.blend(p.outline.opacity(emphasis)))
                .bg(p.surface.blend(p.tint.opacity(emphasis * 0.5)))
                .when(busy && (g.progress.is_none() || current), |c| {
                    c.relative()
                        .child(shimmer(("loading-pool", pool.gacha_type)))
                })
                .child(
                    col(3.)
                        .child(strong(pool.name.clone(), 15.))
                        .child(p.hint(pool.date_range.clone()).truncate()),
                )
                .child(
                    row(5.)
                        .child(strong(total.to_string(), 26.))
                        .child(p.note("抽")),
                )
                .child(
                    row(6.)
                        .child(meter(
                            pool.gacha_type,
                            "距上次五星",
                            format!("{}/{}", pool.pity5, pool.max_pity),
                            pool.pity5 as f32 / max,
                            p.warn,
                        ))
                        .child(meter(
                            pool.gacha_type,
                            "距上次四星",
                            pool.pity4.to_string(),
                            pool.pity4 as f32 / 10.,
                            rarity(p, 4),
                        )),
                )
                .child(
                    row(8.)
                        .child(
                            p.inset()
                                .flex_1()
                                .child(p.hint("总抽数"))
                                .child(strong(format!("{total} 抽"), 14.)),
                        )
                        .child(p.inset().flex_1().child(p.hint("平均出金")).child(strong(
                            if pool.avg5 > 0. {
                                format!("{} 抽", pool.avg5)
                            } else {
                                "--".into()
                            },
                            14.,
                        ))),
                );
            if pool.five_stars.is_empty() {
                card = card.child(p.inset().child(p.note("暂无五星记录")))
            } else {
                let mut list = col(5.)
                    .flex_1()
                    .min_h_0()
                    .id(("fives", index))
                    .overflow_y_scroll();
                for item in &pool.five_stars {
                    let color = if item.pity <= 45 {
                        p.ok
                    } else if item.pity <= 72 {
                        p.warn
                    } else {
                        p.danger
                    };
                    let new = g.new_fives.contains(&item.id)
                        && g.highlight.is_some_and(|v| v.elapsed().as_millis() < 2200);
                    let mut icon = center()
                        .size(px(25.))
                        .rounded_full()
                        .bg(p.inset)
                        .child(text(
                            item.name.chars().next().unwrap_or('?').to_string(),
                            11.,
                        ));
                    if let Some(url) = &item.icon
                        && let Some(image) = media::artwork((url.clone(), 64), w, cx)
                    {
                        icon = center()
                            .size(px(25.))
                            .rounded_full()
                            .overflow_hidden()
                            .child(picture(image, 25.))
                    }
                    let width = (item.pity as f32 / max).clamp(0.12, 1.);
                    let mut line = row(7.)
                        .relative()
                        .px(px(7.))
                        .h(px(35.))
                        .flex_none()
                        .rounded(px(6.))
                        .bg(p.inset)
                        .overflow_hidden()
                        .child(GrowingBar {
                            id: format!("pity-{}-{}", pool.gacha_type, item.id).into(),
                            ratio: width,
                            color: color.opacity(0.24),
                            round: 6.,
                        })
                        .child(icon)
                        .child(text(item.name.clone(), 12.).flex_1().truncate())
                        .child(strong(item.pity.to_string(), 13.).text_color(color));
                    if new {
                        w.request_animation_frame();
                        let t = g.highlight.unwrap().elapsed().as_secs_f32();
                        line = line.border_1().border_color(
                            p.warn.opacity((0.5 + 0.5 * (t * 7.).sin()).clamp(0., 1.)),
                        );
                    }
                    list = list.child(line)
                }
                card = card.child(list)
            }
            cards = cards.child(
                self.stagger(index, w)
                    .w(px(card_width))
                    .flex_none()
                    .h_full()
                    .child(card),
            )
        }
        page.child(cards)
    }
    fn history(&self, height: f32) -> Div {
        let p = self.paint;
        let g = &self.gacha;
        let indexes = g.indexes[g.tab - 1].clone();
        let rows = g.rows.clone();
        if indexes.is_empty() {
            return p.empty("暂无数据", "当前筛选条件下没有可展示的记录。");
        }
        let line = move || {
            row(8.)
                .w_full()
                .h(px(37.))
                .px(px(14.))
                .border_b_1()
                .border_color(p.line)
        };
        let mut head = line().bg(p.inset);
        for (label, width) in [
            ("祈愿时间", 0.26),
            ("名称", 0.21),
            ("类型", 0.12),
            ("卡池", 0.24),
            ("保底抽数", 0.13),
        ] {
            head = head.child(strong(label, 13.).w(relative(width)));
        }
        p.panel().h(px(height)).child(head).child(
            uniform_list(("records", g.tab), indexes.len(), move |range, _, _| {
                range
                    .map(|i| {
                        let r = &rows[indexes[i]];
                        line()
                            .id(("history-item", i))
                            .relative()
                            .child(HoverTint(p.inset, 0.))
                            .child(p.note(r.time.clone()).w(relative(0.26)))
                            .child(row(0.).w(relative(0.21)).child(
                                p.badge(format!("{}★ {}", r.rank, r.name), rarity(p, r.rank)),
                            ))
                            .child(p.note(r.item_type.clone()).w(relative(0.12)))
                            .child(p.note(r.pool_name.clone()).w(relative(0.24)).truncate())
                            .child(p.note(r.pity.to_string()).w(relative(0.13)))
                    })
                    .collect()
            })
            .flex_1()
            .min_h_0(),
        )
    }
}
