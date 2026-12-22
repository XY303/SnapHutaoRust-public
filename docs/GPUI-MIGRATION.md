# GPUI 迁移验收

分支 `codex/gpui-migration`。以 `38e91e6` 的 Vue 实现和本地数据契约为基准，保留现有 Rust 业务服务。窗口基准为 1150 × 682 逻辑像素，系统缩放 125% 时渲染为 1438 × 853 像素。

## 当前状态

- 已完成 GPUI 入口、可拖动标题栏、浮动和固定导航栏、明暗主题、资源嵌入、弹层及消息通知。运行时直接调用 Services。主程序不再依赖 Tauri、WebView2、Node 或本地开发服务器。
- 十个页面均有原生实现。原版标记为开发中的图鉴沿用原有示例数据，反馈页改用实际网络探测。祈愿表格只绘制可见行。
- 账号菜单、地区和登录方式选择、扫码、短信、国际服密码、邮箱二次验证、第三方及 Cookie 输入已迁移。浏览器验证采用回环地址和单次回调。尚未用真实账号测试第三方授权方是否接受该回调。
- Windows Media Foundation 解码器在本地 VP9 WebM 样本上连续解码通过。首页离开或窗口隐藏后停止解码，失败时保留静态背景。
- 通过原生场景渲染器生成了页面和弹层测试图，使用隔离档案、模拟角色与便笺。动效逐项核对见 [动效对照表](GPUI-MOTION.md)。

## 复查命令

从仓库根目录执行。Windows SDK 安装在非标准位置时，脚本自动从 PATH 查找 fxc.exe。需要本机安装 Windows SDK 和 MSVC，兄弟目录保留 download-api。

```powershell
./tools/native.ps1 test --lib --locked
./tools/native.ps1 test --test archives --locked
./tools/native.ps1 build --release --locked
```

下面的可视化检查需要独立的测试目录。不要把生产用户目录传给测试。脚本构建的 visual-tests 功能仅用于离线渲染，正常构建不会启用。

```powershell
$env:HUTAO_PROFILE_DIR = Join-Path $PWD "target/qa/test-profile"
$env:HUTAO_OFFLINE = "1"
$env:HUTAO_VISUAL_TESTS = "all"
./tools/native.ps1 run --features visual-tests --locked
```

单独在新的 PowerShell 会话运行以上示例，关闭该会话后环境变量不会影响正常启动。截图位于测试档案的 cache/snapshots。也可传逗号分隔的场景名，见 src/ui/visual.rs。

## 页面结构验收

| 原路由 | 原生实现 | 对照范围 |
| --- | --- | --- |
| / | home.rs | 背景切换、公告、可排序卡片、折叠栏与启动面板 |
| /feedback | settings.rs | 六项诊断信息、复制、文档和反馈入口 |
| /launch-game | launch.rs | 资源、启动参数、优化设置、风险提示、下载与多区服转换 |
| /gacha-log | gacha.rs | 档案选择、增量和全量刷新、概览、三个列表、UIGF 导入导出 |
| /daily-note | daily.rs | 未登录提示、追踪角色、树脂与日常指标、探索派遣、通知及 Webhook |
| /avatar-property | characters.rs | 账号选择、角色列表、搜索筛选、装备天赋、核心属性、圣遗物与评分 |
| /wiki-avatar | wiki.rs | 原版条目、元素筛选、搜索、属性、技能与档案 |
| /wiki-weapon | wiki.rs | 原版条目、武器筛选、面板、精炼滑块与特效 |
| /wiki-monster | wiki.rs | 原版条目、分类筛选、抗性和掉落 |
| /settings | settings.rs | 外观、通知、区服、缓存、卡片排序、UIGF 与网络偏好 |

原版十条路由均有对应页面，另有共享账号菜单、登录向导和通知列表。页面覆盖按路由及主要区域验收，不保证每个条件分支或像素完全一致。原版的局部玻璃模糊以半透明面板和预模糊背景近似，LiquidGlass 使用系统模糊及透明度近似。设置中的自动更新、UIGF 版本和网络模式仍是偏好项。旧浏览器本地存储中的外观设置需重新选择。

## 验证记录

- 默认 cargo test --locked 通过 68 项单元测试和 1 项集成测试。启用 debug-cli 的 lib 测试通过 72 项。视频样本、备份往返两项额外测试分别执行通过。三个依赖游戏在线 CDN 的测试未执行。
- 祈愿测试使用临时数据库。UIGF v3 导入、v4 导出、重复导入、已有文件拒绝覆盖均已验证。独立备份的 3 个档案、2,877 条记录经往返逐条比对通过。备份不在仓库。
- 可视化测试使用 1150 × 682 和 1500 × 890 两种窗口，测试档案内含模拟数据。将 HUTAO_VISUAL_TESTS 设为 interactions，使用空的隔离目录，即可模拟导航及控件输入。覆盖十个页面、侧栏固定与取消、展开区、历史记录、导入导出弹层、亮暗主题、首页折叠、登录方式选择。将 HUTAO_WIDE 设为 1 可复查宽窗口的静态场景。可用 HUTAO_TEST_WALLPAPER 指定测试壁纸文件。
- 验证了浏览器回环对模拟响应的处理和取消清理。未提交真实账号密码、登录验证码和授权，没有调用真实签到、Webhook 推送、游戏下载、启动或区服转换。
- Clippy 完成，现有业务后端仍报告 34 条警告，主要为可合并的条件分支。新增 UI 和日志模块没有报告警告。

## 内存观察

Windows Release 构建，默认大小，独立空账号档案，统计单进程专用工作集，未计显存。初版离线无背景约 65 MiB；加入视频暂停与资源回收后，复测离线约 55 MiB，联网静态背景约 78 MiB，活动窗口播放 1080p VP9 动态背景约 202–206 MiB。播放期间约占一个逻辑核心的处理时间。以上是本机短时间采样，不是长期上限，也没有与旧版本在同一负载下做基准对比。

动态背景通常占用最多资源。可点击壁纸切换区的暂停按钮，下次启动会沿用。窗口停用、隐藏、切离主页或系统要求减少动态效果时，界面会请求停止解码。
