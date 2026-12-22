//! 米游社 / HoYoLAB 角色详情与展示模型的转换。
use super::super::model::*;
use crate::backend::core::{AppError, AppResult};
use serde::Deserialize;
use std::collections::HashMap;

#[derive(Deserialize)]
pub(super) struct Character {
    pub base: Base,
    weapon: Option<Weapon>,
    relics: Option<Vec<Relic>>,
    selected_properties: Vec<Stat>,
    skills: Vec<Skill>,
    recommend_relic_property: Option<Recommendations>,
}

#[derive(Deserialize)]
pub(super) struct Base {
    pub id: u32,
    name: String,
    #[serde(default)]
    icon: String,
    #[serde(default, deserialize_with = "portrait_url")]
    image: String,
    element: String,
    level: u32,
    rarity: i32,
    fetter: u8,
    actived_constellation_num: u8,
}

#[derive(Deserialize)]
struct Weapon {
    id: u32,
    name: String,
    level: u32,
    affix_level: u8,
    #[serde(default)]
    icon: String,
}

#[derive(Deserialize)]
struct Skill {
    skill_id: u32,
    skill_type: u8,
    level: u32,
    #[serde(default)]
    name: String,
    #[serde(default)]
    icon: String,
}

#[derive(Deserialize)]
struct Stat {
    property_type: u32,
    #[serde(alias = "final")]
    value: String,
    #[serde(default)]
    times: Option<u32>,
}

#[derive(Deserialize)]
struct Relic {
    id: u32,
    name: String,
    icon: String,
    pos: u8,
    level: u32,
    rarity: u8,
    #[serde(default)]
    pos_name: String,
    set: Option<SetName>,
    main_property: Stat,
    sub_property_list: Option<Vec<Stat>>,
}
#[derive(Deserialize)]
struct SetName {
    name: String,
}
#[derive(Deserialize)]
struct Recommendations {
    recommend_properties: Option<Recommended>,
}
#[derive(Deserialize)]
struct Recommended {
    sub_property_list: Option<Vec<u32>>,
}

const PROPERTIES: &[(u32, &str)] = &[
    (2000, "生命值上限"),
    (2001, "攻击力"),
    (2002, "防御力"),
    (28, "元素精通"),
    (999999, "体力上限"),
    (20, "暴击率"),
    (22, "暴击伤害"),
    (26, "治疗加成"),
    (27, "受治疗加成"),
    (23, "元素充能效率"),
    (80, "冷却缩减"),
    (81, "护盾强效"),
    (40, "火元素伤害加成"),
    (50, "火元素抗性"),
    (42, "水元素伤害加成"),
    (52, "水元素抗性"),
    (43, "草元素伤害加成"),
    (53, "草元素抗性"),
    (41, "雷元素伤害加成"),
    (51, "雷元素抗性"),
    (44, "风元素伤害加成"),
    (54, "风元素抗性"),
    (46, "冰元素伤害加成"),
    (56, "冰元素抗性"),
    (45, "岩元素伤害加成"),
    (55, "岩元素抗性"),
    (30, "物理伤害加成"),
    (29, "物理抗性"),
    (1, "基础生命值"),
    (2, "生命值"),
    (3, "生命值百分比"),
    (4, "基础攻击力"),
    (5, "攻击力"),
    (6, "攻击力百分比"),
    (7, "基础防御力"),
    (8, "防御力"),
    (9, "防御力百分比"),
];
fn label(id: u32) -> String {
    PROPERTIES
        .iter()
        .find(|p| p.0 == id)
        .map(|p| p.1.to_owned())
        .unwrap_or_else(|| format!("属性 {id}"))
}
impl Stat {
    fn display_sub_property(self) -> PropertyValue {
        PropertyValue {
            times: self.times,
            ..self.display()
        }
    }

    fn display(self) -> PropertyValue {
        PropertyValue {
            name: label(self.property_type),
            value: self.value,
            times: None,
        }
    }
}

// 对应 C# ReliquaryScoreCalculator，百分比以面板显示的数值计算。
pub(super) fn score_stat(id: u32, recommended: &[u32], prop: u32, text: &str) -> Option<f64> {
    let crit = id != 10000054;
    let weight = if crit && matches!(prop, 20 | 22) {
        1.0
    } else if recommended.contains(&prop) {
        if matches!(prop, 2 | 5 | 8) { 0.5 } else { 1.0 }
    } else if prop == 23 {
        if !crit && !recommended.contains(&22) {
            1.0
        } else if matches!(id, 10000106 | 10000114) {
            0.0
        } else {
            0.2
        }
    } else {
        0.0
    };
    let factor = match prop {
        20 => 2.0,
        22 => 1.0,
        28 => 0.33,
        23 => 1.1979,
        3 | 6 => 1.33,
        9 => 1.06,
        5 => 0.398 * 0.5,
        2 => 0.026 * 0.66,
        8 => 0.335 * 0.66,
        _ => 0.0,
    };
    if weight == 0.0 || factor == 0.0 {
        return Some(0.0);
    }
    let value = text
        .trim()
        .trim_end_matches('%')
        .replace(',', "")
        .parse::<f64>()
        .ok()?;
    let score = value * weight * factor;
    (score.is_finite() && score >= 0.0).then_some(score)
}

// 上游可能显式返回 null，不能因此丢弃整批角色。
fn portrait_url<'de, D: serde::Deserializer<'de>>(d: D) -> Result<String, D::Error> {
    Ok(Option::<String>::deserialize(d)?.unwrap_or_default())
}

fn official(url: String) -> String {
    if url::Url::parse(&url).is_ok_and(|u| {
        u.scheme() == "https"
            && u.host_str().is_some_and(|host| {
                [
                    ".mihoyo.com",
                    ".hoyoverse.com",
                    ".hoyolab.com",
                    ".hoyoverse.cn",
                    ".miyoushe.com",
                ]
                .iter()
                .any(|suffix| host.ends_with(suffix))
            })
    }) {
        url
    } else {
        String::new()
    }
}

impl Character {
    pub(super) fn convert(
        mut self,
        icons: &HashMap<String, String>,
        now: i64,
    ) -> AppResult<AvatarDetail> {
        let base = self.base;
        if base.name.trim().is_empty() || base.level == 0 || self.selected_properties.is_empty() {
            return Err(AppError::internal(format!(
                "角色 {} 的面板数据不完整",
                base.id
            )));
        }
        let icon = icons
            .get(&base.name)
            .cloned()
            .unwrap_or_else(|| official(base.icon));
        let summary = AvatarSummary {
            id: base.id,
            name: base.name,
            icon,
            element: base.element,
            level: base.level,
            rarity: if base.rarity == 105 {
                5
            } else {
                base.rarity.unsigned_abs().min(255) as u8
            },
            constellation: base.actived_constellation_num,
            fetter: base.fetter,
        };
        let weapon = self.weapon.map(|w| EquippedWeapon {
            id: w.id,
            level: w.level,
            refinement: w.affix_level,
            icon: icons
                .get(&w.name)
                .cloned()
                .unwrap_or_else(|| official(w.icon)),
            name: w.name,
        });
        self.selected_properties.sort_by_key(|p| {
            PROPERTIES
                .iter()
                .position(|v| v.0 == p.property_type)
                .unwrap_or(usize::MAX)
        });
        let properties = self
            .selected_properties
            .into_iter()
            .map(Stat::display)
            .collect();
        let skills = self
            .skills
            .into_iter()
            .filter(|s| s.skill_type == 1)
            .map(|s| SkillLevel {
                id: s.skill_id,
                level: s.level,
                name: s.name,
                icon: official(s.icon),
            })
            .collect();
        let recommended = self
            .recommend_relic_property
            .and_then(|r| r.recommend_properties)
            .and_then(|r| r.sub_property_list);
        let mut reliquaries: Vec<_> = self
            .relics
            .unwrap_or_default()
            .into_iter()
            .map(|r| {
                let subs = r.sub_property_list.unwrap_or_default();
                let score = recommended.as_ref().and_then(|props| {
                    subs.iter()
                        .map(|s| score_stat(summary.id, props, s.property_type, &s.value))
                        .sum::<Option<f64>>()
                });
                Reliquary {
                    id: r.id,
                    name: r.name,
                    icon: official(r.icon),
                    position: r.pos,
                    position_name: r.pos_name,
                    level: r.level,
                    rarity: r.rarity,
                    set_name: r.set.map(|set| set.name).unwrap_or_default(),
                    main_property: r.main_property.display(),
                    sub_properties: subs.into_iter().map(Stat::display_sub_property).collect(),
                    score,
                }
            })
            .collect();
        reliquaries.sort_by_key(|r| r.position);
        let total_score = if reliquaries.is_empty() {
            None
        } else {
            reliquaries.iter().map(|r| r.score).sum()
        };
        Ok(AvatarDetail {
            summary,
            image: official(base.image),
            weapon,
            properties,
            skills,
            reliquaries,
            total_score,
            recommended_sub_properties: recommended
                .unwrap_or_default()
                .into_iter()
                .map(label)
                .collect(),
            refreshed_at: now,
        })
    }
}
