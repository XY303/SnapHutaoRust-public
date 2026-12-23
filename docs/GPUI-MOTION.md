# 动效对照表

原版共 106 组样式规则，按主要视觉行为逐项对照，65 组有对应实现（61.3%），31 组部分实现，10 组未计入。部分实现不计入上述百分比。

基准为提交 38e91e6 的 front/src。提取 CSS 和 Vue 样式块中声明 transition、transition-property 或 animation 的选择器，按源文件和完整选择器文本去重，合并媒体查询的重复声明。逗号连接的选择器算一组。保留旧实现中没有挂载的控件，不把新增动画和纯 JS 计数补间加入分子。

“对应”按同一交互的主要过渡效果认定，允许缓动曲线、时长、阴影和次要属性有差别。“部分”表示只还原了部分视觉效果或使用范围。此表是源码对照，非逐帧自动相似度检测。

通用补间见 [motion.rs](../src/ui/motion.rs)，公共控件见 [widgets.rs](../src/ui/widgets.rs)，页面切换见 [shell.rs](../src/ui/shell.rs)，场景与交互检查见 [visual.rs](../src/ui/visual.rs)。

## GamePackageModal.vue

| 序号 | 原选择器 | 结果 | GPUI 行为 |
| --- | --- | --- | --- |
| 1 | `.progress-fill.pkg-indeterminate` | 对应 | 下载进度 · sweep |

## IconSwap.vue

| 序号 | 原选择器 | 结果 | GPUI 行为 |
| --- | --- | --- | --- |
| 2 | `.icon-swap-layer` | 部分 | 图标交替淡化和缩放，未复刻模糊 |

## UserAccountModal.vue

| 序号 | 原选择器 | 结果 | GPUI 行为 |
| --- | --- | --- | --- |
| 3 | `.account-popover-menu` | 未计 | 账号菜单按锚点定位，未做重定位插值 |
| 4 | `.icon-action-btn` | 部分 | 图标背景渐变 |
| 5 | `.account-menu-role` | 对应 | 账号行悬停底色 |
| 6 | `.account-popover-menu.account-menu-pop-enter-active` | 对应 | 菜单淡入与宽度变化 |
| 7 | `.account-popover-menu.account-menu-pop-leave-active` | 对应 | 菜单淡出与宽度变化 |

## animations.css

| 序号 | 原选择器 | 结果 | GPUI 行为 |
| --- | --- | --- | --- |
| 8 | `.page-fade-enter-active` | 对应 | 进入 250 ms，垂直位移 8 px |
| 9 | `.page-fade-leave-active` | 对应 | 离开 150 ms，垂直位移 8 px |
| 10 | `.modal-fade-enter-active .modal-scrim` | 对应 | 遮罩淡入 |
| 11 | `.modal-fade-leave-active .modal-scrim` | 对应 | 遮罩淡出 |
| 12 | `.modal-fade-enter-active .modal-dialog` | 对应 | 弹窗淡入、位移和缩放 |
| 13 | `.modal-fade-leave-active .modal-dialog` | 对应 | 弹窗淡出、位移和缩放 |
| 14 | `.modal-fade-enter-active, .modal-fade-leave-active` | 对应 | 弹层整体透明度 |
| 15 | `.anim-spin` | 未计 | 改用组件扫光 |
| 16 | `.shimmer-loading::after` | 对应 | 白色渐变扫光，每个加载组件独立从头播放，周期 1.35 秒 |
| 17 | `.stagger-grid > *` | 对应 | 按索引错峰淡入和上移 |

## base.css

| 序号 | 原选择器 | 结果 | GPUI 行为 |
| --- | --- | --- | --- |
| 18 | `html` | 部分 | 常用字体随窗宽高调整，非全局字号 |
| 19 | `::-webkit-scrollbar-thumb` | 未计 | 使用原生滚动容器 |
| 20 | `.app-root` | 对应 | 顶部栏高度随布局补间 |
| 21 | `.toolbar-btn` | 部分 | 按钮悬停背景 |
| 22 | `.win-btn` | 对应 | 窗口按钮底色渐变 |
| 23 | `.tasks-pill` | 未计 | 原工具栏未显示任务胶囊 |
| 24 | `.status-dot.running` | 未计 | 原工具栏未显示任务指示灯 |
| 25 | `.sidebar` | 部分 | 导航展开、收起及间距，未插值所有阴影 |
| 26 | `.nav-item` | 部分 | 导航悬停色和标签显隐 |
| 27 | `.nav-item .nav-label` | 对应 | 随侧栏宽度淡入淡出 |
| 28 | `.sidebar-footer-btn` | 部分 | 底部账号和设置悬停底色 |
| 29 | `.sidebar-footer-label` | 对应 | 随侧栏淡入淡出 |
| 30 | `.main-viewport` | 对应 | 固定侧栏改变内容区域左边距 |
| 31 | `.page-container` | 部分 | 内容宽度变化，间距未完全复刻 |

## components.css

| 序号 | 原选择器 | 结果 | GPUI 行为 |
| --- | --- | --- | --- |
| 32 | `.card` | 部分 | 圆角、内边距与间隔随视口调整 |
| 33 | `.btn` | 部分 | 按钮背景渐变，按下时透明度即时变化 |
| 34 | `.segmented-indicator.ready` | 对应 | 分段滑块位置和宽度 |
| 35 | `.segmented-item` | 对应 | 分段文字颜色 |
| 36 | `.chip` | 部分 | 筛选项悬停背景，缺少缩放 |
| 37 | `.input, .select` | 未计 | 沿用 GPUI Kit 输入焦点样式 |
| 38 | `.search-box .input` | 部分 | 搜索框宽度跟随窗口 |
| 39 | `.search-box-clear` | 未计 | 沿用输入框自带清除键 |
| 40 | `.toggle` | 对应 | Switch 轨道淡化 |
| 41 | `.toggle::after` | 对应 | Switch 滑块弹性位移 |
| 42 | `.progress-fill` | 对应 | GrowingBar 宽度 |
| 43 | `.infobar-close` | 未计 | 未单独实现信息条关闭动画 |
| 44 | `.data-table tbody tr` | 对应 | 虚拟列表行悬停底色 |
| 45 | `.setting-row` | 对应 | 行内间距与内边距随视口调整 |
| 46 | `.setting-expander-head` | 部分 | 折叠标题悬停和内边距 |
| 47 | `.setting-expander-chevron` | 对应 | 箭头旋转 180 度 |
| 48 | `.setting-expander-inner` | 对应 | 折叠内容淡出 |
| 49 | `.setting-card.expanded .setting-expander-inner` | 对应 | 展开内容淡入 |
| 50 | `.setting-expander-body` | 对应 | 折叠限高插值 |
| 51 | `.setting-card.expanded .setting-expander-body` | 对应 | 展开限高插值 |
| 52 | `.modal-dialog` | 部分 | 弹层宽度变化，圆角不随尺寸插值 |
| 53 | `.login-nav-btn` | 部分 | 登录侧栏悬停背景 |
| 54 | `.notify-host` | 部分 | 通知宽度随折叠插值，位置直接切换 |
| 55 | `.notify-square` | 部分 | 铃铛悬停底色 |
| 56 | `.notify-host.notify-host-enter-active` | 对应 | 通知进入时淡入与位移 |
| 57 | `.notify-host.notify-host-leave-active` | 对应 | 通知退出时淡出与位移 |
| 58 | `.notify-panel-enter-active` | 对应 | 展开面板淡入和宽度变化 |
| 59 | `.notify-panel-leave-active` | 对应 | 折叠面板淡出和宽度变化 |
| 60 | `.notify-clear, .notify-dismiss` | 部分 | 清空、关闭悬停底色 |
| 61 | `.notify-item-enter-active` | 对应 | 单条淡入和横向滑入 |
| 62 | `.notify-item-leave-active` | 对应 | 单条淡出和高度收缩 |
| 63 | `.notify-item-move` | 未计 | 未单独实现列表重排位移 |
| 64 | `.gacha-cards-row` | 对应 | 横向卡池间隔 |
| 65 | `.pity-pill-bar` | 对应 | 四星与五星保底条宽度 |
| 66 | `.gacha-five-bar` | 对应 | 每次五星记录进度条宽度 |
| 67 | `.skeleton-box` | 对应 | 加载占位块扫光 |

## pages.css

| 序号 | 原选择器 | 结果 | GPUI 行为 |
| --- | --- | --- | --- |
| 68 | `.home-bg-media` | 部分 | 清晰与模糊图层混合，未复刻完整滤镜链 |
| 69 | `.bg-fade-enter-active, .bg-fade-leave-active` | 对应 | 上一张背景与新背景交替淡入 |
| 70 | `.home-bg-scrim` | 对应 | 背景遮罩透明度 |
| 71 | `.home-stage` | 对应 | 主页边距随固定侧栏和视口插值 |
| 72 | `.home-news-dock` | 对应 | 公告卡片宽度和内边距随窗口调整 |
| 73 | `.home-news-tab` | 对应 | 公告标签悬停底色 |
| 74 | `.home-news-item` | 对应 | 公告行悬停底色 |
| 75 | `.home-glass-pill` | 部分 | 自定义卡片按钮悬停背景 |
| 76 | `.home-bg-dot` | 对应 | 当前壁纸圆点宽度与颜色 |
| 77 | `.home-right-rail` | 对应 | 右侧卡片列宽度与间距 |
| 78 | `.home-cards-collapse-bar` | 部分 | 收起栏悬停色，未复刻阴影 |
| 79 | `.home-collapse-chevron` | 对应 | 卡片收起箭头旋转 |
| 80 | `.home-card-stack-wrap` | 对应 | 卡片展开高度和淡入 |
| 81 | `.home-cards-panel.collapsed .home-card-stack-wrap` | 对应 | 卡片折叠高度和淡出 |
| 82 | `.home-glass-card` | 部分 | 玻璃卡片间距和悬停底色 |
| 83 | `.home-icon-btn` | 部分 | 刷新按钮悬停底色 |
| 84 | `.home-mini-bar-fill` | 对应 | 树脂条宽度 |
| 85 | `.home-glass-btn` | 部分 | 快捷按钮悬停背景 |
| 86 | `.home-week-mini-btn` | 部分 | 周历按钮悬停背景 |
| 87 | `.home-launch-account` | 对应 | 登录区域悬停背景 |
| 88 | `.home-launch-setting-btn` | 对应 | 启动配置按钮悬停背景 |
| 89 | `.home-launcher-play-btn` | 部分 | 高亮蒙层和加载扫光，未复刻滤镜 |
| 90 | `.split-layout` | 对应 | 图鉴分栏宽度和间距 |
| 91 | `.roster-item` | 对应 | 图鉴与角色列表悬停底色 |
| 92 | `.auto-grid, .auto-grid-sm, .stat-row, .kv-list` | 部分 | 部分卡片间距变化 |

## AvatarPropertyView.vue

| 序号 | 原选择器 | 结果 | GPUI 行为 |
| --- | --- | --- | --- |
| 93 | `.ap-layout` | 对应 | 角色列表宽度与分栏间距 |
| 94 | `.ap-detail-card` | 对应 | 角色卡内边距与间距 |
| 95 | `.ap-ambient-art` | 部分 | 角色立绘宽度随出现变化 |
| 96 | `.ap-ambient-art-img` | 对应 | 立绘加载后淡入 |
| 97 | `.ap-info-column` | 部分 | 立绘出现时调整信息列宽 |

## DailyNoteView.vue

| 序号 | 原选择器 | 结果 | GPUI 行为 |
| --- | --- | --- | --- |
| 98 | `.dn-grid` | 对应 | 便笺卡片间距 |

## GachaLogView.vue

| 序号 | 原选择器 | 结果 | GPUI 行为 |
| --- | --- | --- | --- |
| 99 | `.gacha-refresh-bar` | 部分 | 刷新条进入透明度，结束时直接移除 |
| 100 | `.gacha-refresh-bar-fill` | 对应 | 刷新进度横移 |
| 101 | `.gacha-pool-card` | 部分 | 刷新中的卡池高亮底色与边框 |
| 102 | `.gacha-refresh-menu-item` | 对应 | 刷新方式菜单悬停 |
| 103 | `.gacha-menu-fade-enter-active` | 对应 | 下拉菜单淡入和偏移 |
| 104 | `.gacha-menu-fade-leave-active` | 对应 | 菜单关闭时淡出和偏移 |
| 105 | `.gacha-five-row.is-new` | 对应 | 新五星记录边框高亮 2200 ms |

## LaunchGameView.vue

| 序号 | 原选择器 | 结果 | GPUI 行为 |
| --- | --- | --- | --- |
| 106 | `.progress-fill.indeterminate` | 未计 | 区服转换只在组标题保留进度条，任务行改为整行扫光 |
