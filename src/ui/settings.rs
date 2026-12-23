use super::*;
use gpui_component::Disableable;

const REGIONS: [&str; 6] = [
    "cn_gf01", "cn_qd01", "os_asia", "os_usa", "os_euro", "os_cht",
];
const LOCATIONS: [NotificationPosition; 5] = [
    NotificationPosition::Smart,
    NotificationPosition::TopRight,
    NotificationPosition::TopLeft,
    NotificationPosition::BottomRight,
    NotificationPosition::BottomLeft,
];

impl Shell {
    pub(super) fn apply_material(&self, w: &Window) {
        use WindowBackgroundAppearance::*;
        w.set_background_appearance(match self.prefs.material {
            1 => MicaBackdrop,
            2 => MicaAltBackdrop,
            _ => Blurred,
        });
    }
    pub(super) fn settings_page(&self, w: &Window, cx: &Context<Self>) -> Div {
        let p = self.paint;
        let general = p
            .panel()
            .child(p.field(
                "refresh",
                "自动检查应用更新",
                format!("当前版本：{}", env!("CARGO_PKG_VERSION")),
                self.toggle("auto-update", self.prefs.update, cx, |s, on, _| {
                    s.prefs.update = on;
                    s.save()
                }),
            ))
            .child(p.field(
                "shield",
                "启动时提升权限",
                "启动应用时自动请求管理员权限（UAC），下次启动生效",
                self.toggle(
                    "elevate",
                    self.config.elevate_on_startup,
                    cx,
                    |s, on, cx| {
                        s.config.elevate_on_startup = on;
                        s.save_config(cx);
                        s.toast(
                            if on {
                                "已开启启动时提升权限，下次启动生效"
                            } else {
                                "已关闭启动时提升权限"
                            },
                            cx,
                        )
                    },
                ),
            ))
            .child(p.field(
                "palette",
                "界面主题 (Appearance)",
                "切换暗色模式或亮色模式，实时生效",
                self.select(
                    "appearance",
                    &["暗色主题 (Dark)", "亮色主题 (Light)"],
                    p.light as usize,
                    cx,
                    |s, i, w, cx| {
                        if s.paint.light != (i == 1) {
                            s.theme(w, cx)
                        }
                    },
                ),
            ))
            .child(p.field(
                "layers",
                "窗口背景材质",
                "控制 Mica / Acrylic / Liquid Glass 视觉材质",
                self.select(
                    "material",
                    &["Acrylic", "Mica", "MicaAlt", "LiquidGlass"],
                    self.prefs.material,
                    cx,
                    |s, i, w, _| {
                        s.prefs.material = i;
                        s.apply_material(w);
                        s.save()
                    },
                ),
            ))
            .child(p.field(
                "play",
                "暂停动态背景",
                "仅显示静态壁纸，停止视频解码并释放相关内存",
                self.toggle(
                    "pause-background",
                    self.prefs.pause_video,
                    cx,
                    |s, paused, cx| s.set_video_paused(paused, cx),
                ),
            ))
            .child(
                p.field(
                    "bell",
                    "通知弹窗位置",
                    "智能模式会在主页停靠左上角、其他页面停靠右下角，自动避让操作按钮",
                    self.select(
                        "notice-place",
                        &[
                            "智能（自动避让按钮）",
                            "右上角",
                            "左上角",
                            "右下角",
                            "左下角",
                        ],
                        LOCATIONS
                            .iter()
                            .position(|v| *v == self.config.notification_position)
                            .unwrap_or(0),
                        cx,
                        |s, i, _, cx| {
                            s.config.notification_position = LOCATIONS[i];
                            s.save_config(cx);
                            s.toast("通知位置已更新", cx)
                        },
                    ),
                ),
            )
            .child(
                p.field(
                    "globe",
                    "游戏公告区服",
                    "切换主页游戏公告拉取的区服来源",
                    self.select(
                        "region",
                        &[
                            "天空岛 (国服官服)",
                            "世界树 (国服 B服)",
                            "Asia (亚服)",
                            "America (美服)",
                            "Europe (欧服)",
                            "TW/HK/MO (港澳台)",
                        ],
                        REGIONS
                            .iter()
                            .position(|v| *v == self.config.game.announcement_region)
                            .unwrap_or(0),
                        cx,
                        |s, i, _, cx| {
                            s.config.game.announcement_region = REGIONS[i].to_string();
                            s.save_config(cx);
                            s.news(cx)
                        },
                    ),
                ),
            )
            .child(
                p.field(
                    "folder",
                    "数据目录与静态资源缓存",
                    format!(
                        "当前占用：{} · 包含动态背景视频",
                        size_string(self.cache_bytes)
                    ),
                    p.small(
                        "clear-cache",
                        if self.busy.contains("clear") {
                            "清理中…"
                        } else {
                            "清理缓存"
                        },
                    )
                    .on_click(act(cx, |s, _, _| s.open(Dialog::ClearCache))),
                ),
            );
        let mut cards = col(0.);
        for (pos, i) in self.prefs.order.iter().copied().chain([5]).enumerate() {
            let mut controls = row(8.);
            if i == 5 {
                controls = controls.child(p.badge("固定右下角", p.accent_text))
            } else {
                controls = controls.child(
                    p.small(("move-card", i), "")
                        .child(glyph("arrow-up", 14.).text_color(p.sub))
                        .when(pos == 0, |b| b.opacity(0.35))
                        .when(pos > 0, |b| {
                            b.on_click(act(cx, move |s, _, _| {
                                s.prefs.order.swap(pos, pos - 1);
                                s.save()
                            }))
                        }),
                )
            }
            controls = controls.child(
                self.toggle(
                    ("visible", i),
                    i == 5 || self.prefs.show[i],
                    cx,
                    move |s, on, _| {
                        if i < 5 {
                            s.prefs.show[i] = on;
                            s.save()
                        }
                    },
                )
                .disabled(i == 5),
            );
            cards = cards.child(p.field(
                "",
                CARDS[i],
                if i == 5 {
                    "固定右下角 · 强制开启".into()
                } else {
                    format!("右侧排序位置 #{}", pos + 1)
                },
                controls,
            ))
        }
        let network = col(0.)
            .child(p.field(
                "",
                "UIGF 导出规范版本",
                "控制祈愿记录导入导出格式",
                self.select(
                    "uigf",
                    &["UIGF v4.0", "UIGF v3.0"],
                    self.prefs.uigf,
                    cx,
                    |s, i, _, _| {
                        s.prefs.uigf = i;
                        s.save()
                    },
                ),
            ))
            .child(p.field(
                "",
                "网络域名模式 (ServerDomainService)",
                "切换官方直连或镜像加速节点",
                self.select(
                    "domain",
                    &["默认直连", "镜像节点 A", "自定义反代"],
                    self.prefs.domain,
                    cx,
                    |s, i, _, cx| {
                        s.prefs.domain = i;
                        s.save();
                        s.toast("网络模式偏好已保存", cx)
                    },
                ),
            ));
        col(14.)
            .child(p.header(
                "",
                "设置",
                "应用更新、外观材质、数据缓存、首页卡片与网络模式配置",
                div(),
            ))
            .child(general)
            .child(self.expander(
                Section {
                    id: "cards",
                    icon: "home",
                    title: "首页卡片显隐与排序",
                    expanded: false,
                },
                "勾选要在主页右侧展示的功能卡片并调整显示顺序（启动游戏固定在右下角且强制开启）",
                cards,
                w,
                cx,
            ))
            .child(self.expander(
                Section {
                    id: "network",
                    icon: "network",
                    title: "祈愿 UIGF 与网络模式",
                    expanded: false,
                },
                "配置 UIGF 规范版本与服务器域名模式",
                network,
                w,
                cx,
            ))
    }
    pub(super) fn feedback_page(&self, w: &Window, cx: &Context<Self>) -> Div {
        let p = self.paint;
        static LOOPBACK: std::sync::LazyLock<bool> =
            std::sync::LazyLock::new(|| std::net::TcpListener::bind("127.0.0.1:0").is_ok());
        let local = *LOOPBACK;
        let mut cards = vec![
            (
                "应用版本".to_string(),
                format!("Snap Hutao {}", env!("CARGO_PKG_VERSION")),
                "当前版本",
                p.ok,
            ),
            (
                "界面运行时".to_string(),
                "GPUI 0.3 · Direct3D 11".to_owned(),
                "原生",
                p.ok,
            ),
            (
                "本地回环 (Loopback)".to_string(),
                if local {
                    "本地回环监听可用"
                } else {
                    "无法创建本地监听"
                }
                .to_string(),
                if local { "已启用" } else { "异常" },
                if local { p.ok } else { p.warn },
            ),
            (
                "系统代理状态".to_string(),
                if self.config.network.proxy.is_some() {
                    "使用应用代理"
                } else {
                    "使用系统网络设置"
                }
                .to_string(),
                "配置",
                p.accent_text,
            ),
        ];
        for (index, (name, host)) in [
            ("Snap Hutao API 服务", "api.snapgenshin.com"),
            ("米哈游官方服务", "api-takumi.mihoyo.com"),
        ]
        .into_iter()
        .enumerate()
        {
            let status = self.feedback.get(index);
            let value = status
                .and_then(|v| v.latency_ms)
                .map(|ms| format!("{host} · {ms}ms"))
                .unwrap_or(host.into());
            let (badge, color) = match status {
                Some(v) if v.online => ("在线", p.ok),
                Some(_) => ("未连接", p.warn),
                None if self.offline => ("未检测", p.muted),
                None => ("检测中", p.muted),
            };
            cards.push((name.into(), value, badge, color));
        }
        let info = cards
            .iter()
            .map(|(name, value, _, _)| format!("{name}：{value}"))
            .collect::<Vec<_>>()
            .join("\n");
        let action = p
            .base("copy", true)
            .child(glyph(if self.copied { "check" } else { "copy" }, 14.).text_color(p.on_accent))
            .child(if self.copied {
                "已复制诊断信息"
            } else {
                "复制诊断信息"
            })
            .on_click(act(cx, move |s, _, cx| {
                cx.write_to_clipboard(ClipboardItem::new_string(info.clone()));
                s.copied = true;
                s.toast("诊断信息已复制到剪贴板", cx);
                Self::after(cx, 2000, |s, _| s.copied = false);
            }));
        let mut grid = col(10.);
        for (i, items) in cards.chunks(3).enumerate() {
            let mut line = row(10.).items_stretch();
            for (j, (name, value, badge, color)) in items.iter().enumerate() {
                line = line.child(
                    self.stagger(i * 3 + j, w).flex_1().child(
                        p.card()
                            .h_full()
                            .child(
                                row(6.)
                                    .px(px(12.))
                                    .pt(px(9.))
                                    .child(p.note(name.clone()))
                                    .child(space())
                                    .child(p.badge(*badge, *color)),
                            )
                            .child(strong(value.clone(), 15.)),
                    ),
                );
            }
            grid = grid.child(line)
        }
        let links = p
            .panel()
            .child(p.field(
                "book-open",
                "官方文档与功能指引",
                "查看各模块使用说明与常见问题排查指南",
                p.small("docs", "打开文档").on_click(act(cx, |s, _, cx| {
                    s.browse("https://github.com/XY303/SnapHutaoRust#readme", cx)
                })),
            ))
            .child(p.field(
                "bug",
                "GitHub Issue 反馈",
                "提交 Bug 报告或功能建议，附带上面的诊断信息可加速定位",
                p.small("issues", "前往提交").on_click(act(cx, |s, _, cx| {
                    s.browse("https://github.com/XY303/SnapHutaoRust/issues", cx)
                })),
            ));
        col(14.)
            .child(p.header(
                "Feedback",
                "反馈中心与环境诊断（开发中）",
                "查看运行环境、网络连通性与官方社区支持入口",
                action,
            ))
            .child(grid)
            .child(links)
    }
}
