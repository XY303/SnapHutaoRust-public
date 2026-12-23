use super::*;
use crate::backend::features::launch_game::{
    conversion_progress::{ConversionItem, ConversionProgress, ItemStatus},
    model::GameChannel,
    package::{Kind, Plan, Progress, Request},
};

const CHANNELS: [GameChannel; 3] = [
    GameChannel::Official,
    GameChannel::Bilibili,
    GameChannel::Oversea,
];
const CHANNEL_NAMES: [&str; 3] = [
    "国服官服 · 天空岛 (Official)",
    "国服 B 服 · 世界树 (Bilibili)",
    "国际服 · Global (Oversea)",
];
const KINDS: [Kind; 3] = [Kind::Install, Kind::Update, Kind::Predownload];
const LANGS: [(&str, &str); 4] = [
    ("zh-cn", "中文"),
    ("en-us", "英语"),
    ("ja-jp", "日语"),
    ("ko-kr", "韩语"),
];
const STEPS: [&str; 4] = ["metadata", "download", "install", "finish"];
const PHASES: [(&str, &str); 4] = [
    ("metadata", "检查区服清单"),
    ("resources", "准备差异资源"),
    ("channel", "准备渠道 SDK 与配置"),
    ("install", "备份并安装游戏文件"),
];

#[derive(Default)]
pub struct Launch {
    target: usize,
    pub error: String,
    pub status: String,
    pub conversion: Conversion,
    pub package: Package,
    saving: bool,
}
#[derive(Default)]
pub struct Conversion {
    phases: HashMap<&'static str, Phase>,
    active: &'static str,
    outcome: String,
    error: bool,
}
#[derive(Default)]
struct Phase {
    done: usize,
    total: usize,
    items: Vec<ConversionItem>,
}
impl Conversion {
    pub(super) fn failed(&mut self, message: String) {
        self.error = true;
        self.outcome = message;
    }
    fn apply(&mut self, update: ConversionProgress) {
        self.active = update.phase;
        let phase = self.phases.entry(update.phase).or_default();
        phase.done = update.completed;
        phase.total = update.total;
        for item in update.items {
            if let Some(old) = phase.items.iter_mut().find(|i| i.id == item.id) {
                *old = item
            } else {
                phase.items.push(item)
            }
        }
    }
}
impl Phase {
    fn counts(&self) -> (usize, usize) {
        if self.total > 0 {
            (self.done, self.total)
        } else {
            (
                self.items
                    .iter()
                    .filter(|i| matches!(i.status, ItemStatus::Completed))
                    .count(),
                self.items.len(),
            )
        }
    }
}
#[derive(Default, PartialEq, Eq)]
enum Stage {
    #[default]
    Setup,
    Running,
    Cancelled,
    Failed,
    Finished,
}
pub struct Package {
    kind: usize,
    channel: usize,
    languages: [bool; 4],
    plan: Option<(Request, Plan)>,
    stage: Stage,
    error: String,
    progress: Option<Progress>,
    cancel: bool,
    speed: f32,
    sample: Option<(Instant, u64)>,
    directory: String,
}
impl Default for Package {
    fn default() -> Self {
        Self {
            kind: 0,
            channel: 0,
            languages: [true, false, false, false],
            plan: None,
            stage: Stage::Setup,
            error: String::new(),
            progress: None,
            cancel: false,
            speed: 0.,
            sample: None,
            directory: String::new(),
        }
    }
}
impl Package {
    fn title(&self) -> &'static str {
        ["下载与安装游戏", "更新游戏", "游戏资源预下载"][self.kind]
    }
    fn toggle(&mut self, index: usize) -> bool {
        if self.languages[index] && self.languages.iter().filter(|&&on| on).count() == 1 {
            return false;
        }
        self.languages[index] = !self.languages[index];
        self.invalidate();
        true
    }
    fn reset(&mut self) {
        self.stage = Stage::Setup;
        self.invalidate();
        self.progress = None;
        self.cancel = false;
        self.sample = None;
        self.speed = 0.
    }
    pub(super) fn invalidate(&mut self) {
        self.plan = None;
        self.error.clear()
    }
    fn step(&self) -> usize {
        self.progress
            .as_ref()
            .and_then(|v| STEPS.iter().position(|&p| p == v.phase))
            .unwrap_or_default()
    }
    fn sample(&mut self, v: Progress, now: Instant) {
        if v.phase == "download" {
            match self.sample {
                Some((t, x)) if x <= v.completed => {
                    let elapsed = now.duration_since(t).as_secs_f32();
                    if elapsed >= 0.4 {
                        self.speed = (v.completed - x) as f32 / elapsed;
                        self.sample = Some((now, v.completed))
                    }
                }
                _ => {
                    self.sample = Some((now, v.completed));
                    self.speed = 0.
                }
            }
        } else {
            self.speed = 0.;
            self.sample = None
        }
        self.progress = Some(v);
    }
    fn ready(&self) -> bool {
        self.plan
            .as_ref()
            .is_some_and(|(_, p)| !p.finished && p.available_bytes >= p.required_bytes)
    }
}
fn channel_id(v: GameChannel) -> usize {
    CHANNELS.iter().position(|&x| x == v).unwrap_or_default()
}
fn operation(v: &str) -> &str {
    match v {
        "fetchChannelMetadata" => "获取渠道元数据",
        "fetchSourceManifest" => "获取源区服清单",
        "fetchTargetManifest" => "获取目标区服清单",
        "prepareFile" => "准备游戏文件",
        "downloadSdk" => "下载渠道 SDK",
        "extractSdk" => "解压渠道 SDK",
        "prepareConfig" => "准备渠道配置",
        "moveDataDirectory" => "迁移数据目录",
        "removeFile" => "移除旧文件",
        "installFile" => "安装目标文件",
        "writeConfig" => "写入游戏配置",
        "verifyInstallation" => "校验安装结果",
        _ => v,
    }
}
impl Shell {
    fn save_options(&mut self, cx: &mut Context<Self>) {
        if self.launch.saving {
            return;
        }
        self.launch.saving = true;
        let options = self.options.clone();
        let submitted = serde_json::to_value(&options).ok();
        self.request(
            "save-options",
            cx,
            move |a| async move { a.launch_game.save_options(options).await },
            move |s, result, cx| {
                s.launch.saving = false;
                if let Err(e) = result {
                    s.toast(e.to_string(), cx)
                }
                if serde_json::to_value(&s.options).ok() != submitted {
                    s.save_options(cx)
                }
            },
        );
    }
    pub(super) fn numeric_change(&mut self, id: &str, cx: &mut Context<Self>) {
        let raw = self.value(id, cx);
        match id {
            "fps" => {
                if let Ok(v @ 30..=360) = raw.parse::<u32>() {
                    self.options.target_fps = v
                } else {
                    self.toast("帧率范围为 30–360", cx);
                    return;
                }
            }
            "fov" => {
                if let Ok(v) = raw.parse::<f32>()
                    && (10.0..=120.).contains(&v)
                {
                    self.options.target_fov = v
                } else {
                    self.toast("视场角范围为 10–120", cx);
                    return;
                }
            }
            _ => return,
        }
        self.save_options(cx)
    }
    fn choose_exe(&mut self, cx: &mut Context<Self>) {
        self.request(
            "choose-exe",
            cx,
            |a| async move { a.launch_game.pick_game_path().await },
            |s, r, cx| match r {
                Ok(Some(game)) => {
                    s.installation = Some(game);
                    s.toast("游戏路径已保存", cx)
                }
                Err(e) => {
                    s.toast(e.to_string(), cx);
                    s.open(Dialog::Path)
                }
                _ => {}
            },
        )
    }
    fn game_channel(&self) -> GameChannel {
        self.installation
            .as_ref()
            .map(|v| v.channel)
            .unwrap_or_default()
    }
    fn open_conversion(&mut self) {
        if !self.busy.contains("convert") && !self.busy.contains("launch") {
            self.launch.target = channel_id(self.game_channel());
            self.launch.conversion = Default::default();
        }
        self.open(Dialog::Convert);
    }
    pub(super) fn conversion_updates(
        &self,
        cx: &Context<Self>,
    ) -> async_channel::Sender<ConversionProgress> {
        let (tx, rx) = async_channel::unbounded::<ConversionProgress>();
        cx.spawn(async move |weak, cx| {
            while let Ok(update) = rx.recv().await {
                if weak
                    .update(cx, |s, cx| {
                        if s.launch.conversion.active.is_empty()
                            && s.busy.contains("launch")
                            && s.page == Page::Launch
                        {
                            s.open(Dialog::Convert)
                        }
                        s.launch.conversion.apply(update);
                        while let Ok(next) = rx.try_recv() {
                            s.launch.conversion.apply(next)
                        }
                        cx.notify()
                    })
                    .is_err()
                {
                    break;
                }
            }
        })
        .detach();
        tx
    }
    fn convert(&mut self, cx: &mut Context<Self>) {
        if self.launch_busy() {
            return;
        }
        let target = CHANNELS[self.launch.target];
        self.launch.conversion = Default::default();
        let tx = self.conversion_updates(cx);
        self.request(
            "convert",
            cx,
            move |a| async move {
                a.launch_game
                    .convert_channel(target, |u| {
                        let _ = tx.try_send(u);
                    })
                    .await
            },
            |s, r, cx| match r {
                Ok(res) => {
                    s.installation = Some(res.installation);
                    s.launch.conversion.outcome = "渠道转换完成".into();
                    s.toast(res.message, cx);
                    Self::after(cx, 500, |s, _| {
                        if s.dialog == Some(Dialog::Convert) && !s.launch_busy() {
                            s.close()
                        }
                    })
                }
                Err(e) => {
                    s.launch.conversion.outcome = e.to_string();
                    s.launch.conversion.error = true;
                }
            },
        )
    }
    pub(super) fn launch_busy(&self) -> bool {
        ["package", "convert", "launch"]
            .iter()
            .any(|k| self.busy.contains(k))
    }

    pub(super) fn launch_page(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.paint;
        let busy = self.launch_busy();
        let pkg = self.busy.contains("package");
        let playing = self.busy.contains("launch");
        let channel = home::channel_label(self.game_channel());
        let details = self
            .installation
            .as_ref()
            .map(|g| format!("{} (v{})", g.path, g.version.as_deref().unwrap_or("未知")))
            .unwrap_or("未检测到游戏安装路径，请点击右上角设置或下载安装".into());
        let account = self
            .active()
            .map(|a| format!("{} ({})", a.nickname, daily::region(&a.region)))
            .unwrap_or("未登录".into());
        let actions = row(8.)
            .child(
                p.button("pick-exe", "设置游戏路径")
                    .when(busy, |b| b.opacity(0.4))
                    .when(!busy, |b| b.on_click(act(cx, |s, _, cx| s.choose_exe(cx)))),
            )
            .child(
                p.base("download", false)
                    .when(pkg, |b| {
                        b.overflow_hidden().child(shimmer("package-loading"))
                    })
                    .child(glyph("download", 14.).text_color(p.fg))
                    .child(if pkg {
                        "查看下载进度"
                    } else {
                        "下载 / 预下载"
                    })
                    .when(!busy || pkg, |b| {
                        b.on_click(act(cx, |s, _, cx| s.open_package(None, cx)))
                    }),
            )
            .child(
                p.button("channel", "多区服 / 渠道转换")
                    .when(pkg, |b| b.opacity(0.4))
                    .when(!pkg, |b| b.on_click(act(cx, |s, _, _| s.open_conversion()))),
            )
            .child(
                p.base("launch", true)
                    .when(playing, |b| {
                        b.overflow_hidden().child(shimmer("launch-loading"))
                    })
                    .child(glyph("play", 14.).text_color(p.on_accent))
                    .child(if playing {
                        "启动中…"
                    } else {
                        "启动游戏"
                    })
                    .when(busy, |b| b.opacity(0.55))
                    .when(!busy, |b| b.on_click(act(cx, |s, _, cx| s.play(cx)))),
            );
        let header = p.header(
            "LaunchGame",
            "启动游戏",
            format!("当前账号：{account} · 当前渠道：{channel}"),
            actions,
        );
        let mut maintenance = row(8.);
        for k in [1, 2] {
            let active = pkg && self.launch.package.kind == k;
            let enabled = active || (!busy && self.installation.is_some());
            maintenance = maintenance.child(
                p.small(
                    ("maintenance", k),
                    if active {
                        "查看进度"
                    } else if k == 1 {
                        "更新游戏"
                    } else {
                        "预下载"
                    },
                )
                .when(!enabled, |b| b.opacity(0.4))
                .when(enabled, |b| {
                    b.on_click(act(cx, move |s, _, cx| s.open_package(Some(k), cx)))
                }),
            );
        }
        let upgrade = self
            .installation
            .as_ref()
            .map(|g| {
                format!(
                    "根据当前客户端（{channel} · v{}）检查版本更新或预下载下版本资源",
                    g.version.as_deref().unwrap_or("未知")
                )
            })
            .unwrap_or("需先检测到游戏路径或完成安装后方可使用".into());
        let resources = col(0.)
            .child(
                p.field(
                    "",
                    "当前渠道识别",
                    channel,
                    p.small("detect", "重新检测")
                        .when(!busy, |b| b.on_click(act(cx, |s, _, cx| s.detect(cx)))),
                ),
            )
            .child(
                p.field(
                    "",
                    "下载与安装游戏",
                    "选择空目录与区服渠道，下载安装完整原神客户端及语音包",
                    p.small("install", if pkg { "查看进度" } else { "下载安装" })
                        .when(!busy || pkg, |b| {
                            b.on_click(act(cx, |s, _, cx| s.open_package(Some(0), cx)))
                        }),
                ),
            )
            .child(p.field("", "更新与预下载", upgrade, maintenance));
        let mut general = col(0.);
        let mut advanced = col(0.).child(p.field(
            "",
            "注入优化",
            "需以管理员权限运行",
            self.toggle("island", self.options.is_island_enabled, cx, |s, on, cx| {
                if on {
                    s.open(Dialog::Risk)
                } else {
                    s.options.is_island_enabled = false;
                    s.save_options(cx)
                }
            }),
        ));
        if !self.launch.error.is_empty() {
            advanced = advanced.child(
                p.field(
                    "",
                    "最近一次错误信息",
                    self.launch.error.clone(),
                    p.small("clear-error", "清除")
                        .on_click(act(cx, |s, _, _| s.launch.error.clear())),
                ),
            )
        }
        macro_rules! option {
            ($group:ident,$field:ident,$title:literal,$desc:literal) => {
                $group = $group.child(p.field(
                    "",
                    $title,
                    $desc,
                    self.toggle(stringify!($field), self.options.$field, cx, |s, on, cx| {
                        s.options.$field = on;
                        s.save_options(cx)
                    }),
                ));
            };
        }
        option!(
            general,
            using_hoyolab_account,
            "使用米哈游账号免登录启动",
            "自动为当前选中账号申请一次性登录票据（login_auth_ticket）进入游戏，仅支持国服官服与国际服"
        );
        option!(
            general,
            auto_convert_channel,
            "启动时自动切换匹配区服",
            "当选中账号与当前游戏客户端区服不一致时，启动前自动执行区服/渠道转换"
        );
        option!(
            general,
            using_better_genshin_impact_automation,
            "启动游戏后自动启动 BetterGI",
            "待原神主窗口出现后，自动通过 bettergi://start 协议拉起 BetterGI"
        );
        option!(
            general,
            fullscreen,
            "全屏模式 (-screen-fullscreen)",
            "以独占/全屏方式启动游戏"
        );
        option!(
            general,
            borderless,
            "无边框窗口 (-popupwindow)",
            "配合多显示器切换更流畅"
        );
        option!(
            advanced,
            unlock_fps,
            "解锁帧率",
            "覆盖游戏内默认 60 FPS 上限（热更新生效）"
        );
        if self.options.unlock_fps {
            let val = self.options.target_fps.to_string();
            advanced = advanced.child(
                p.field(
                    "",
                    "目标帧率 (FPS)",
                    "建议设置为显示器刷新率",
                    div()
                        .w(px(98.))
                        .child(self.input("fps", "", &val, false, w, cx)),
                ),
            );
        }
        option!(
            advanced,
            is_set_field_of_view_enabled,
            "修改视场角 (FOV)",
            "自定义游戏相机视场角"
        );
        if self.options.is_set_field_of_view_enabled {
            let val = self.options.target_fov.to_string();
            advanced = advanced.child(
                p.field(
                    "",
                    "目标视场角 (FOV)",
                    "默认 45",
                    div()
                        .w(px(98.))
                        .child(self.input("fov", "", &val, false, w, cx)),
                ),
            );
        }
        option!(
            advanced,
            disable_player_perspective,
            "去除角色虚化",
            "近距离仰视角色时不虚化模型"
        );
        option!(
            advanced,
            disable_player_dive_mosaic,
            "去除潜水马赛克",
            "水下潜水时移除角色遮挡马赛克"
        );
        option!(advanced, disable_fog, "关闭迷雾渲染", "移除大世界远景迷雾");
        option!(
            advanced,
            remove_open_team_progress,
            "移除进队进度条",
            "切换队伍配置时跳过读取进度条"
        );
        option!(
            advanced,
            hide_quest_banner,
            "隐藏任务横幅",
            "隐藏屏幕上方任务追踪横幅提示"
        );
        option!(
            advanced,
            disable_event_camera_move,
            "禁用事件镜头移动",
            "触发机关或事件时禁止强制拉扯镜头"
        );
        option!(
            advanced,
            disable_show_damage_text,
            "隐藏伤害数字",
            "隐藏战斗时的伤害飘字"
        );
        option!(
            advanced,
            hide_player_info,
            "隐藏玩家信息",
            "隐藏右下角 UID 等玩家信息（适合截图录屏）"
        );
        option!(
            advanced,
            redirect_combine_entry,
            "重定向合成台入口",
            "直接从快捷入口打开合成台"
        );
        option!(
            advanced,
            redirect_catherine,
            "重定向凯瑟琳",
            "快捷打开冒险家协会交互"
        );
        option!(
            advanced,
            display_paimon,
            "展示派蒙",
            "在大世界中持续显示派蒙"
        );
        option!(
            advanced,
            using_touch_screen,
            "使用触屏模式",
            "强制启用触屏操作界面"
        );
        option!(
            advanced,
            gamepad_hot_switch_enabled,
            "手柄热切换",
            "无需进入设置即可在键鼠与手柄间热切换"
        );
        let warning = if !self.launch.error.is_empty() {
            format!("运行异常：{}", self.launch.error)
        } else if !self.launch.status.is_empty() {
            self.launch.status.clone()
        } else {
            "危险功能可能导致封号请谨慎使用".into()
        };
        col(14.)
            .child(header)
            .child(self.expander(
                Section {
                    id: "resources",
                    icon: "package",
                    title: "游戏资源与安装信息",
                    expanded: true,
                },
                details,
                resources,
                w,
                cx,
            ))
            .child(self.expander(
                Section {
                    id: "advanced",
                    icon: "sliders",
                    title: "启动参数与高级选项",
                    expanded: true,
                },
                "无边框窗口、全屏与帧率配置",
                general,
                w,
                cx,
            ))
            .child(
                self.expander(
                    Section {
                        id: "optimization",
                        icon: "sparkles",
                        title: "注入优化",
                        expanded: true,
                    },
                    warning,
                    advanced,
                    w,
                    cx,
                )
                .border_color(p.danger.opacity(0.4)),
            )
    }
    pub(super) fn launch_dialog(
        &mut self,
        d: Dialog,
        w: &mut Window,
        cx: &mut Context<Self>,
    ) -> Div {
        let p = self.paint;
        const RISK: &str = "注入优化会向游戏进程注入第三方动态链接库（UnlockerIsland DLL）并修改运行时内存行为，可能违反游戏服务条款并导致账号封禁。\n是否确认了解上述封禁风险并继续？";
        const DISCLAIMER: &str = "启用本功能即表示您完全理解并自愿承担因使用注入优化而产生的一切后果（包括但不限于账号封禁、数据异常或游戏崩溃）。\n本项目及开发者不对任何因使用该功能造成的损失承担任何责任。";
        match d {
            Dialog::Path => {
                let initial = self
                    .installation
                    .as_ref()
                    .map(|g| g.path.clone())
                    .unwrap_or_default();
                let input = self.input(
                    "manual-exe",
                    "请选择 YuanShen.exe 或 GenshinImpact.exe",
                    &initial,
                    false,
                    w,
                    cx,
                );
                let buttons =
                    row(8.)
                        .child(self.cancel(cx))
                        .child(p.primary("save-path", "保存").on_click(act(cx, |s, _, cx| {
                            let path = s.value("manual-exe", cx);
                            s.job(
                                "set-path",
                                cx,
                                move |a| async move { a.launch_game.set_game_path(path).await },
                                |s, inst, cx| {
                                    s.installation = Some(inst);
                                    s.close();
                                    s.toast("游戏路径已保存", cx)
                                },
                            )
                        })));
                self.modal("设置游戏可执行文件路径", 580., input, buttons, cx)
            }
            Dialog::Risk => self.confirm(
                "风险警告（1/2）",
                RISK,
                "我已知晓风险，继续",
                cx,
                |s, _| s.open(Dialog::Disclaimer),
            ),
            Dialog::Disclaimer => self.confirm(
                "免责声明（2/2）",
                DISCLAIMER,
                "同意免责声明并启用",
                cx,
                |s, cx| {
                    s.options.is_island_enabled = true;
                    s.save_options(cx)
                },
            ),
            Dialog::Package => self.package_view(w, cx),
            _ => self.conversion_view(cx),
        }
    }
    fn conversion_view(&self, cx: &Context<Self>) -> Div {
        let p = self.paint;
        let active = self.busy.contains("convert") || self.busy.contains("launch");
        let model = &self.launch.conversion;
        let mut body=col(12.).child(p.note("支持在国服官服 (Official)、国服 B 服 (Bilibili) 与国际服 (Global) 之间切换配置与差异资源。"));
        if !active && model.phases.is_empty() {
            body = body.child(self.select(
                "convert-channel",
                &CHANNEL_NAMES,
                self.launch.target,
                cx,
                |s, i, _, _| s.launch.target = i,
            ))
        } else {
            let status = if model.error {
                format!(
                    "{} · 转换未完成，已执行的安装操作可能已回滚。",
                    model.outcome
                )
            } else if active {
                "正在转换游戏渠道…".into()
            } else {
                model.outcome.clone()
            };
            body = body.child(
                p.inset()
                    .child(text(status, 13.).text_color(if model.error {
                        p.danger
                    } else {
                        p.accent_text
                    })),
            )
        }
        for (phase, label) in PHASES {
            let Some(group) = model.phases.get(phase) else {
                continue;
            };
            let (done, total) = group.counts();
            let mut panel = p.inset().child(
                row(8.)
                    .child(strong(label, 14.))
                    .when(active && phase == model.active, |r| {
                        r.child(p.badge("当前阶段", p.accent_text))
                    })
                    .child(space())
                    .child(div().w(px(180.)).child(p.bar(
                        format!("phase-{phase}"),
                        done as f32 / total.max(1) as f32,
                        if total == done { p.ok } else { p.accent },
                    )))
                    .child(p.note(format!("{done} / {total}"))),
            );
            for item in group
                .items
                .iter()
                .filter(|v| !matches!(v.status, ItemStatus::Completed))
            {
                let state = match item.status {
                    ItemStatus::Running => "进行中",
                    ItemStatus::Pending => "等待中",
                    ItemStatus::Waiting => "等待网络",
                    ItemStatus::Completed => "已完成",
                };
                let mut entry = row(8.)
                    .relative()
                    .w_full()
                    .min_h(px(32.))
                    .flex_none()
                    .px(px(8.))
                    .py(px(5.))
                    .rounded(px(6.))
                    .overflow_hidden()
                    .bg(p.inset)
                    .child(p.note(operation(item.operation)))
                    .child(
                        p.hint(item.path.clone().unwrap_or_default())
                            .truncate()
                            .flex_1(),
                    );
                if let Some(q) = item.progress.filter(|q| q.total > 0) {
                    let detail = if q.unit == "bytes" {
                        format!("{} / {}", size_string(q.completed), size_string(q.total))
                    } else {
                        format!("{} / {}", q.completed, q.total)
                    };
                    entry = entry.child(p.hint(detail));
                } else if matches!(item.status, ItemStatus::Running) {
                    entry = entry.child(p.hint("处理中…"));
                }
                entry = entry.child(p.badge(state, p.accent_text));
                // A phase owns the only progress bar. Keep the item's animation
                // keyed by its identity so incremental updates don't restart it.
                if active && !model.error {
                    entry = entry.child(shimmer(format!("convert-row-{phase}-{}", item.id)));
                }
                panel = panel.child(entry);
            }
            body = body.child(panel)
        }
        self.modal(
            "多区服 / 渠道转换",
            760.,
            body,
            row(8.)
                .child(
                    p.button("hide-convert", if active { "关闭" } else { "取消" })
                        .on_click(act(cx, |s, _, _| s.close())),
                )
                .child(
                    p.primary(
                        "change-channel",
                        if active {
                            "转换中…"
                        } else {
                            "开始转换"
                        },
                    )
                    .when(active, |b| b.opacity(0.4))
                    .when(!active, |b| b.on_click(act(cx, |s, _, cx| s.convert(cx)))),
                ),
            cx,
        )
    }
    fn open_package(&mut self, kind: Option<usize>, cx: &mut Context<Self>) {
        let installed = self.installation.is_some();
        if self.launch.package.stage != Stage::Running {
            let pkg = &mut self.launch.package;
            pkg.reset();
            pkg.kind = kind.unwrap_or(if installed { 1 } else { 0 });
            if pkg.kind != 0 && installed {
                self.package_job(false, cx)
            }
        }
        self.open(Dialog::Package)
    }
    fn package_request(&self, cx: &App) -> AppResult<Request> {
        let pkg = &self.launch.package;
        let (directory, channel) = if pkg.kind == 0 {
            let path = self.value("install-dir", cx);
            if path.trim().is_empty() {
                return Err(AppError::invalid_argument("请先选择空目录作为游戏安装目录"));
            }
            (std::path::PathBuf::from(path.trim()), CHANNELS[pkg.channel])
        } else {
            let game = self
                .installation
                .as_ref()
                .ok_or_else(|| AppError::not_found("未检测到已安装的游戏路径，请先设置游戏路径"))?;
            let dir = std::path::Path::new(&game.path)
                .parent()
                .ok_or_else(|| AppError::invalid_argument("游戏路径无效"))?;
            (dir.to_owned(), game.channel)
        };
        let languages = LANGS
            .iter()
            .enumerate()
            .filter(|(i, _)| pkg.languages[*i])
            .map(|(_, l)| l.0.to_owned())
            .collect();
        Ok(Request {
            directory,
            channel,
            kind: KINDS[pkg.kind],
            languages,
        })
    }
    fn package_job(&mut self, run: bool, cx: &mut Context<Self>) {
        if self.launch_busy() || self.busy.contains("planning") {
            return;
        }
        let request = match self.package_request(cx) {
            Ok(r) => r,
            Err(e) => {
                self.launch.package.error = e.to_string();
                return;
            }
        };
        let pkg = &mut self.launch.package;
        pkg.error.clear();
        if run {
            if !pkg.ready() || !pkg.plan.as_ref().is_some_and(|(v, _)| v == &request) {
                pkg.invalidate();
                pkg.error = "配置已变化，请重新检查下载信息".into();
                return;
            }
            pkg.stage = Stage::Running;
            pkg.cancel = false;
            pkg.progress = None;
            pkg.speed = 0.;
            pkg.sample = None;
            pkg.directory = request.directory.display().to_string();
        } else {
            pkg.invalidate()
        }
        let (tx, rx) = async_channel::bounded::<Progress>(1);
        let discard = rx.clone();
        cx.spawn(async move |weak, cx| {
            while let Ok(v) = rx.recv().await {
                if weak
                    .update(cx, |s, cx| {
                        if s.launch.package.stage == Stage::Running {
                            s.launch.package.sample(v, Instant::now());
                            cx.notify()
                        }
                    })
                    .is_err()
                {
                    break;
                }
                cx.background_executor()
                    .timer(Duration::from_millis(66))
                    .await;
            }
        })
        .detach();
        let submitted = request.clone();
        self.request(
            if run { "package" } else { "planning" },
            cx,
            move |a| async move {
                a.launch_game
                    .package(request, run, move |v| {
                        if let Err(async_channel::TrySendError::Full(v)) = tx.try_send(v) {
                            let _ = discard.try_recv();
                            let _ = tx.try_send(v);
                        }
                    })
                    .await
            },
            move |s, result, cx| {
                if !run && s.package_request(cx).ok().as_ref() != Some(&submitted) {
                    return;
                }
                let pkg = &mut s.launch.package;
                match result {
                    Ok(plan) if !run => pkg.plan = Some((submitted, plan)),
                    Ok(plan) if plan.finished => {
                        pkg.stage = Stage::Finished;
                        pkg.plan = Some((submitted, plan));
                        s.toast("任务已完成", cx);
                        s.detect(cx);
                    }
                    other => {
                        pkg.error = other
                            .err()
                            .map(|e| e.to_string())
                            .unwrap_or_else(|| "任务未完成，请重试".to_string());
                        if run {
                            pkg.stage = if pkg.cancel {
                                Stage::Cancelled
                            } else {
                                Stage::Failed
                            }
                        }
                    }
                }
            },
        )
    }
    fn package_view(&mut self, w: &mut Window, cx: &mut Context<Self>) -> Div {
        let p = self.paint;
        if self.launch.package.stage != Stage::Setup {
            return self.package_progress(cx);
        }
        let k = self.launch.package.kind;
        let mut body = col(12.)
            .child(p.segments(
                "package-kind",
                &["下载安装", "更新游戏", "预下载"],
                k,
                cx,
                |s, i, cx| {
                    if s.launch.package.kind != i {
                        s.launch.package.kind = i;
                        s.launch.package.reset();
                        if s.package_request(cx).is_ok() {
                            s.package_job(false, cx)
                        }
                    }
                },
            ))
            .child(p.note(
                [
                    "选择空目录、区服渠道及所需语音包，从官方分发源完整下载并安装原神客户端。",
                    "根据当前客户端路径与渠道检查可用版本更新，下载差异资源包并完成升级。",
                    "提前下载下一版本游戏资源包到当前游戏目录，版本更新当天可更快完成安装。",
                ][k],
            ));
        if k == 0 {
            let input = self.input(
                "install-dir",
                "例如 D:\\Games\\Genshin Impact",
                "",
                false,
                w,
                cx,
            );
            body = body
                .child(
                    col(5.)
                        .child(strong("安装目录（需为空目录）", 13.))
                        .child(
                            row(8.).child(div().flex_1().child(input)).child(
                                p.base("pick-install", false)
                                    .child(glyph("folder", 15.))
                                    .child("选择目录")
                                    .on_click(act(cx, |s, w, cx| {
                                        if let Some(dir) = rfd::FileDialog::new().pick_folder()
                                            && let Some(field) = s.inputs.get("install-dir")
                                        {
                                            field.update(cx, |field, cx| {
                                                field.set_value(dir.display().to_string(), w, cx)
                                            });
                                            s.launch.package.invalidate();
                                        }
                                    })),
                            ),
                        )
                        .child(p.hint(
                            "请选择空目录，游戏可执行文件及数据目录将直接安装到所选目录内。",
                        )),
                )
                .child(col(5.).child(strong("区服渠道", 13.)).child(self.select(
                    "install-channel",
                    &CHANNEL_NAMES,
                    self.launch.package.channel,
                    cx,
                    |s, i, _, _| {
                        s.launch.package.channel = i;
                        s.launch.package.invalidate()
                    },
                )));
        } else if let Some(game) = self.installation.as_ref() {
            let path = std::path::Path::new(&game.path)
                .parent()
                .unwrap_or_else(|| std::path::Path::new(""));
            body = body.child(
                p.inset()
                    .child(
                        row(10.)
                            .child(p.hint("游戏目录"))
                            .child(p.note(path.display().to_string()).truncate()),
                    )
                    .child(
                        row(10.)
                            .child(p.hint("当前渠道"))
                            .child(p.note(home::channel_label(game.channel))),
                    ),
            );
        } else {
            body=body.child(p.note("未检测到已安装的游戏路径，请先设置游戏路径，或切换到「下载安装」选择空目录安装。").text_color(p.warn))
        }
        let pkg = &self.launch.package;
        let mut languages = row(8.);
        for (i, (_, label)) in LANGS.into_iter().enumerate() {
            languages = languages.child(p.chip(("voice", i), label, pkg.languages[i]).on_click(
                act(cx, move |s, _, cx| {
                    if !s.launch.package.toggle(i) {
                        s.toast("至少需要保留一种语音包", cx)
                    }
                }),
            ))
        }
        body = body.child(
            col(8.)
                .child(strong("语音包选择（可多选，至少一项）", 13.))
                .child(languages),
        );
        let checking = self.busy.contains("planning");
        if checking {
            body = body.child(
                row(8.)
                    .relative()
                    .child(shimmer("plan-loading"))
                    .child(p.note("正在向服务器获取资源清单与磁盘空间信息…")),
            )
        } else if !pkg.error.is_empty() {
            body = body.child(p.note(pkg.error.clone()).text_color(p.danger))
        }
        if let Some((_, plan)) = &pkg.plan {
            let mut grid = row(8.);
            for (t, v) in [
                ("目标版本", plan.version.clone()),
                ("下载大小", size_string(plan.download_bytes)),
                ("安装大小", size_string(plan.install_bytes)),
                ("所需空间", size_string(plan.required_bytes)),
                ("可用空间", size_string(plan.available_bytes)),
            ] {
                grid = grid.child(p.inset().flex_1().child(p.hint(t)).child(strong(v, 13.)))
            }
            body = body.child(grid);
            if plan.finished {
                body = body.child(
                    p.note(if k == 2 {
                        "当前预下载资源已就绪，无需重复下载。"
                    } else {
                        "当前目录已是目标版本，无需重复下载安装。"
                    })
                    .text_color(p.ok),
                )
            } else if !pkg.ready() {
                body = body.child(
                    p.note(format!(
                        "磁盘可用空间不足，至少需要 {}，当前可用 {}",
                        size_string(plan.required_bytes),
                        size_string(plan.available_bytes)
                    ))
                    .text_color(p.danger),
                )
            }
        }
        let mut buttons = row(8.).child(self.cancel(cx)).child(
            p.base("plan", pkg.plan.is_none())
                .child(if checking {
                    "检查中…"
                } else if pkg.plan.is_some() {
                    "重新检查"
                } else if pkg.error.is_empty() {
                    "检查下载信息"
                } else {
                    "重试检查"
                })
                .when(checking, |b| b.opacity(0.4))
                .when(!checking, |b| {
                    b.on_click(act(cx, |s, _, cx| s.package_job(false, cx)))
                }),
        );
        if pkg.plan.is_some() {
            buttons = buttons.child(
                p.primary(
                    "package-run",
                    ["开始下载并安装", "开始更新", "开始预下载"][k],
                )
                .when(!pkg.ready(), |b| b.opacity(0.4))
                .when(pkg.ready(), |b| {
                    b.on_click(act(cx, |s, _, cx| s.package_job(true, cx)))
                }),
            );
        }
        self.modal(pkg.title(), 760., body, buttons, cx)
    }
    fn package_progress(&self, cx: &Context<Self>) -> Div {
        let p = self.paint;
        let pkg = &self.launch.package;
        let mut summary = row(8.).child(p.badge(pkg.title(), p.accent_text));
        if let Some((req, plan)) = &pkg.plan {
            summary = summary
                .child(p.badge(format!("v{}", plan.version), p.sub))
                .child(p.note(home::channel_label(req.channel)))
                .child(p.hint(format!(
                        "语音：{}",
                        LANGS
                            .iter()
                            .enumerate()
                            .filter(|(i, _)| pkg.languages[*i])
                            .map(|(_, (_, v))| *v)
                            .collect::<Vec<_>>()
                            .join("、")
                    )))
        }
        let mut steps = row(8.);
        let titles = [
            "获取资源清单",
            "下载资源包",
            if pkg.kind == 2 {
                "整理预下载文件"
            } else {
                "解压与安装"
            },
            "收尾校验",
        ];
        let idx = pkg.step();
        for (i, title) in titles.iter().enumerate() {
            let done = i < idx || pkg.stage == Stage::Finished;
            let color = if done {
                p.ok
            } else if i == idx {
                p.accent_text
            } else {
                p.muted
            };
            steps = steps.child(
                row(6.)
                    .flex_1()
                    .child(p.badge(
                        if done {
                            "✓".into()
                        } else {
                            (i + 1).to_string()
                        },
                        color,
                    ))
                    .child(text(*title, 12.).text_color(color)),
            );
        }
        let mut footer = row(8.);
        let (status, color) = match pkg.stage {
            Stage::Running => {
                footer = footer
                    .child(
                        p.button("hide-task", "后台隐藏")
                            .on_click(act(cx, |s, _, _| s.close())),
                    )
                    .child(
                        p.button(
                            "cancel-task",
                            if pkg.cancel {
                                "正在取消…"
                            } else {
                                "取消任务"
                            },
                        )
                        .text_color(p.danger)
                        .on_click(act(cx, |s, _, _| {
                            s.launch.package.cancel = true;
                            s.api.launch_game.cancel_package();
                        })),
                    );
                (
                    if pkg.cancel {
                        "正在请求取消任务，请稍候…".into()
                    } else {
                        format!("{}进行中…", titles[idx])
                    },
                    p.accent_text,
                )
            }
            Stage::Finished => {
                footer = footer.child(
                    p.primary("finished", "完成")
                        .on_click(act(cx, |s, _, _| s.close())),
                );
                (format!("{}已完成", pkg.title()), p.ok)
            }
            _ => {
                footer = footer
                    .child(
                        p.button("config", "返回配置")
                            .on_click(act(cx, |s, _, _| s.launch.package.reset())),
                    )
                    .child(
                        p.button("dismiss-task", "关闭")
                            .on_click(act(cx, |s, _, _| s.close())),
                    )
                    .child(
                        p.primary("retry", "重试")
                            .on_click(act(cx, |s, _, cx| s.package_job(true, cx))),
                    );
                if pkg.stage == Stage::Cancelled {
                    (
                        "任务已取消，可点击「重试」继续执行或返回调整配置。".into(),
                        p.warn,
                    )
                } else {
                    (pkg.error.clone(), p.danger)
                }
            }
        };
        let mut progress = p.inset();
        if let Some(v) = &pkg.progress {
            let format = |n: u64| {
                if v.phase == "download" {
                    size_string(n)
                } else {
                    n.to_string()
                }
            };
            let ratio = (v.completed as f32 / v.total.max(1) as f32).min(1.);
            progress = progress.child(
                row(12.)
                    .child(strong(titles[idx], 14.))
                    .child(space())
                    .when(v.total > 0, |r| {
                        r.child(p.note(format!("{} / {}", format(v.completed), format(v.total))))
                            .child(strong(format!("{:.0}%", ratio * 100.), 14.))
                    }),
            );
            if v.total > 0 {
                progress = progress.child(p.bar("package-bar", ratio, color))
            } else if pkg.stage == Stage::Running {
                progress = progress.child(sweep(p, ("package-wait", pkg.step())))
            }
            progress = progress.child(
                row(12.)
                    .child(p.hint(v.file.clone()).truncate().flex_1())
                    .when(pkg.speed > 0. && pkg.stage == Stage::Running, |r| {
                        r.child(p.note(format!("{}/s", size_string(pkg.speed as u64))))
                    }),
            )
        } else if pkg.stage == Stage::Running {
            progress = progress.child(sweep(p, ("package-wait", pkg.step())))
        }
        self.modal(
            pkg.title(),
            760.,
            col(16.)
                .child(summary)
                .child(p.note(pkg.directory.clone()).truncate())
                .child(steps)
                .child(text(status, 14.).text_color(color))
                .child(progress),
            footer,
            cx,
        )
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    #[::core::prelude::v1::test]
    fn language_selection_preserves_one_language_and_order() {
        let mut data = Package::default();
        assert!(!data.toggle(0));
        assert!(data.toggle(3));
        assert!(data.toggle(1));
        assert!(data.toggle(0));
        let chosen = LANGS
            .iter()
            .zip(data.languages)
            .filter_map(|((code, _), ok)| ok.then_some(*code))
            .collect::<Vec<_>>();
        assert_eq!(chosen, ["en-us", "ko-kr"]);
    }
    #[::core::prelude::v1::test]
    fn conversion_merges_items_by_id_and_uses_status_when_no_counts() {
        let mut conversion = Conversion::default();
        let entry = |id: &str, status| ConversionItem {
            id: id.into(),
            operation: "prepareFile",
            path: None,
            status,
            progress: None,
        };
        let update = |items| ConversionProgress {
            phase: "metadata",
            completed: 0,
            total: 0,
            items,
        };
        conversion.apply(update(vec![
            entry("a", ItemStatus::Pending),
            entry("b", ItemStatus::Running),
        ]));
        conversion.apply(update(vec![entry("a", ItemStatus::Completed)]));
        assert_eq!(conversion.phases["metadata"].counts(), (1, 2));
        conversion.apply(ConversionProgress {
            phase: "metadata",
            completed: 5,
            total: 10,
            items: vec![],
        });
        assert_eq!(conversion.phases["metadata"].counts(), (5, 10));
    }
    #[::core::prelude::v1::test]
    fn progress_speed_resets_on_new_phase() {
        let mut data = Package::default();
        let t = Instant::now();
        let update = |phase, completed| Progress {
            phase,
            completed,
            total: 2048,
            file: String::new(),
        };
        data.sample(update("download", 0), t);
        data.sample(update("download", 1024), t + Duration::from_millis(500));
        assert_eq!(data.speed, 2048.);
        data.sample(update("install", 0), t + Duration::from_secs(1));
        assert_eq!(data.speed, 0.);
        assert_eq!(data.step(), 2);
    }
    #[::core::prelude::v1::test]
    fn package_requires_space_and_an_unfinished_plan() {
        let mut p = Package::default();
        assert!(!p.ready());
        p.plan = Some((
            Request {
                kind: Kind::Install,
                channel: GameChannel::Official,
                directory: Default::default(),
                languages: vec!["zh-cn".into()],
            },
            Plan {
                version: "1".into(),
                download_bytes: 10,
                install_bytes: 20,
                required_bytes: 30,
                available_bytes: 29,
                finished: false,
            },
        ));
        assert!(!p.ready());
        p.plan.as_mut().unwrap().1.available_bytes = 30;
        assert!(p.ready());
        p.plan.as_mut().unwrap().1.finished = true;
        assert!(!p.ready());
    }
}

#[cfg(feature = "visual-tests")]
impl Launch {
    pub(super) fn preview_package(&mut self) {
        self.package.stage = Stage::Running;
        self.package.directory = r"D:\Games\Genshin Impact".into();
        self.package.progress = Some(Progress {
            phase: "download",
            completed: 40 * 1024 * 1024,
            total: 100 * 1024 * 1024,
            file: "sample.bin".into(),
        });
        self.package.speed = 9600000.;
    }
    pub(super) fn preview_conversion(&mut self) {
        self.package = Default::default();
        self.conversion.apply(ConversionProgress {
            phase: "metadata",
            completed: 3,
            total: 3,
            items: vec![],
        });
        self.conversion.apply(ConversionProgress {
            phase: "resources",
            completed: 5,
            total: 12,
            items: vec![
                ConversionItem {
                    id: "sample".into(),
                    operation: "prepareFile",
                    path: Some("sample.bin".into()),
                    status: ItemStatus::Running,
                    progress: Some(
                        crate::backend::features::launch_game::conversion_progress::ItemProgress {
                            completed: 4194304,
                            total: 8388608,
                            unit: "bytes",
                        },
                    ),
                },
                ConversionItem {
                    id: "audio".into(),
                    operation: "prepareFile",
                    path: Some("audio.bin".into()),
                    status: ItemStatus::Running,
                    progress: None,
                },
                ConversionItem {
                    id: "assets".into(),
                    operation: "prepareFile",
                    path: Some("assets.bin".into()),
                    status: ItemStatus::Waiting,
                    progress: None,
                },
            ],
        });
        self.conversion.outcome = "正在准备差异资源".into();
    }
}
