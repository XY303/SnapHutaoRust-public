# C# 原版 UI 迁移指南

本文依据 C# 仓库的本地工作区，基准提交为 `3158e0c66`。覆盖 WinUI 应用项目中的 150 个 XAML 文件，并列出相关的纯 C# UI 入口。链接按当前两仓库的目录布局指向原源码。

Tauri 现有入口为 [Rust 窗口](src/main.rs)、[窗口配置](tauri.conf.json)、[前端外壳](front/src/App.vue)、[主页](front/src/views/HomeView.vue) 和 [后端 API 封装](front/src/api/index.js)。下文记录的是 **C# 原版功能**，可作为 Tauri 视觉迁移时的页面、组件和状态清单。

定位实现时，从 XAML 查布局、模板、绑定和资源键，再打开同名 `.xaml.cs` 查看事件及导航参数，沿 ViewModel 的属性和命令找到状态来源。主导航以 [MainView.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/MainView.xaml) 的 `NavigateTo` 为准。条件入口同时核对功能开关、命令可用性和可见性绑定。

## 主导航与页面

| 入口 | C# 页面 | ViewModel | 功能 |
| --- | --- | --- | --- |
| 常用 | [AnnouncementPage.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Page/AnnouncementPage.xaml) | [AnnouncementViewModel](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Home/AnnouncementViewModel.cs) | 主页。七张功能卡片由设置控制显隐和排序，另有欢迎区、版本提示、兑换码、活动／游戏公告及资讯。 |
| 常用 | [HutaoPassportPage.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Page/HutaoPassportPage.xaml) | [HutaoPassportViewModel](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/HutaoPassport/HutaoPassportViewModel.cs) | 胡桃通行证。注册、登录、账户资料、改名、密码重置、兑换码及注销。 |
| 常用 | [FeedbackPage.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Page/FeedbackPage.xaml) | [FeedbackViewModel](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Feedback/FeedbackViewModel.cs) | 反馈中心。版本、设备与网络诊断、WebView2／代理／回环信息、服务器状态、常用链接及功能指引。 |
| 常用 | [PluginPage.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Page/PluginPage.xaml) | [PluginViewModel](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Plugin/PluginViewModel.cs) | 插件管理。展示插件列表及运行状态，从列表进入插件设置。 |
| 工具 | [LaunchGamePage.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Page/LaunchGamePage.xaml) | [LaunchGameViewModel](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Game/LaunchGameViewModel.cs) | 启动游戏。游戏路径、安装信息、安装／更新／预下载／渠道转换、账号和服务器、启动参数及高级启动、悬浮窗、快捷方式。 |
| 工具 | [GachaLogPage.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Page/GachaLogPage.xaml) | [GachaLogViewModel](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/GachaLog/GachaLogViewModel.cs) | 祈愿记录。账号档案和刷新方式、UIGF 导入导出、胡桃云、常规／集录祈愿切换、概览、历史、角色、武器、卡池倒计时和统计。 |
| 工具 | [AchievementPage.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Page/AchievementPage.xaml) | [AchievementViewModel](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Achievement/AchievementViewModel.cs) | 成就管理。选择或创建档案、导入成就、检索和筛选成就分类、维护完成状态及查看进度。 |
| 工具 | [DailyNotePage.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Page/DailyNotePage.xaml) | [DailyNoteViewModel](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/DailyNote/DailyNoteViewModel.cs) | 实时便笺。管理角色便笺、刷新数据、显示树脂与其他日常进度，配置通知和 Webhook。 |
| 工具 | [AvatarPropertyPage.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Page/AvatarPropertyPage.xaml) | [AvatarPropertyViewModel](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/AvatarProperty/AvatarPropertyViewModel.cs) | 我的角色。账号角色列表及养成信息、属性、武器、圣遗物、天赋等详情，可从角色数据生成养成计划。 |
| 工具 | [BackpackPage.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Page/BackpackPage.xaml) | [BackpackViewModel](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Backpack/BackpackViewModel.cs) | 背包物品。档案创建、切换、移除及采集刷新。按武器、圣遗物、养成道具、食物、材料、小道具、任务、贵重品、摆设分类，提供圣遗物评分设置。 |
| 工具 | [CultivationPage.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Page/CultivationPage.xaml) | [CultivationViewModel](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Cultivation/CultivationViewModel.cs) | 养成计划。项目管理、角色和武器目标、培养等级区间、材料总量及缺口，支持单项和批量调整。 |
| 周期 | [SpiralAbyssRecordPage.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Page/SpiralAbyssRecordPage.xaml) | [SpiralAbyssViewModel](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/SpiralAbyss/SpiralAbyssViewModel.cs) | 深境螺旋。期数、楼层和战斗记录、星数、队伍、战斗数据、本地统计、上传及胡桃数据库统计。 |
| 周期 | [RoleCombatPage.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Page/RoleCombatPage.xaml) | [RoleCombatViewModel](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/RoleCombat/RoleCombatViewModel.cs) | 幻想真境剧诗。挑战详情、回合、借用与助演、奖励或徽章统计、记录上传与数据库概览。 |
| 周期 | [HardChallengePage.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Page/HardChallengePage.xaml) | [HardChallengeViewModel](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/HardChallenge/HardChallengeViewModel.cs) | 幽境危战。刷新挑战记录并查看挑战详情、阵容、成绩及胡桃统计相关区块。 |
| 资料 | [WikiAvatarPage.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Page/WikiAvatarPage.xaml) | [WikiAvatarViewModel](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Wiki/WikiAvatarViewModel.cs) | 角色图鉴。筛选角色，查看属性、技能、命座、培养材料及名片、拖尾、料理、语音、故事等资料，可加入养成计划。 |
| 资料 | [WikiWeaponPage.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Page/WikiWeaponPage.xaml) | [WikiWeaponViewModel](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Wiki/WikiWeaponViewModel.cs) | 武器图鉴。筛选武器，查看属性、特效、突破材料等详情，可加入养成计划。 |
| 资料 | [WikiMonsterPage.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Page/WikiMonsterPage.xaml) | [WikiMonsterViewModel](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Wiki/WikiMonsterViewModel.cs) | 怪物图鉴。怪物列表、分类及选中怪物的资料和掉落展示。 |
| 底部入口 | [SettingPage.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Page/SettingPage.xaml) | [SettingViewModel](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Setting/SettingViewModel.cs) | 设置。应用更新与启动、外观、数据和缓存、网络、热键、小窗、首页设置、游戏及祈愿选项等。 |
| 插件子页 | [PluginSettingPage.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Page/PluginSettingPage.xaml) | [PluginSettingViewModel](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Plugin/PluginSettingViewModel.cs) | 单个插件的设置入口。以所选插件及其设置内容为上下文。 |
| 内部测试 | [TestPage.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Page/TestPage.xaml) | [TestViewModel](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/TestViewModel.cs) | 内部测试页，用于验证控件和实验功能。 |

## 纯 C# 入口及资源

- 应用启动和窗口生命周期。[App.xaml.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/App.xaml.cs) · [Bootstrap.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/Bootstrap.cs) · [XamlApplicationLifetime.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/XamlApplicationLifetime.cs) · [Core/LifeCycle/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/Core/LifeCycle/)
- 主导航、返回、页面参数和主界面状态。[UI/Xaml/View/MainView.xaml.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/MainView.xaml.cs) · [ViewModel/MainViewModel.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/MainViewModel.cs) · [Service/Navigation/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/Service/Navigation/) · [UI/Xaml/Behavior/ServiceRecipientNavigationViewBehavior.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Behavior/ServiceRecipientNavigationViewBehavior.cs) · [UI/Xaml/Control/NavigationViewItemHelper.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/NavigationViewItemHelper.cs)
- 窗口 DPI、位置、标题栏区域和关闭行为。[UI/Windowing/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Windowing/) · [UI/Xaml/View/Window/MainWindow.xaml.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/MainWindow.xaml.cs) · [Service/LastWindowCloseBehavior.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/Service/LastWindowCloseBehavior.cs)
- 首次运行步骤依次为语言、文档与隐私政策、环境、数据目录、常用设置、图像资源设置与下载、控件材质和完成。[ViewModel/Guide/GuideState.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Guide/GuideState.cs) · [ViewModel/Guide/GuideNavigation.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Guide/GuideNavigation.cs) · [ViewModel/Guide/GuideViewModel.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Guide/GuideViewModel.cs)
- 账号视图及账号状态。[ViewModel/User/UserViewModel.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/User/UserViewModel.cs) · [UI/Xaml/View/UserView.xaml.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/UserView.xaml.cs)
- 系统托盘宿主、控制器和命令。[UI/Shell/NotifyIconXamlHostWindow.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Shell/NotifyIconXamlHostWindow.cs) · [UI/Shell/NotifyIconController.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Shell/NotifyIconController.cs) · [ViewModel/NotifyIconViewModel.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/NotifyIconViewModel.cs)
- 窗口式对话框工厂及排队机制。页面内嵌浮层、快捷菜单和确认交互可从对应 XAML 的 Flyout、ContentDialog、ContextFlyout 与绑定命令定位。[Factory/WindowedContentDialog/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/Factory/WindowedContentDialog/) · [UI/Xaml/Behavior/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Behavior/)
- 纯 C# 的账号洞察窗口调度、图表、祈愿数据、API 与提示词。[UI/Xaml/View/Window/AccountInsightsWindows.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/AccountInsightsWindows.cs) · [UI/Xaml/View/Window/AccountInsightsWindow.Charts.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/AccountInsightsWindow.Charts.cs) · [UI/Xaml/View/Window/AccountInsightsWindow.Gacha.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/AccountInsightsWindow.Gacha.cs) · [UI/Xaml/View/Window/AccountInsightsWindow.Api.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/AccountInsightsWindow.Api.cs) · [UI/Xaml/View/Window/AccountInsightsWindow.Prompt.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/AccountInsightsWindow.Prompt.cs) · [ViewModel/AI/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/AI/)
- Liquid Glass 窗口调度、材质和预览。[UI/Xaml/View/Window/LiquidGlassSettingsWindows.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/LiquidGlassSettingsWindows.cs) · [UI/Xaml/View/Window/LiquidGlassPreview.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/LiquidGlassPreview.cs) · [UI/Xaml/Media/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Media/)
- 下载速度测试窗口、曲线处理和回放。[UI/Xaml/View/Window/SpeedGraphTestWindow.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/SpeedGraphTestWindow.cs) · [UI/Xaml/View/Window/GamePackageOperationSpeedGraphHelper.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/GamePackageOperationSpeedGraphHelper.cs) · [UI/Xaml/View/Window/GamePackageOperationSpeedGraphPlayback.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/GamePackageOperationSpeedGraphPlayback.cs) · [ViewModel/Game/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Game/)
- 无独立 XAML 的通用控件包括 DataTable／DataRow、等宽／交错／换行布局、ComboBox2、ScopedPage 和富文本描述控件。[UI/Xaml/Control/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/) · [UI/Xaml/Control/Panel/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Panel/) · [UI/Xaml/Control/TextBlock/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/TextBlock/)
- 系统输入、窗口外壳、UI 内容和文本辅助实现。[UI/Input/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Input/) · [UI/Shell/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Shell/) · [UI/Content/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Content/) · [UI/Text/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Text/)
- 应用标志和启动图、内置素材、导航图、物品图、国际化文案及引导文案。根据 XAML 中的 ResourceString 键或绑定的资源名称检索。[Assets/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/Assets/) · [Resource/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/Resource/) · [Resource/Navigation/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/Resource/Navigation/) · [Resource/ItemIcon/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/Resource/ItemIcon/) · [Resource/Localization/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/Resource/Localization/) · [Resource/GuideLocalization/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/Resource/GuideLocalization/)

## 设置页分区

- 应用级常规设置、更新与启动。[SettingViewModel.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Setting/SettingViewModel.cs)
- 语言、主题、背景图与视频、控件材质、关闭按钮与托盘。[SettingAppearanceViewModel.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Setting/SettingAppearanceViewModel.cs)
- 数据目录、缓存和静态资源。[SettingFolderViewModel.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Setting/SettingFolderViewModel.cs) · [SettingStorageViewModel.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Setting/SettingStorageViewModel.cs)
- 首页卡片显隐与排序、周历时区、公告区服和活动公告。[SettingHomeViewModel.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Setting/SettingHomeViewModel.cs) · [SettingHomeCardViewModel.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Setting/SettingHomeCardViewModel.cs)
- 热键、小窗播放与快进、隐藏及透明度。[SettingHotKeyViewModel.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Setting/SettingHotKeyViewModel.cs) · [SettingWebViewViewModel.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Setting/SettingWebViewViewModel.cs)
- 游戏相关选项。[SettingGameViewModel.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Setting/SettingGameViewModel.cs)
- 祈愿显示项及 UIGF 配置。[SettingGachaLogViewModel.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Setting/SettingGachaLogViewModel.cs)
- Geetest 自定义地址。[SettingGeetestViewModel.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/ViewModel/Setting/SettingGeetestViewModel.cs)
- 网络域名模式。[Web/ServerDomainService.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/Web/ServerDomainService.cs)

## WebView 内容入口

- 公告详情。[AnnouncementWebView2ContentProvider.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/WebView2/AnnouncementWebView2ContentProvider.cs)
- 更新日志。[UpdateLogContentProvider.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/WebView2/UpdateLogContentProvider.cs)
- 普通网页。[DefaultWebView2ContentProvider.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/WebView2/DefaultWebView2ContentProvider.cs)
- Geetest 验证。[GeetestWebView2ContentProvider.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/WebView2/GeetestWebView2ContentProvider.cs)
- 海外第三方登录。[OverseaThirdPartyLoginWebView2ContentProvider.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/WebView2/OverseaThirdPartyLoginWebView2ContentProvider.cs)
- 米哈游 JS Bridge 网页及 URI 来源。[MiHoYoJSBridgeWebView2ContentProvider.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/WebView2/MiHoYoJSBridgeWebView2ContentProvider.cs) · [StaticJSBridgeUriSourceProvider.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/WebView2/StaticJSBridgeUriSourceProvider.cs) · [IJSBridgeUriSourceProvider.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/WebView2/IJSBridgeUriSourceProvider.cs)

网页内容调度、外部来源与桥接可沿 [UI/Xaml/View/Window/WebView2/IWebView2ContentProvider.cs](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/WebView2/IWebView2ContentProvider.cs)、[Web/WebView2/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/Web/WebView2/) 和 [Web/Bridge/](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/Web/Bridge/) 查找。

## 应用壳、引导和托盘视图

| C# 源码 | 功能 |
| --- | --- |
| [App.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/App.xaml) | 应用级资源字典、主题、控件模板与转换器装配。 |
| [NotifyIconContextMenu.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Shell/NotifyIconContextMenu.xaml) | 系统托盘菜单；命令与状态由 NotifyIconViewModel 和 NotifyIconController 协作。 |
| [GuideView.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/GuideView.xaml) | 首次运行向导的各步骤内容、导航与进度。 |
| [InfoBarView.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/InfoBarView.xaml) | 全局信息条，承载状态、警告和错误通知。 |
| [MainView.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/MainView.xaml) | 主导航和内容宿主、标题栏、后台任务面板、账号与设置入口。 |
| [OverlayView.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/OverlayView.xaml) | 游戏悬浮层的内容视图，与启动悬浮窗配合。 |
| [UserView.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/UserView.xaml) | 账号和游戏角色管理界面，承载账号选择、添加、切换及角色绑定相关操作。 |

## 独立窗口

| C# 源码 | 功能 |
| --- | --- |
| [AccountInsightsWindow.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/AccountInsightsWindow.xaml) | 账号洞察窗口，包含数据与图表展示、AI 助手工作区和模型配置。 |
| [ExceptionWindow.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/ExceptionWindow.xaml) | 异常窗口，展示错误、诊断信息及反馈相关操作。 |
| [GamePackageOperationWindow.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/GamePackageOperationWindow.xaml) | 安装、更新或预下载等资源操作的进度；含速率曲线与下载状态。 |
| [GuideWindow.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/GuideWindow.xaml) | 首次运行向导的独立窗口。 |
| [IdentifyMonitorWindow.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/IdentifyMonitorWindow.xaml) | 多显示器设置中的屏幕识别窗口。 |
| [LaunchExecutionOverlayWindow.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/LaunchExecutionOverlayWindow.xaml) | 游戏启动过程／运行悬浮窗，承载叠加层 UI。 |
| [LiquidGlassControlsWindow.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/LiquidGlassControlsWindow.xaml) | Liquid Glass 控件外观设置及预览。 |
| [LiquidGlassEffectsWindow.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/LiquidGlassEffectsWindow.xaml) | Liquid Glass 效果参数设置及预览。 |
| [MainWindow.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/MainWindow.xaml) | 应用主窗口、标题栏和主视图宿主，负责窗口外观及关闭行为接入。 |
| [ScriptingWindow.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/ScriptingWindow.xaml) | 脚本工作窗口；入口与可用性以实际命令和构建条件为准。 |
| [CompactWebView2Window.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/WebView2/CompactWebView2Window.xaml) | 紧凑网页／视频小窗，关联播放快捷键、窗口位置及非活动透明度。 |
| [WebView2Window.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Window/WebView2/WebView2Window.xaml) | 常规网页窗口，具体网页内容由对应内容提供器决定。 |

## 主页卡片

| C# 源码 | 功能 |
| --- | --- |
| [AchievementCard.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Card/AchievementCard.xaml) | 主页成就入口。 |
| [CalendarCard.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Card/CalendarCard.xaml) | 主页周历、角色生日和当日材料；受服务器时区设置影响。 |
| [DailyNoteCard.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Card/DailyNoteCard.xaml) | 主页实时便笺摘要、账号切换及刷新。 |
| [GachaStatisticsCard.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Card/GachaStatisticsCard.xaml) | 主页祈愿档案与各池五星／四星保底计数。 |
| [LaunchGameCard.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Card/LaunchGameCard.xaml) | 主页启动游戏入口、游戏账号选择和进程状态。 |
| [SignInCard.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Card/SignInCard.xaml) | 主页签到状态、奖品格、签到及补签入口。 |
| [TravelersDiaryCard.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Card/TravelersDiaryCard.xaml) | 主页旅行者札记，显示今日与本月原石／摩拉等收益。 |

## 业务及通用对话框

| C# 源码 | 功能 |
| --- | --- |
| [AchievementArchiveCreateDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/AchievementArchiveCreateDialog.xaml) | 创建成就档案。 |
| [AchievementImportDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/AchievementImportDialog.xaml) | 选择成就导入方式和数据。 |
| [AvatarPropertyMultiAvatarCultivateSelectDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/AvatarPropertyMultiAvatarCultivateSelectDialog.xaml) | 从多个角色中选择要加入养成计划的角色。 |
| [BackpackArchiveCreateDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/BackpackArchiveCreateDialog.xaml) | 创建背包档案。 |
| [BackpackArchivePickerDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/BackpackArchivePickerDialog.xaml) | 选择背包档案。 |
| [BackpackReliquaryScoreConfigDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/BackpackReliquaryScoreConfigDialog.xaml) | 编辑圣遗物评分配置。 |
| [CountdownConfirmDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/CountdownConfirmDialog.xaml) | 带倒计时的确认。 |
| [CultivateProjectDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/CultivateProjectDialog.xaml) | 创建或编辑养成项目。 |
| [CultivatePromotionDeltaBatchDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/CultivatePromotionDeltaBatchDialog.xaml) | 批量设置养成区间。 |
| [CultivatePromotionDeltaDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/CultivatePromotionDeltaDialog.xaml) | 设置单项养成等级／突破区间。 |
| [DailyNoteNotificationDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/DailyNoteNotificationDialog.xaml) | 配置实时便笺通知。 |
| [DailyNoteWebhookDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/DailyNoteWebhookDialog.xaml) | 配置实时便笺 Webhook。 |
| [DownloadSourceDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/DownloadSourceDialog.xaml) | 选择下载来源。 |
| [GachaLogRefreshProgressDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/GachaLogRefreshProgressDialog.xaml) | 显示祈愿记录刷新进度。 |
| [GachaLogUrlDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/GachaLogUrlDialog.xaml) | 手动输入祈愿记录链接。 |
| [GeetestCustomUrlDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/GeetestCustomUrlDialog.xaml) | 配置 Geetest 自定义网址。 |
| [HutaoPassportLoginDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/HutaoPassportLoginDialog.xaml) | 胡桃通行证登录。 |
| [HutaoPassportRegisterDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/HutaoPassportRegisterDialog.xaml) | 胡桃通行证注册。 |
| [HutaoPassportResetPasswordDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/HutaoPassportResetPasswordDialog.xaml) | 重置胡桃通行证密码。 |
| [HutaoPassportResetUsernameDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/HutaoPassportResetUsernameDialog.xaml) | 修改胡桃通行证用户名。 |
| [HutaoPassportUnregisterDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/HutaoPassportUnregisterDialog.xaml) | 确认注销胡桃通行证。 |
| [HutaoPassportUseRedeemCodeDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/HutaoPassportUseRedeemCodeDialog.xaml) | 使用胡桃通行证兑换码。 |
| [LastWindowCloseBehaviorConfigurationDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/LastWindowCloseBehaviorConfigurationDialog.xaml) | 配置关闭最后一个窗口时的行为。 |
| [LaunchGameAccountNameDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/LaunchGameAccountNameDialog.xaml) | 设置游戏启动账号显示名称。 |
| [LaunchGameConfigurationFixDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/LaunchGameConfigurationFixDialog.xaml) | 展示游戏配置修复选项及确认。 |
| [LaunchGameInstallGameDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/LaunchGameInstallGameDialog.xaml) | 选择游戏安装配置及位置。 |
| [LaunchGamePackageConvertDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/LaunchGamePackageConvertDialog.xaml) | 确认游戏包／渠道转换。 |
| [MirrorChyanCdkDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/MirrorChyanCdkDialog.xaml) | 输入 Mirror 酱 CDK。 |
| [ReconfirmDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/ReconfirmDialog.xaml) | 通用二次确认。 |
| [SpiralAbyssUploadRecordHomaNotLoginDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/SpiralAbyssUploadRecordHomaNotLoginDialog.xaml) | 上传深境螺旋记录前的未登录提示。 |
| [UIGFExportDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/UIGFExportDialog.xaml) | 选择导出账号与 UIGF 数据选项。 |
| [UIGFImportDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/UIGFImportDialog.xaml) | 选择导入 UIGF 数据及 UID 对应关系。 |
| [UserAccountPasswordDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/UserAccountPasswordDialog.xaml) | 账号密码登录输入。 |
| [UserAccountVerificationDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/UserAccountVerificationDialog.xaml) | 账号登录或安全校验流程。 |
| [UserDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/UserDialog.xaml) | 用户／游戏账号管理对话框。 |
| [UserMobileCaptchaDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/UserMobileCaptchaDialog.xaml) | 手机号和短信验证码登录。 |
| [UserQRCodeDialog.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Dialog/UserQRCodeDialog.xaml) | 二维码登录与扫码状态。 |

## 业务专用控件

| C# 源码 | 功能 |
| --- | --- |
| [BaseValueSlider.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Specialized/BaseValueSlider.xaml) | 数值基准滑块。 |
| [BeyondStandardStatisticsCard.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Specialized/BeyondStandardStatisticsCard.xaml) | 特殊祈愿池统计卡片。 |
| [CountdownCard.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Specialized/CountdownCard.xaml) | 倒计时显示卡片。 |
| [DescParamComboBox.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Specialized/DescParamComboBox.xaml) | 描述或技能文本参数选择。 |
| [HutaoStatisticsCard.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Specialized/HutaoStatisticsCard.xaml) | 胡桃统计卡片。 |
| [LaunchGameResourceExpander.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Specialized/LaunchGameResourceExpander.xaml) | 启动页的游戏资源详细状态及操作区。 |
| [SkillPivot.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Specialized/SkillPivot.xaml) | 技能内容的分组切换。 |
| [SophonProgressBar.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Specialized/SophonProgressBar.xaml) | 游戏资源包进度显示。 |
| [StatisticsCard.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Specialized/StatisticsCard.xaml) | 通用统计卡片。 |
| [StatisticsSegmented.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/View/Specialized/StatisticsSegmented.xaml) | 统计视图的分段选择器。 |

## 共享控件及 AI 对话组件

| C# 源码 | 功能 |
| --- | --- |
| [AgentSettingsView.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/AgentSettingsView.xaml) | 账号洞察的 AI 模型与提供商设置。 |
| [AgentWorkspaceView.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/AgentWorkspaceView.xaml) | 账号洞察 AI 工作区，包括对话、消息、输入与工具反馈。 |
| [AutoSortList.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/AutoSortBox/AutoSortList.xaml) | 可排序列表与排序项。 |
| [AutoSuggestTokenBox.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/AutoSuggestBox/AutoSuggestTokenBox.xaml) | 可输入和选择多个搜索令牌的建议框。 |
| [AutoSuggestTokenBoxItem.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/AutoSuggestBox/AutoSuggestTokenBoxItem.xaml) | 建议框单个令牌模板。 |
| [CardBlock.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Card/CardBlock.xaml) | 卡片内容块。 |
| [CardProgressBar.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Card/CardProgressBar.xaml) | 卡片内进度条。 |
| [HorizontalCard.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Card/HorizontalCard.xaml) | 横向卡片。 |
| [TitleCard.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Card/TitleCard.xaml) | 标题卡片。 |
| [VerticalCard.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Card/VerticalCard.xaml) | 纵向卡片。 |
| [ChatMarkdownSegmentView.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/ChatElements/ChatMarkdownSegmentView.xaml) | 对话中的 Markdown 片段。 |
| [ChatMessageView.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/ChatElements/ChatMessageView.xaml) | 单条对话消息结构。 |
| [ChatObjectSegmentView.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/ChatElements/ChatObjectSegmentView.xaml) | 对话的结构化对象片段。 |
| [ChatToolApprovalRequestSegmentView.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/ChatElements/ChatToolApprovalRequestSegmentView.xaml) | 工具调用审批请求的展示。 |
| [ChatToolCallSegmentView.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/ChatElements/ChatToolCallSegmentView.xaml) | 工具调用片段。 |
| [ChatToolResultSegmentView.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/ChatElements/ChatToolResultSegmentView.xaml) | 工具结果片段。 |
| [TextMorphEffect.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Effect/TextMorphEffect.xaml) | 文本变形动画。 |
| [Elevation.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Elevation.xaml) | 控件层级／阴影呈现。 |
| [CachedImage.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Image/CachedImage.xaml) | 可缓存的图片控件。 |
| [ItemFlyoutContent.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/ItemFlyoutContent.xaml) | 物品悬浮详情内容。 |
| [ItemIcon.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/ItemIcon.xaml) | 物品图标。 |
| [KeyComboBox.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/KeyComboBox.xaml) | 快捷键输入控件。 |
| [LayoutSwitch.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/LayoutSwitch.xaml) | 布局切换控件。 |
| [Loading.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Loading.xaml) | 加载状态。 |
| [LockIcon.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/LockIcon.xaml) | 锁定状态图标。 |
| [MarkIcon.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/MarkIcon.xaml) | 标记图标。 |
| [MarkdownCodeBlockView.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Markdown/MarkdownCodeBlockView.xaml) | Markdown 代码块。 |
| [MarkdownInlineCodeView.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Markdown/MarkdownInlineCodeView.xaml) | Markdown 行内代码。 |
| [MarkdownTableView.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Markdown/MarkdownTableView.xaml) | Markdown 表格。 |
| [MarkdownTextBlock.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Markdown/MarkdownTextBlock.xaml) | Markdown 渲染主体。 |
| [DataColumn.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Panel/DataTable/DataColumn.xaml) | 表格列定义与呈现。 |
| [SanctifyingElixirIcon.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/SanctifyingElixirIcon.xaml) | 祝圣之霜道具图标。 |
| [StandardView.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/StandardView.xaml) | 标准页面内容骨架。 |
| [LinkPresenter.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/TextBlock/LinkPresenter.xaml) | 链接内容展示。 |
| [RateDeltaTextBlock.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/TextBlock/RateDeltaTextBlock.xaml) | 数值比率或差值展示。 |

## 主题和样式资源

| C# 源码 | 功能 |
| --- | --- |
| [Card.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Theme/Card.xaml) | 卡片主题资源。 |
| [Color.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Theme/Color.xaml) | 主题颜色资源。 |
| [ComboBox.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Theme/ComboBox.xaml) | 下拉选择框资源。 |
| [Converter.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Theme/Converter.xaml) | XAML 值转换器资源。 |
| [CornerRadius.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Theme/CornerRadius.xaml) | 圆角规格。 |
| [FlyoutStyle.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Theme/FlyoutStyle.xaml) | 浮层样式。 |
| [FontStyle.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Theme/FontStyle.xaml) | 文字样式。 |
| [Glyph.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Theme/Glyph.xaml) | 字形和符号引用。 |
| [InfoBarOverride.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Theme/InfoBarOverride.xaml) | 信息条覆盖样式。 |
| [ItemsPanelTemplate.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Theme/ItemsPanelTemplate.xaml) | 列表面板模板。 |
| [MaterialNative.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Theme/MaterialNative.xaml) | 原生材质资源。 |
| [NumericValue.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Theme/NumericValue.xaml) | 共享数值。 |
| [PageOverride.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Theme/PageOverride.xaml) | 页面相关覆盖资源。 |
| [PivotOverride.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Theme/PivotOverride.xaml) | Pivot 页签覆盖样式。 |
| [ScrollViewer.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Theme/ScrollViewer.xaml) | 滚动容器样式。 |
| [SegmentedOverride.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Theme/SegmentedOverride.xaml) | 分段控件覆盖样式。 |
| [SettingsStyle.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Theme/SettingsStyle.xaml) | 设置页控件样式。 |
| [Thickness.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Theme/Thickness.xaml) | 间距及厚度规格。 |
| [TransitionCollection.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Theme/TransitionCollection.xaml) | 过渡集合。 |
| [Uri.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Theme/Uri.xaml) | 共享 URI 资源。 |
| [VisualMaterials.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Theme/VisualMaterials.xaml) | 视觉材质资源。 |
| [WindowOverride.xaml](../../CSharp/Snap.Hutao.Remastered/src/Snap.Hutao.Remastered/Snap.Hutao.Remastered/UI/Xaml/Control/Theme/WindowOverride.xaml) | 窗口相关覆盖资源。 |

## Tauri 视觉复刻检查

1. 从原界面记录默认入口、导航分组、所选页签、可见条件和窗口尺寸。设置页与引导页按分区或步骤分别核对。
2. 每页检查顶栏、列表和详情、二级页签、浮层，以及空、加载、失败等状态。依赖账号、游戏、下载或网络的数据区可用静态样例呈现。
3. 根据 XAML 资源键核对中文文案和图标。宽窄窗口分别检查侧栏、卡片折行、长标题和滚动区域；独立窗口、托盘菜单及弹窗也需查看各自的打开和关闭状态。
