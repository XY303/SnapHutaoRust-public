# Snap Hutao Rust · 胡桃工具箱

面向 Windows 的《原神》桌面工具。使用 Rust、Tauri 2 和 Vue 3 构建，支持管理游戏安装、查看角色面板、同步祈愿记录和跟踪实时便笺。

**当前版本为 0.0.1-Alpha。** 反馈中心、角色图鉴、武器图鉴和怪物图鉴仍在开发中。

## 主要功能

| 页面 | 功能 |
| --- | --- |
| 主页与账号 | 切换游戏账号、查看公告和签到奖励，可开启启动时多账号自动签到 |
| 启动游戏 | 定位游戏目录、配置启动选项，在官服、B 服和国际服之间转换 |
| 游戏下载 | 选择语音包，执行全新安装、差异更新或下一版本预下载 |
| 我的角色 | 按账号刷新角色，搜索和筛选角色，查看属性、武器、天赋、命座与圣遗物评分。战绩提供立绘时可点击预览 |
| 祈愿记录 | 增量或全量刷新记录，查看卡池统计，导入和导出 UIGF 档案 |
| 实时便笺 | 查看树脂、每日委托、洞天宝钱和探索派遣进度，设置树脂与委托提醒 |

### 游戏安装与区服转换

全新安装时选择空目录，更新或转换前先退出游戏。客户端从官方分发源获取清单，复用校验通过的本地文件和数据块。转换所需的完整文件保存在应用缓存目录，下次转换时会核对清单、清理过期或损坏的缓存，只补齐目标区服需要的资源。

### 角色与图片

在「我的角色」选择账号，点击「刷新角色数据」获取米游社或 HoYoLAB 战绩。每个 UID 的角色数据独立保存在本机，刷新失败时保留上一次成功的快照。旧版快照缺少立绘时，重新刷新即可获取接口提供的图片地址。

客户端通过[资源索引](resources/resource-index.json)查找角色头像和武器图标，按需从米哈游的图片服务下载并缓存。要替换内置索引，可将完整的 `resource-index.json` 放在 `%APPDATA%\com.snaphutao.rust\` 下。角色立绘使用战绩返回的独立地址。

## 在 Windows 上运行

准备 Git、Node.js 22 LTS（含 npm）、Rust stable（MSVC 工具链）和 WebView2 运行时。安装 Visual Studio Build Tools 时，选择“使用 C++ 的桌面开发”工作负载并包含 Windows SDK。

主程序通过 `../download-api` 引用独立的 [Rust 下载库](https://github.com/XY303/downloader)。在同一父目录打开 PowerShell，按以下步骤获取公开源码和本次验证过的下载库版本。

```powershell
git clone https://github.com/XY303/downloader.git download-api
git -C download-api checkout --detach 0ab555382054a6f1409dc9f8889ab0031af0257f
git clone https://github.com/XY303/SnapHutaoRust-public.git SnapHutaoRust
Set-Location SnapHutaoRust
npm ci --prefix front
cargo install tauri-cli --version "^2" --locked
cargo tauri dev
```

Tauri 会启动 Vite 并打开桌面窗口。若前端启动失败，请检查 5173 端口是否已被占用。若 Cargo 提示找不到 `download-api`，请确认 `SnapHutaoRust` 和 `download-api` 两个目录同级，且各自包含 `Cargo.toml`。

### WebView2 调试

以普通用户运行 `cargo tauri dev` 时，主窗口开放本机 CDP 端口 `127.0.0.1:9222`。
打开 [调试目标列表](http://127.0.0.1:9222/json/list)，或将 `http://127.0.0.1:9222` 用作
Playwright 的 `connectOverCDP` 地址。

管理员模式默认关闭 CDP。需要调试提权功能时，将开关传给应用。已有启动提权配置可以保留，确认 UAC 后开关会随重启传入。

```powershell
cargo tauri dev -- -- --allow-elevated-cdp
```

调试口仅监听本机，且没有身份验证。开启前请确认本机运行的进程可信。管理员调试与普通调试使用独立的 WebView2 数据目录，且共用 9222 端口，请一次只运行一个调试实例。常规 Cargo 构建和发布版不会启用此开关。

## 测试与构建

在主程序仓库根目录运行以下命令。

```powershell
npm run build --prefix front
node --test "front/src/**/*.test.mjs"
cargo test --locked
cargo tauri build --no-bundle
```

在 RustRover 或终端里直接使用 Cargo 构建 Release 时，保留默认特性，并先执行 `npm run build --prefix front`，再执行 `cargo build --locked --release`。带 `--no-default-features` 的 CDP 配置仅用于开发，复制到 Release 配置会导致编译失败。

默认可执行文件位于 `target/release/snap-hutao-rust.exe`。[Tauri 配置](tauri.conf.json)已关闭安装包生成。

## 源码与致谢

- [Vue 页面](front/src/views)和[公共组件](front/src/components)负责界面与交互。
- [前端 API](front/src/api)连接 [Rust 业务模块](src/backend/features)，服务注册与命令约定见[后端开发指南](docs/BACKEND.md)。
- 本项目的部分代码参考了 [Snap Hutao 原项目存档](https://github.com/DGP-Studio/SnapHutaoArchive) 和 [Snap Hutao Remastered](https://github.com/SnapHutaoRemasteringProject/Snap.Hutao.Remastered) 的实现。感谢原作者、重制项目维护者及社区贡献者。
