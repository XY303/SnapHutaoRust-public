# Vue 到 GPUI 迁移交接

以 codex/gpui-migration 分支当前工作区的 Vue 实现为准。起点 3ff4b31 有未提交和未跟踪的用户文件，单独检出提交无法复现全部功能。保留这些文件，尤其是首页背景、视频、图标和角色数据变更。相邻目录 ../download-api 是本地 Cargo 依赖。

## 复查基线

在仓库根目录运行以下命令。准备阶段 22 项前端测试通过，生产构建和 Rust 类型检查通过。尚未测量内存或验证运行时交互。

    npm.cmd --prefix front test
    npm.cmd --prefix front run build
    cargo check --locked

## 实施顺序

- [ ] 记录 Vue 页面截图与交互，参照 front/src/App.vue、styles/tokens.css、router/index.js 和 components。记录相同尺寸、DPI、主题及数据下 Release 进程树的专用工作集、专用字节和 GPU 内存，覆盖启动、遍历页面、回到首页、托盘及恢复。
- [ ] 独立验证 GPUI 窗口、标题栏、中文输入、缩放、图片、视频背景及托盘恢复。保留 Vue 入口供对照。
- [ ] 优先验证 account/service.rs 和 app/service.rs 的 WebviewWindowBuilder 用途。逐项确认登录、验证码、回调与取消路径能脱离内嵌浏览器，再移除相应依赖。
- [ ] 从 src/backend/core 的 context、paths、events、tasks、error 抽离宿主接口。核对 features/mod.rs 注册表与 front/src/api/modules，准备时搜索到 73 处命令标注。保留数据库路径、事件顺序、任务取消和错误语义。
- [ ] 逐页对照迁移，覆盖加载、空数据、失败、重试和切换后状态。将 front/src 下的辅助函数测试用例迁移到 Rust。
- [ ] 验证十条路由及弹窗，复测资源占用，确认没有创建 WebView2 进程后清理旧入口和构建依赖。

## 路由验收

- [ ] / 首页
- [ ] /feedback 反馈
- [ ] /launch-game 游戏启动、下载和转换
- [ ] /gacha-log 祈愿记录
- [ ] /daily-note 实时便笺
- [ ] /avatar-property 角色属性
- [ ] /wiki-avatar 角色图鉴
- [ ] /wiki-weapon 武器图鉴
- [ ] /wiki-monster 怪物图鉴
- [ ] /settings 设置

## 持续运行

用户开启无限模式后，开始时及工作期间每 10 分钟读取 Codex 的 300 分钟窗口。用满后保存进度，按 resetsAt 休眠，醒来复查再继续。允许少量 credits 覆盖检查间隔，不主动兑换重置。每次暂停前更新本文件中的进度和下一步。
