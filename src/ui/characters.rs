use super::*;
use crate::backend::features::avatar_property::model::*;
use gpui_component::tooltip::Tooltip;
const ELEMENTS: [(&str, &str, u32); 7] = [
    ("pyro", "火", 0xef7938),
    ("hydro", "水", 0x4cc2f1),
    ("anemo", "风", 0x74c2a8),
    ("electro", "雷", 0xaf8ec1),
    ("dendro", "草", 0xa5c83b),
    ("cryo", "冰", 0x9fd6e3),
    ("geo", "岩", 0xfab632),
];
fn element(name: &str) -> Option<usize> {
    let value = name.trim().trim_end_matches("元素");
    ELEMENTS
        .iter()
        .position(|(key, label, _)| value.eq_ignore_ascii_case(key) || value == *label)
}
fn element_mark(name: &str, n: f32) -> Div {
    let mut r = row(3.);
    if let Some(i) = element(name) {
        let (key, label, color) = ELEMENTS[i];
        r = r
            .child(picture(format!("elements/{key}.png"), n))
            .child(text(format!("{label}元素"), 11.).text_color(rgb(color)));
    } else {
        r = r.child(text(name.to_owned(), 11.))
    }
    r
}
fn properties(props: &[PropertyValue]) -> Vec<&PropertyValue> {
    let core = [
        "生命值上限",
        "攻击力",
        "防御力",
        "元素精通",
        "暴击率",
        "暴击伤害",
        "元素充能效率",
    ];
    let positive = |v: &PropertyValue| {
        v.value
            .replace([',', '%', ' '], "")
            .parse::<f64>()
            .is_ok_and(|n| n.is_finite() && n > 0.)
    };
    let mut keep = !props
        .iter()
        .any(|v| !core.contains(&v.name.as_str()) && positive(v));
    props
        .iter()
        .filter(|v| {
            if v.name.is_empty() {
                return false;
            }
            if core.contains(&v.name.as_str()) || positive(v) {
                return true;
            }
            if keep && (v.name.ends_with("元素伤害加成") || v.name == "物理伤害加成") {
                keep = false;
                return true;
            }
            false
        })
        .collect()
}
fn short(name: &str) -> String {
    match name.trim() {
        "生命值百分比" => "生命%".into(),
        "攻击力百分比" => "攻击%".into(),
        "防御力百分比" => "防御%".into(),
        "元素充能效率" => "充能效率".into(),
        "物理伤害加成" => "物伤加成".into(),
        name => name.replace("元素伤害加成", "伤加成"),
    }
}
fn effective(d: &AvatarDetail, name: &str) -> bool {
    let name = name.trim();
    !name.is_empty()
        && (d.recommended_sub_properties.iter().any(|v| v == name)
            || (d.summary.id != 10000054 && matches!(name, "暴击率" | "暴击伤害")))
}
fn sets(items: &[Reliquary]) -> Vec<(&str, usize)> {
    let mut result: Vec<(&str, usize)> = vec![];
    for r in items {
        let name = r.set_name.trim();
        if name.is_empty() {
            continue;
        }
        if let Some(entry) = result.iter_mut().find(|v| v.0 == name) {
            entry.1 += 1
        } else {
            result.push((name, 1))
        }
    }
    result.retain(|e| e.1 >= 2);
    result.sort_by_key(|v| std::cmp::Reverse(v.1));
    result
}
fn slot(r: &Reliquary) -> String {
    if !r.position_name.trim().is_empty() {
        return r.position_name.trim().to_string();
    }
    ["", "生之花", "死之羽", "时之沙", "空之杯", "理之冠"]
        .get(r.position as usize)
        .filter(|v| !v.is_empty())
        .map(|v| v.to_string())
        .unwrap_or_else(|| format!("部位 {}", r.position))
}
fn portrait(url: &str, label: &str, n: f32, w: &mut Window, cx: &mut App) -> Div {
    let base = center()
        .size(px(n))
        .flex_none()
        .rounded(px(7.))
        .overflow_hidden()
        .bg(rgba(0xffffff12));
    if !url.is_empty()
        && let Some(image) = media::artwork((url.to_string(), (2. * n) as u32), w, cx)
    {
        base.child(picture(image, n))
    } else {
        base.child(text(
            label.chars().next().unwrap_or('?').to_string(),
            (n * 0.42).clamp(10., 20.),
        ))
    }
}

#[derive(Default)]
pub struct Characters {
    pub(super) list: Vec<AvatarSummary>,
    pub(super) detail: Option<AvatarDetail>,
    pub(super) selected: u32,
    filter: Option<usize>,
    uid: String,
    revision: u64,
    error: String,
    entered: Option<Instant>,
}
impl Shell {
    pub(super) fn switch_uid(&mut self, uid: String, cx: &mut Context<Self>) {
        self.job(
            "switch-role",
            cx,
            move |api| async move {
                api.account.set_active_game_account(uid.clone()).await?;
                Ok(uid)
            },
            |s, _, cx| {
                s.reload_users(cx);
                s.toast("已切换游戏角色", cx)
            },
        )
    }
    pub(super) fn load_characters(&mut self, refresh: bool, cx: &mut Context<Self>) {
        let Some(uid) = self.uid() else {
            self.characters = Default::default();
            return;
        };
        if self.characters.uid != uid {
            self.characters = Characters {
                uid: uid.clone(),
                ..Default::default()
            };
            self.inputs.remove("char-query");
        }
        if refresh && self.offline {
            return;
        }
        let key = if refresh {
            "avatar-refresh"
        } else {
            "avatar-list"
        };
        if self.busy.contains(key) {
            return;
        }
        self.request(
            key,
            cx,
            move |a| async move {
                let result = if refresh {
                    a.avatar_property.refresh(uid.clone()).await
                } else {
                    a.avatar_property.list(uid.clone()).await
                };
                Ok((uid, result))
            },
            move |s, result, cx| {
                let Ok((uid, result)) = result else { return };
                if s.uid().as_ref() != Some(&uid) {
                    s.load_characters(false, cx);
                    return;
                }
                match result {
                    Ok(list) => {
                        let next = list
                            .iter()
                            .find(|a| a.id == s.characters.selected)
                            .or(list.first())
                            .map(|a| a.id);
                        s.characters.list = list;
                        if let Some(id) = next {
                            s.detail(id, cx)
                        } else {
                            s.characters.detail = None
                        }
                        if refresh {
                            s.toast("角色数据已刷新", cx)
                        }
                    }
                    Err(e) => s.toast(e.to_string(), cx),
                }
            },
        )
    }
    fn detail(&mut self, id: u32, cx: &mut Context<Self>) {
        let Some(uid) = self.uid() else { return };
        let model = &mut self.characters;
        model.selected = id;
        model.revision += 1;
        let rev = model.revision;
        model.detail = None;
        model.error.clear();
        let api = self.api.avatar_property.clone();
        let requested = uid.clone();
        let job = tokio::spawn(async move { api.get_detail(requested, id).await });
        cx.spawn(async move |weak, cx| {
            let result = job
                .await
                .unwrap_or_else(|e| Err(AppError::internal(e.to_string())));
            let _ = weak.update(cx, |s, cx| {
                if s.uid().as_ref() != Some(&uid)
                    || s.characters.revision != rev
                    || s.characters.selected != id
                {
                    return;
                }
                match result {
                    Ok(data) => {
                        s.characters.detail = Some(data);
                        s.characters.entered = Some(Instant::now())
                    }
                    Err(e) => s.characters.error = e.to_string(),
                }
                cx.notify()
            });
        })
        .detach()
    }
    pub(super) fn character_page(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.paint;
        let busy = self.busy.contains("avatar-refresh");
        let active = self.active();
        let accounts = self
            .users
            .iter()
            .flat_map(|u| u.game_accounts.iter())
            .collect::<Vec<_>>();
        let mut actions = row(8.);
        if !accounts.is_empty() {
            let labels = accounts
                .iter()
                .map(|a| format!("{} ({} · {})", a.nickname, a.uid, daily::region(&a.region)))
                .collect::<Vec<_>>();
            let uids = accounts.iter().map(|a| a.uid.clone()).collect::<Vec<_>>();
            actions = actions.child(self.select(
                "char-uid",
                &labels.iter().map(String::as_str).collect::<Vec<_>>(),
                accounts.iter().position(|a| a.is_active).unwrap_or(0),
                cx,
                move |s, i, _, cx| {
                    if !s.busy.contains("avatar-refresh") {
                        s.switch_uid(uids[i].clone(), cx)
                    }
                },
            ));
        }
        actions = actions
            .child(
                p.button("manage-accounts", "管理账号")
                    .on_click(act(cx, |s, w, cx| {
                        s.open_accounts(cx);
                        s.login.anchor = Some(w.mouse_position())
                    })),
            )
            .child(
                p.base("refresh-chars", true)
                    .child(glyph("refresh", 14.).text_color(p.on_accent))
                    .when(busy, |b| {
                        b.overflow_hidden().child(shimmer("refresh-loading"))
                    })
                    .child(if busy {
                        "刷新中…"
                    } else {
                        "刷新角色数据"
                    })
                    .when(active.is_none(), |b| b.opacity(0.4))
                    .when(active.is_some() && !busy, |b| {
                        b.on_click(act(cx, |s, _, cx| s.load_characters(true, cx)))
                    }),
            );
        let mut subtitle = active
            .map(|a| {
                format!(
                    "当前账号：{} ({} · {})",
                    a.nickname,
                    a.uid,
                    daily::region(&a.region)
                )
            })
            .unwrap_or("未登录账号，请先选择或添加米哈游 / HoYoLAB 账号".into());
        if !self.characters.list.is_empty() {
            subtitle += &format!(" · 共 {} 名角色", self.characters.list.len())
        }
        let page = col(12.).child(p.header("AvatarProperty", "我的角色", subtitle, actions));
        let height = f32::from(w.viewport_size().height) - 123.;
        if active.is_none() {
            return page.child(
                p.empty(
                    "尚未登录游戏账号",
                    "请先登录米哈游 / HoYoLAB 账号并绑定游戏角色，再同步角色面板与圣遗物评分。",
                )
                .h(px(height))
                .child(
                    p.primary("sign-in", "登录账号")
                        .on_click(act(cx, |s, _, cx| s.open_accounts(cx))),
                ),
            );
        }
        if self.characters.list.is_empty() {
            return page.child(
                p.empty(
                    "暂无本地角色缓存",
                    "从米游社 / HoYoLAB 战绩同步当前账号的角色属性、武器、天赋与圣遗物评分。",
                )
                .h(px(height))
                .child(
                    p.primary(
                        "sync-chars",
                        if busy {
                            "正在同步…"
                        } else {
                            "立即同步角色"
                        },
                    )
                    .on_click(act(cx, |s, _, cx| s.load_characters(true, cx))),
                ),
            );
        }
        let query = self.value("char-query", cx).trim().to_lowercase();
        let width = p.width - (104. + 156. * self.inset.value()) * p.scale;
        let mut roster = p
            .card()
            .h_full()
            .w(px((width * 0.23).clamp(217., 301.)))
            .child(
                self.search("char-query", "搜索角色（如：胡桃）", w, cx)
                    .w_full(),
            );
        let model = &self.characters;
        let available = (0..7)
            .filter(|i| model.list.iter().any(|a| element(&a.element) == Some(*i)))
            .collect::<Vec<_>>();
        if available.len() > 1 {
            let mut filter = row(4.).flex_wrap().child(
                p.chip("all-elements", "全部", model.filter.is_none())
                    .px(px(8.))
                    .on_click(act(cx, |s, _, _| s.characters.filter = None)),
            );
            for i in available {
                let (code, label, _) = ELEMENTS[i];
                filter = filter.child(
                    p.base(("elem", i), false)
                        .rounded_full()
                        .px(px(7.))
                        .gap(px(3.))
                        .h(px(26.))
                        .text_size(px(11.))
                        .when(model.filter == Some(i), |b| {
                            b.bg(p.tint).border_color(p.outline)
                        })
                        .child(picture(format!("elements/{code}.png"), 12.))
                        .child(label)
                        .on_click(act(cx, move |s, _, _| s.characters.filter = Some(i))),
                );
            }
            roster = roster.child(filter)
        }
        if busy {
            roster = roster.relative().child(shimmer("roster-loading"))
        }
        let mut list = col(6.)
            .flex_1()
            .min_h_0()
            .id("char-list")
            .overflow_y_scroll();
        let mut count = 0;
        for a in model.list.iter().filter(|a| {
            model.filter.is_none_or(|i| element(&a.element) == Some(i))
                && a.name.to_lowercase().contains(&query)
        }) {
            count += 1;
            let id = a.id;
            let meta = col(3.)
                .flex_1()
                .child(
                    row(4.)
                        .child(strong(a.name.clone(), 13.).flex_1().truncate())
                        .child(p.hint(format!("{}命", a.constellation))),
                )
                .child(
                    row(4.)
                        .child(p.hint(format!("Lv.{}", a.level)))
                        .child(element_mark(&a.element, 11.))
                        .child(p.hint(format!("好感 {}", a.fetter))),
                );
            list = list.child(
                row(8.)
                    .id(("character", id))
                    .h(px(58.))
                    .px(px(8.))
                    .flex_none()
                    .cursor_pointer()
                    .bg(p.inset)
                    .border_1()
                    .border_color(p.line)
                    .rounded(px(7.))
                    .relative()
                    .child(HoverTint(p.hover, 7.))
                    .when(model.selected == id, |r| {
                        r.bg(p.tint).border_color(p.outline)
                    })
                    .child(portrait(&a.icon, &a.name, 38., w, cx))
                    .child(meta)
                    .on_click(act(cx, move |s, _, cx| s.detail(id, cx))),
            )
        }
        if count == 0 {
            list = list
                .items_center()
                .justify_center()
                .child(p.note("未找到符合条件的角色"))
                .child(
                    p.small("clear-filter", "清除筛选")
                        .on_click(act(cx, |s, _, _| {
                            s.characters.filter = None;
                            s.inputs.remove("char-query");
                        })),
                )
        }
        let mut panel = p
            .card()
            .flex_1()
            .h_full()
            .relative()
            .id("detail")
            .overflow_y_scroll();
        if !model.error.is_empty() {
            panel = panel
                .child(p.note(model.error.clone()).text_color(p.danger))
                .child(
                    p.small("retry-detail", "重试加载")
                        .on_click(act(cx, |s, _, cx| s.detail(s.characters.selected, cx))),
                )
        } else if let Some(detail) = &model.detail {
            let t = if cx.reduce_motion() {
                1.
            } else {
                model
                    .entered
                    .map_or(1., |v| (v.elapsed().as_secs_f32() / 0.28).min(1.))
            };
            if t < 1. {
                w.request_animation_frame()
            }
            panel = panel.child(
                self.showcase(detail, width, w, cx)
                    .opacity(t)
                    .relative()
                    .top(px(6. * (1. - t))),
            )
        } else {
            let mut placeholders = col(12.);
            for height in [55., 135., 170.] {
                let mut band = div()
                    .h(px(height))
                    .bg(p.inset)
                    .rounded(px(10.))
                    .relative()
                    .overflow_hidden();
                if !cx.reduce_motion() {
                    band = band.child(shimmer(("skeleton", height as usize)))
                }
                placeholders = placeholders.child(band);
            }
            panel = panel.child(placeholders)
        }
        page.child(
            row(12. * p.scale)
                .h(px(height))
                .items_stretch()
                .child(roster.child(list))
                .child(panel),
        )
    }

    fn showcase(
        &self,
        d: &AvatarDetail,
        width: f32,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.paint;
        let a = &d.summary;
        let art = if d.image.is_empty() {
            None
        } else {
            media::artwork((d.image.clone(), 960), w, cx)
        };
        let with_art = art.is_some() && width > 950.;
        let mut stage = div().relative().flex_none().min_h(px(274.)).w_full();
        let art_t = animate(
            w,
            cx,
            ("showcase-art", a.id),
            if art.is_some() { 1. } else { 0. },
            Some(0.),
            280,
        );
        if let Some(img_data) = art {
            stage = stage.child(
                img(img_data)
                    .absolute()
                    .right_0()
                    .top_0()
                    .w(relative(0.53 + 0.05 * art_t))
                    .h_full()
                    .object_fit(ObjectFit::Contain)
                    .opacity(art_t * if with_art { 1. } else { 0.18 }),
            )
        }
        let mut status = row(6.).child(p.note(format!(
            "Lv.{}　{} 命　好感 {}",
            a.level, a.constellation, a.fetter
        )));
        if d.refreshed_at > 0
            && let Some(date) = chrono::DateTime::from_timestamp(d.refreshed_at, 0)
        {
            status = status.child(
                p.hint(
                    date.with_timezone(&chrono::Local)
                        .format("· %Y.%m.%d %H:%M 更新")
                        .to_string(),
                ),
            )
        }
        let hero = row(9.).child(portrait(&a.icon, &a.name, 46., w, cx)).child(
            col(4.)
                .child(
                    row(8.)
                        .child(strong(a.name.clone(), 20.))
                        .child(p.badge(
                            format!("{}★", a.rarity),
                            if a.rarity >= 5 {
                                p.warn
                            } else {
                                rgb(0xb47ad9).into()
                            },
                        ))
                        .child(element_mark(&a.element, 15.)),
                )
                .child(status),
        );
        let mut weapon = row(6.).flex_1().bg(p.inset).rounded(px(7.)).p(px(7.));
        if let Some(v) = &d.weapon {
            weapon = weapon.child(portrait(&v.icon, &v.name, 35., w, cx)).child(
                col(3.)
                    .flex_1()
                    .child(strong(v.name.clone(), 12.).truncate())
                    .child(
                        row(3.)
                            .child(p.hint(format!("Lv.{}", v.level)))
                            .child(p.badge(format!("精炼 {} 阶", v.refinement), p.accent_text)),
                    ),
            )
        } else {
            weapon = weapon.child(p.note("暂无武器数据"))
        }
        let mut talents = row(4.)
            .flex_wrap()
            .flex_1()
            .bg(p.inset)
            .rounded(px(7.))
            .p(px(6.));
        for (i, v) in d.skills.iter().enumerate() {
            let title = if v.name.is_empty() {
                format!("天赋 {}", i + 1)
            } else {
                v.name.clone()
            };
            talents = talents.child(
                col(1.)
                    .id(("skill", i))
                    .min_w(px(46.))
                    .flex_1()
                    .items_center()
                    .child(portrait(&v.icon, &(i + 1).to_string(), 22., w, cx))
                    .child(text(title.clone(), 10.).max_w_full().truncate())
                    .child(strong(format!("Lv.{}", v.level), 11.))
                    .tooltip(move |w, cx| Tooltip::new(title.clone()).build(w, cx)),
            )
        }
        if d.skills.is_empty() {
            talents = talents.child(p.hint("暂无天赋数据"))
        }
        let mut info = col(8.)
            .w_full()
            .when(with_art, |c| {
                c.w(relative(1. - 0.42 * art_t))
                    .min_w(px(364.))
                    .max_w(px(588.))
            })
            .child(hero)
            .child(row(8.).items_stretch().child(weapon).child(talents));
        let columns = if with_art || width < 945. { 2 } else { 4 };
        let values = properties(&d.properties);
        for group in values.chunks(columns) {
            let mut line = row(6.);
            for v in group {
                line = line.child(
                    row(4.)
                        .h(px(31.))
                        .rounded(px(6.))
                        .bg(p.inset)
                        .px(px(7.))
                        .flex_1()
                        .child(p.hint(short(&v.name)).flex_1().truncate())
                        .child(strong(v.value.clone(), 13.)),
                )
            }
            for _ in group.len()..columns {
                line = line.child(space())
            }
            info = info.child(line)
        }
        if values.is_empty() {
            info = info.child(p.note("暂无面板属性数据"))
        }
        let mut tags = row(5.).flex_wrap().flex_1().child(p.note("圣遗物搭配"));
        let active = sets(&d.reliquaries);
        if active.is_empty() {
            tags = tags.child(p.badge("散件搭配", p.sub))
        }
        for (name, count) in active {
            tags = tags.child(p.badge(format!("{name} ×{count}"), p.accent_text))
        }
        if !d.recommended_sub_properties.is_empty() {
            tags = tags.child(p.hint("推荐："));
            for name in &d.recommended_sub_properties {
                tags = tags.child(p.badge(short(name), p.sub))
            }
        } else if !d.reliquaries.is_empty() && d.total_score.is_none() {
            tags = tags.child(p.hint("未返回推荐副词条，暂不计分"))
        }
        let mut scores = row(5.).child(tags);
        if let Some(total) = d.total_score.filter(|v| v.is_finite()) {
            scores = scores.child(
                row(4.)
                    .bg(p.tint)
                    .rounded_full()
                    .px(px(9.))
                    .py(px(4.))
                    .child(p.hint("总评分"))
                    .child(strong(format!("{total:.1}"), 16.).text_color(p.accent_text))
                    .child(p.hint("分")),
            )
        }
        let mut result = col(10.).flex_none().child(stage.child(info)).child(scores);
        let columns = if width < 940. { 3 } else { 5 };
        for (line_no, group) in d.reliquaries.chunks(columns).enumerate() {
            let mut strip = row(6.).items_stretch();
            for (j, r) in group.iter().enumerate() {
                let pos = slot(r);
                let id = line_no * columns + j;
                let mut title = row(3.).child(strong(r.name.clone(), 11.).truncate().flex_1());
                if let Some(score) = r.score.filter(|v| v.is_finite()) {
                    title = title.child(strong(format!("{score:.1}"), 11.).text_color(p.warn))
                }
                let mut relic = p
                    .inset()
                    .p(px(7.))
                    .flex_1()
                    .gap(px(5.))
                    .child(
                        row(4.).child(portrait(&r.icon, &pos, 26., w, cx)).child(
                            col(1.)
                                .flex_1()
                                .child(title)
                                .child(p.hint(format!("+{} · {pos}", r.level)).truncate()),
                        ),
                    )
                    .child(
                        row(2.)
                            .border_b_1()
                            .border_color(p.line)
                            .pb(px(4.))
                            .child(p.hint(short(&r.main_property.name)).flex_1().truncate())
                            .child(strong(r.main_property.value.clone(), 12.)),
                    );
                for (k, sub) in r.sub_properties.iter().enumerate() {
                    let ok = effective(d, &sub.name);
                    let mut tip = sub.name.clone();
                    if ok {
                        tip += "（计分有效词条）"
                    }
                    let mut subline = row(2.)
                        .id(("subprop", id * 100 + k))
                        .h(px(18.))
                        .when(ok, |r| {
                            r.child(div().size(px(4.)).rounded_full().bg(p.accent))
                        })
                        .child(
                            text(short(&sub.name), 10.)
                                .text_color(if ok { p.accent_text } else { p.sub })
                                .truncate()
                                .flex_1(),
                        )
                        .child(strong(sub.value.clone(), 10.));
                    if let Some(times) = sub.times {
                        tip += &if times > 0 {
                            format!(" · 强化 {times} 次")
                        } else {
                            " · 未强化".to_string()
                        };
                        let color = match times {
                            0 => p.muted,
                            1 => p.sub,
                            2 | 3 => p.accent_text,
                            _ => p.warn,
                        };
                        subline = subline.child(
                            text(format!("+{times}"), 10.)
                                .text_color(color)
                                .bg(color.opacity(0.15))
                                .rounded(px(3.))
                                .px(px(2.)),
                        );
                    }
                    relic = relic.child(
                        subline.tooltip(move |w, cx| Tooltip::new(tip.clone()).build(w, cx)),
                    );
                }
                strip = strip.child(relic)
            }
            for _ in group.len()..columns {
                strip = strip.child(space())
            }
            result = result.child(strip)
        }
        if d.reliquaries.is_empty() {
            result = result.child(p.inset().child(p.note("暂无圣遗物数据")))
        }
        result
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn aliases() {
        for (i, (key, c, _)) in ELEMENTS.iter().enumerate() {
            assert_eq!(element(&key.to_uppercase()), Some(i));
            assert_eq!(element(&format!(" {c}元素 ")), Some(i));
        }
        assert_eq!(element(""), None)
    }
    #[::core::prelude::v1::test]
    fn balanced_panel() {
        let prop = |n: &str, v: &str| PropertyValue {
            name: n.into(),
            value: v.into(),
            times: None,
        };
        let mut x = vec![
            prop("暴击率", "-100%"),
            prop("火元素伤害加成", "0%"),
            prop("物理伤害加成", "0"),
        ];
        assert_eq!(properties(&x)[1].name, "火元素伤害加成");
        x.push(prop("治疗加成", "10.5%"));
        assert_eq!(properties(&x)[1].name, "治疗加成");
        assert_eq!(properties(&x).len(), 2);
    }
    #[::core::prelude::v1::test]
    fn set_order() {
        let x = ["B", "A", "A", "C", "B"].map(|n| Reliquary {
            set_name: n.into(),
            ..Default::default()
        });
        assert_eq!(sets(&x), vec![("B", 2), ("A", 2)]);
        assert_eq!(
            slot(&Reliquary {
                position: 5,
                ..Default::default()
            }),
            "理之冠"
        );
    }
    #[::core::prelude::v1::test]
    fn kokomi() {
        let mut d = AvatarDetail::default();
        assert!(effective(&d, "暴击率"));
        d.summary.id = 10000054;
        assert!(!effective(&d, "暴击率"));
        d.recommended_sub_properties.push("暴击率".into());
        assert!(effective(&d, "暴击率"));
    }
}
