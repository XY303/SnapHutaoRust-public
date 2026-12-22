//! Static development catalog from the original three Vue pages.
use super::*;
use gpui_component::slider::{Slider, SliderEvent, SliderState};
#[derive(Default)]
pub struct Wiki {
    filter: [usize; 3],
    selected: [usize; 3],
    tab: usize,
    refine: Option<Entity<SliderState>>,
}
struct Entry {
    kind: usize,
    name: &'static str,
    category: &'static str,
    title: &'static str,
    weapon: &'static str,
    stars: &'static str,
    props: &'static [&'static str],
}
const ENTRIES: &[Entry] = &[
    Entry {
        kind: 0,
        name: "胡桃",
        category: "火",
        title: "雪霁梅香",
        weapon: "长柄武器",
        stars: "5",
        props: &[
            "15552",
            "106",
            "876",
            "暴击伤害 +38.4%",
            "往生秘传枪法 · 蝶引来生 · 安神秘法",
            "1命：处于彼岸蝶舞状态时重击不消耗体力",
            "幽幽大行军",
            "胡桃 · 安神",
        ],
    },
    Entry {
        kind: 0,
        name: "芙宁娜",
        category: "水",
        title: "不休独舞",
        weapon: "单手剑",
        stars: "5",
        props: &[
            "15307",
            "244",
            "696",
            "暴击率 +19.2%",
            "独舞之邀 · 孤心沙龙 · 万众狂欢",
            "2命：气氛值获取效率提升 250%",
            "「普茹斯蒂司」",
            "芙宁娜 · 欢宴",
        ],
    },
    Entry {
        kind: 0,
        name: "纳西妲",
        category: "草",
        title: "白草净华",
        weapon: "法器",
        stars: "5",
        props: &[
            "10360",
            "299",
            "630",
            "元素精通 +115.2",
            "行相 · 所闻遍计 · 心景幻成",
            "2命：蕴种印敌人触发燃烧/绽放可暴击",
            "哈瓦玛玛兹",
            "纳西妲 · 仰望",
        ],
    },
    Entry {
        kind: 0,
        name: "枫原万叶",
        category: "风",
        title: "红叶逐荒波",
        weapon: "单手剑",
        stars: "5",
        props: &[
            "13348",
            "297",
            "807",
            "元素精通 +115.2",
            "我流剑术 · 千早振 · 万叶之一刀",
            "2命：大招领域内全队元素精通 +200",
            "雨奇晴好",
            "枫原万叶 · 秋山",
        ],
    },
    Entry {
        kind: 1,
        name: "护摩之杖",
        category: "长柄武器",
        title: "",
        weapon: "",
        stars: "5",
        props: &[
            "608",
            "暴击伤害 66.2%",
            "生命值提升 20% / 25% / 30% / 35% / 40%，并基于生命值上限获得攻击力加成。",
        ],
    },
    Entry {
        kind: 1,
        name: "若水",
        category: "弓",
        title: "",
        weapon: "",
        stars: "5",
        props: &[
            "542",
            "暴击伤害 88.2%",
            "生命值提升 16% / 20% / 24% / 28% / 32%，周围存在敌人时伤害提升 20% 起。",
        ],
    },
    Entry {
        kind: 1,
        name: "静水流涌之辉",
        category: "单手剑",
        title: "",
        weapon: "",
        stars: "5",
        props: &[
            "542",
            "暴击伤害 88.2%",
            "生命值变化时提升元素战技伤害与生命值上限。",
        ],
    },
    Entry {
        kind: 1,
        name: "西风剑",
        category: "单手剑",
        title: "",
        weapon: "",
        stars: "4",
        props: &[
            "454",
            "元素充能效率 61.3%",
            "暴击时有概率产生少量元素微粒，为角色恢复 6 点元素能量。",
        ],
    },
    Entry {
        kind: 2,
        name: "遗迹守卫",
        category: "自律机关",
        title: "",
        weapon: "",
        stars: "0",
        props: &[
            "物理抗性 70% · 全元素 10%",
            "混沌装置 / 混沌回路 / 混沌炉心",
        ],
    },
    Entry {
        kind: 2,
        name: "圣骸赤鹫",
        category: "异种魔兽",
        title: "",
        weapon: "",
        stars: "0",
        props: &["火元素抗性 70% · 其余 40%", "残毁的横脊 / 密固的横脊"],
    },
    Entry {
        kind: 2,
        name: "若陀龙王",
        category: "值得铭记的强敌",
        title: "",
        weapon: "",
        stars: "0",
        props: &[
            "岩元素抗性 70% · 物理 40%",
            "龙王之冕 / 血玉之枝 / 鎏金之鳞",
        ],
    },
];
const FILTERS: [&[&str]; 3] = [
    &["全部", "火", "水", "风", "草"],
    &["全部", "单手剑", "长柄武器", "弓"],
    &["全部", "自律机关", "异种魔兽", "值得铭记的强敌"],
];
impl Shell {
    pub(super) fn wiki_page(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.paint;
        let (k, icon, title, desc, id, hint) = match self.page {
            Page::Avatars => (
                0,
                "WikiAvatar",
                "角色图鉴（开发中）",
                "检索全角色基础属性、技能倍率、命之座与培养材料",
                "avatar-search",
                "搜索角色名称或称号...",
            ),
            Page::Weapons => (
                1,
                "WikiWeapon",
                "武器图鉴（开发中）",
                "查看武器 90 级基础面板、精炼特效与突破素材",
                "weapon-search",
                "搜索武器名称...",
            ),
            _ => (
                2,
                "WikiMonster",
                "怪物图鉴（开发中）",
                "浏览原魔分类、元素抗性分布与讨伐掉落物",
                "monster-search",
                "搜索怪物名称...",
            ),
        };
        let search = self.search(id, hint, w, cx);
        let query = self.value(id, cx);
        let mut filter = row(6.);
        let selected = self.wiki.filter[k];
        for (i, label) in FILTERS[k].iter().enumerate() {
            filter = filter.child(
                p.chip(("wiki-filter", i), *label, i == selected)
                    .on_click(act(cx, move |s, _, _| s.wiki.filter[k] = i)),
            );
        }
        let entries = ENTRIES.iter().enumerate().filter(|(_, e)| e.kind == k);
        let results = entries
            .clone()
            .filter(|(_, e)| {
                (selected == 0 || e.category == FILTERS[k][selected])
                    && (e.name.contains(&query) || e.title.contains(&query))
            })
            .collect::<Vec<_>>();
        let current = results
            .iter()
            .find(|(i, _)| *i == self.wiki.selected[k])
            .or_else(|| results.first())
            .copied()
            .or_else(|| entries.clone().next())
            .unwrap();
        let mut roster = p.card().gap(px(6.)).w(px(274. * p.scale));
        if results.is_empty() {
            roster = roster.child(
                col(10.)
                    .py(px(24.))
                    .items_center()
                    .child(glyph("inbox", 24.))
                    .child(p.note(["未找到匹配的角色", "未找到匹配的武器", "未找到匹配的怪物"][k])),
            );
        }
        let rarity = |stars: &str| {
            if stars == "5" {
                p.warn
            } else {
                rgb(0xb47ad9).into()
            }
        };
        for (i, e) in results {
            let sub = if k == 0 {
                format!("{} · {}/{}", e.title, e.category, e.weapon)
            } else {
                e.category.into()
            };
            roster = roster.child(
                row(10.)
                    .id(("roster", i))
                    .h(px(56.))
                    .rounded(px(6.))
                    .px(px(10.))
                    .bg(p.inset)
                    .border_1()
                    .border_color(p.line)
                    .cursor_pointer()
                    .relative()
                    .child(HoverTint(p.hover, 7.))
                    .when(i == current.0, |b| b.bg(p.tint).border_color(p.outline))
                    .when(k == 1, |b| {
                        b.child(p.badge(format!("{}★", e.stars), rarity(e.stars)))
                    })
                    .when(k != 1, |b| {
                        b.child(
                            center()
                                .size(px(26.))
                                .rounded_full()
                                .bg(p.inset)
                                .text_color(p.accent_text)
                                .child(e.name.chars().next().unwrap().to_string()),
                        )
                    })
                    .child(col(1.).child(strong(e.name, 14.)).child(p.note(sub)))
                    .on_click(act(cx, move |s, _, _| s.wiki.selected[k] = i)),
            );
        }
        let e = current.1;
        let mut detail = p.card().flex_1().gap(px(16.));
        let kv = |label: &'static str, value: &'static str| {
            row(6.)
                .min_h(px(42.))
                .px(px(11.))
                .py(px(7.))
                .bg(p.inset)
                .rounded(px(6.))
                .border_1()
                .border_color(p.line)
                .child(p.note(label).flex_none())
                .child(space())
                .child(strong(value, 14.).min_w_0())
        };
        match k {
            0 => {
                detail = detail.child(
                    row(10.)
                        .child(
                            col(2.)
                                .flex_1()
                                .child(strong(format!("{} · {}", e.name, e.title), 20.))
                                .child(p.note(format!(
                                    "{}★ · {}元素 · {}",
                                    e.stars, e.category, e.weapon
                                ))),
                        )
                        .child(p.segments(
                            "avatar-tabs",
                            &["基础属性", "技能与命座", "档案与特色料理"],
                            self.wiki.tab,
                            cx,
                            |s, i, _| s.wiki.tab = i,
                        )),
                );
                detail = match self.wiki.tab {
                    0 => detail.child(
                        row(10.).flex_wrap().children(
                            ["90级生命值", "90级攻击力", "90级防御力", "突破成长"]
                                .into_iter()
                                .enumerate()
                                .map(|(i, label)| {
                                    kv(label, e.props[i]).w(relative(0.32)).min_w(px(180.))
                                }),
                        ),
                    ),
                    1 => detail
                        .child(kv("天赋技能", e.props[4]))
                        .child(kv("核心命座", e.props[5])),
                    _ => detail.child(
                        row(10.)
                            .child(kv("特色料理", e.props[6]).flex_1())
                            .child(kv("专属名片", e.props[7]).flex_1()),
                    ),
                };
            }
            1 => {
                let slider = self.wiki.refine.get_or_insert_with(|| {
                    let slider = cx.new(|_| {
                        SliderState::new()
                            .min(1.)
                            .max(5.)
                            .step(1.)
                            .default_value(1.)
                    });
                    cx.subscribe(&slider, |_, _, _: &SliderEvent, cx| cx.notify())
                        .detach();
                    slider
                });
                let rank = slider.read(cx).value().end() as u32;
                detail =
                    detail
                        .child(row(8.).justify_between().child(strong(e.name, 20.)).child(
                            p.badge(format!("{}★ {}", e.stars, e.category), rarity(e.stars)),
                        ))
                        .child(
                            row(10.)
                                .child(kv("90级基础攻击力", e.props[0]).flex_1())
                                .child(kv("副属性", e.props[1]).flex_1()),
                        )
                        .child(
                            row(10.)
                                .p(px(12.))
                                .bg(p.inset)
                                .rounded(px(6.))
                                .child(p.note(format!("精炼等阶：精炼 {rank} 阶")))
                                .child(space())
                                .child(div().w(px(165.)).child(Slider::new(slider).horizontal())),
                        )
                        .child(
                            p.inset()
                                .child(p.note("武器特效"))
                                .child(text(e.props[2], 14.)),
                        );
            }
            _ => {
                detail = detail
                    .child(strong(e.name, 20.))
                    .child(p.note(format!("分类：{}", e.category)))
                    .child(kv("抗性信息", e.props[0]))
                    .child(kv("主要掉落", e.props[1]))
            }
        }
        col(16.)
            .child(p.header(icon, title, desc, div()))
            .child(filter.child(space()).child(search))
            .child(row(10. * p.scale).items_start().child(roster).child(detail))
    }
}
