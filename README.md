# Snap Hutao Rust · 胡桃工具箱

面向 Windows 的《原神》桌面工具，使用 Rust、Tauri 2 和 Vue 3 重写。你可以在同一个窗口启动游戏、整理祈愿记录，也可以在打开游戏前查看树脂和委托进度。

**当前版本为 0.0.1-Alpha。** 反馈中心、我的角色和各类图鉴仍在开发中。

## 服务使用与代码参考

本项目的部分代码参考了 [Snap Hutao（胡桃工具箱）原项目存档](https://github.com/DGP-Studio/SnapHutaoArchive) 和 [Snap Hutao Remastered](https://github.com/SnapHutaoRemasteringProject/Snap.Hutao.Remastered) 的实现。

祈愿记录功能使用 Snap Hutao Remastered 项目提供的静态资源服务加载角色和武器图标，并通过 [Snap.Metadata](https://github.com/SnapHutaoRemasteringProject/Snap.Metadata) 获取游戏元数据。

感谢 Snap Hutao 原作者、重制项目维护者及社区贡献者的工作。

## 主要功能

| 页面 | 可以做什么 |
| --- | --- |
| 启动游戏 | 定位游戏安装目录，配置启动选项并启动游戏 |
| 祈愿记录 | 查看历史记录，左键点击刷新按钮增量同步，右键点击全量刷新 |
| 实时便笺 | 查看原粹树脂、每日委托、洞天宝钱和探索派遣进度，设置树脂与委托提醒 |

## 在 Windows 上运行

准备好 Git、Node.js 22 LTS（含 npm）、Rust stable（MSVC 工具链）和 WebView2 运行时。安装 Visual Studio Build Tools 时，选择“使用 C++ 的桌面开发”工作负载并包含 Windows SDK。

在 PowerShell 中获取源码并安装依赖。已有源码时，直接在仓库根目录执行最后两条命令。

```powershell
git clone https://github.com/XY303/SnapHutaoRust.git
cd SnapHutaoRust
npm ci --prefix front
cargo install tauri-cli --version "^2" --locked
```

启动桌面应用：

```powershell
cargo tauri dev
```

Tauri 会自动启动 Vite，再编译并打开桌面窗口。如果前端启动失败，先检查本机的 5173 端口是否被占用。

## 构建应用

```powershell
cargo tauri build --no-bundle
```

默认输出为 `target/release/snap-hutao-rust.exe`。[Tauri 配置](tauri.conf.json)已关闭安装包生成。

## 从哪里开始读代码

- 修改界面时，从 [Vue 页面](front/src/views) 和 [公共组件](front/src/components) 入手。
- 排查数据请求时，从 [前端 API](front/src/api) 跟踪到 [Rust 业务模块](src/backend/features) 中对应的命令。
- 新增功能时，参阅[后端开发指南](docs/BACKEND.md)，了解服务注册、事件和错误处理。
