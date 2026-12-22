use serde::{Deserialize, Serialize};

#[derive(Copy, Clone, Debug, PartialEq, Eq, Hash, Default)]
pub enum Page {
    #[default]
    Home,
    Feedback,
    Launch,
    Gacha,
    Daily,
    Characters,
    Avatars,
    Weapons,
    Monsters,
    Settings,
}
pub const NAV: [(Page, &str, &str); 10] = [
    (Page::Home, "主页", "Announcement"),
    (Page::Feedback, "反馈中心", "Feedback"),
    (Page::Launch, "启动游戏", "LaunchGame"),
    (Page::Gacha, "祈愿记录", "GachaLog"),
    (Page::Daily, "实时便笺", "DailyNote"),
    (Page::Characters, "我的角色", "AvatarProperty"),
    (Page::Avatars, "角色图鉴", "WikiAvatar"),
    (Page::Weapons, "武器图鉴", "WikiWeapon"),
    (Page::Monsters, "怪物图鉴", "WikiMonster"),
    (Page::Settings, "设置", "settings"),
];
pub const CARDS: [&str; 6] = [
    "实时便笺",
    "旅行者札记",
    "米游社签到",
    "保底计数",
    "周历与材料",
    "启动游戏",
];
#[derive(Serialize, Deserialize)]
#[serde(default)]
pub struct Preferences {
    pub pinned: bool,
    pub collapse: bool,
    pub show: [bool; 5],
    pub order: [usize; 5],
    pub update: bool,
    pub auto_sign: bool,
    pub material: usize,
    pub uigf: usize,
    pub domain: usize,
    pub background: usize,
    pub pause_video: bool,
}
impl Default for Preferences {
    fn default() -> Self {
        Self {
            pinned: false,
            collapse: false,
            show: [true, true, true, false, false],
            order: [0, 1, 2, 3, 4],
            update: true,
            auto_sign: false,
            material: 0,
            uigf: 0,
            domain: 0,
            background: 0,
            pause_video: false,
        }
    }
}
impl Preferences {
    pub fn sanitize(&mut self) {
        let mut check = self.order;
        check.sort();
        if check != [0, 1, 2, 3, 4] {
            self.order = Self::default().order
        }
        self.material = self.material.min(3);
        self.uigf = self.uigf.min(1);
        self.domain = self.domain.min(2);
    }
}

#[derive(Clone, Copy, PartialEq, Debug)]
pub enum Dialog {
    External,
    Account,
    RemoveUser,
    Refresh,
    Uigf,
    Path,
    Convert,
    Package,
    Risk,
    Disclaimer,
    Notify,
    Webhook,
    RemoveNote(usize),
    Announcement(usize),
    ClearCache,
}
