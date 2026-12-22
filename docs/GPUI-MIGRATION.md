# GPUI 迁移验收

分支 `codex/gpui-migration`。以 `38e91e6` 的 Vue 实现和本地数据契约为基准，保留现有 Rust 业务服务。窗口基准为 1150 × 682 逻辑像素，系统缩放 125% 时渲染为 1438 × 853 像素。

## 当前状态

- 已完成 GPUI 入口、可拖动标题栏、浮动和固定导航栏、明暗主题、资源嵌入、弹层及消息通知。运行时直接调用 Services。主程序不再依赖 Tauri、WebView2、Node 或本地开发服务器。
- 十个页面均有原生实现。原版标记为开发中的图鉴沿用原有示例数据，反馈页改用实际网络探测。祈愿表格只绘制可见行。
- 账号菜单、地区和登录方式选择、扫码、短信、国际服密码、邮箱二次验证、第三方及 Cookie 输入已迁移。浏览器验证采用回环地址和单次回调。尚未用真实账号测试第三方授权方是否接受该回调。
- Windows Media Foundation 解码器在本地 VP9 WebM 样本上连续解码通过。首页离开或窗口隐藏后停止解码，失败时保留静态背景。
- 通过原生场景渲染器生成了页面和弹层测试图，使用隔离档案、模拟角色与便笺。仍需确认加载和错误状态、跨页交互、动画覆盖及运行时内存。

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

## 验证记录

- 第一轮原生单元测试 63 项通过，4 项需外部环境，其中视频解码已单独验证。其余三项需要游戏 CDN，不作为离线测试的一部分。
- 祈愿测试使用临时数据库。UIGF v3 导入、v4 导出、重复导入、已有文件拒绝覆盖均已验证。独立备份的 3 个档案、2,877 条记录经往返逐条比对通过。备份不在仓库。
- 尚未执行真实游戏下载、游戏启动、渠道切换、登录、短信、签到或 Webhook 推送。请勿以此测试替代线上授权验收。

## 后续检查

1. 核对 Release 构建、动态背景、最小化和长时间内存曲线。
2. 对照原始过渡效果，完善移动、淡入和低动画偏好。验证弹层、滚动、菜单、窗口按钮及缩放。
3. 检查配置及账号生命周期、临时文件清理和写入边界，更新 README 及后端文档，清理不再使用的旧入口。
4. 最终重新运行测试和构建并记录验收结果。

