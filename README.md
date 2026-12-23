# Snap Hutao Rust · 胡桃工具箱

面向 Windows 的《原神》桌面工具。使用 Rust 和 GPUI 构建，支持管理游戏安装、查看角色面板、同步祈愿记录和跟踪实时便笺。

**当前版本为 0.0.1-Alpha。** 反馈中心、角色图鉴、武器图鉴和怪物图鉴仍在开发中。

## 主要功能

| 页面 | 功能 |
| --- | --- |
| 主页与账号 | 切换游戏账号、查看公告和签到奖励，可开启启动时多账号自动签到 |
| 启动游戏 | 定位游戏目录、配置启动选项，在官服、B 服和国际服之间转换 |
| 游戏下载 | 选择语音包，执行全新安装、差异更新或下一版本预下载 |
| 我的角色 | 按账号刷新角色，搜索和筛选角色，查看属性、武器、天赋、命座与圣遗物评分。战绩提供立绘时在角色面板展示 |
| 祈愿记录 | 增量或全量刷新记录，查看卡池统计，导入和导出 UIGF 档案 |
| 实时便笺 | 查看树脂、每日委托、洞天宝钱和探索派遣进度，设置树脂与委托提醒 |

### 游戏安装与区服转换

全新安装时选择空目录，更新或转换前先退出游戏。客户端从官方分发源获取清单，复用校验通过的本地文件和数据块。转换所需的完整文件保存在应用缓存目录，下次转换时会核对清单、清理过期或损坏的缓存，只补齐目标区服需要的资源。

### 角色与图片

在「我的角色」选择账号，点击「刷新角色数据」获取米游社或 HoYoLAB 战绩。每个 UID 的角色数据独立保存在本机，刷新失败时保留上一次成功的快照。旧版快照缺少立绘时，重新刷新即可获取接口提供的图片地址。

客户端通过[资源索引](resources/resource-index.json)查找角色头像和武器图标，按需从米哈游的图片服务下载并缓存。要替换内置索引，可将完整的 `resource-index.json` 放在 `%APPDATA%\com.snaphutao.rust\` 下。角色立绘使用战绩返回的独立地址。

## 在 Windows 上运行

需要 Rust stable、Visual Studio Build Tools 的“使用 C++ 的桌面开发”工作负载和 Windows SDK。请安装 x64 MSVC 工具链。GPUI 使用 Direct3D 11，视频背景通过 Media Foundation 解码。未安装 VP9 解码器时使用静态背景。

仓库通过 ../download-api 引用[独立下载库](https://github.com/XY303/downloader)，请保持两个目录同级。下载库的基准提交为 0ab555382054a6f1409dc9f8889ab0031af0257f。

在仓库根目录打开 PowerShell 运行以下命令。

```powershell
./tools/native.ps1 run --locked
./tools/native.ps1 test --locked
./tools/native.ps1 build --release --locked
```

脚本会自动查找 PATH 中的 fxc.exe，命令结束后恢复原环境。若 Windows SDK 安装在自定义目录，请确保 fxc.exe 和 rc.exe 位于 PATH 中。标准 SDK 安装也可以直接执行 cargo run --locked。桌面程序位于 [target/release/snap-hutao-rust.exe](target/release/snap-hutao-rust.exe)。程序直接包含界面和本地图片资源，无需启动网页服务。

调试构建可选用 `./tools/native.ps1 run --features debug-cli` 运行分屏控制台。使用 help 查看命令，清除祈愿档案的调试命令会先将匹配档案导出到数据目录的 backups 下。

### 数据与界面

- 继续使用 `%APPDATA%\com.snaphutao.rust\userdata.db` 和同一目录下的 config.json。原浏览器 localStorage 中的外观偏好不会自动迁移，原生界面将新偏好保存为 gpui.json。
- 祈愿导出为 UIGF v4.0，支持导入 v3 和 v4。导出时请使用新的 JSON 文件名，已存在的文件不会被覆盖。
- 悬停展开侧栏，点击标题栏左侧按钮可固定。主页左下可切换背景、暂停动态背景和自定义卡片。「设置 → 暂停动态背景」开关与主页按钮共享同一偏好，重启后仍然生效。触屏可在可滚动页面和列表上垂直滑动。动态模式下，主页显示清晰视频，其他页面显示实时模糊视频。窗口失焦或最小化后，视频继续播放。
- 账号验证需要网页时将打开系统默认浏览器。登录需在三分钟内完成，部分第三方平台可能限制本地回调。不要向别人分享验证码或凭据。
- 设置中的自动检查更新、UIGF 版本和网络域名模式保留了原版偏好控件，目前不会改变实际的更新、导出格式和网络路由。图鉴沿用原版示例条目。

## 源码与致谢

- [原生界面](src/ui)包含各个页面、共享控件和动效。[迁移验收记录](docs/GPUI-MIGRATION.md)说明如何使用隔离档案测试。
- [Rust 业务模块](src/backend/features)由 GPUI 直接调用，服务和任务约定见[后端开发指南](docs/BACKEND.md)。
- 本项目的部分代码参考了 [Snap Hutao 原项目存档](https://github.com/DGP-Studio/SnapHutaoArchive) 和 [Snap Hutao Remastered](https://github.com/SnapHutaoRemasteringProject/Snap.Hutao.Remastered) 的实现。感谢原作者、重制项目维护者及社区贡献者。
