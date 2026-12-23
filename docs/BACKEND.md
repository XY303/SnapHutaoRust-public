# 后端开发指南

在 GPUI 主线程上创建窗口和控件，使用 Tokio 执行业务请求。UI 直接调用 Rust 服务，参数与返回值由编译器检查。

## 目录

| 位置 | 职责 |
| --- | --- |
| src/lib.rs | 解析档案路径、日志与启动权限，进入 Tokio 运行时 |
| src/backend/core/context.rs | 共享路径、配置、SQLite、HTTP、图片缓存、任务与事件发送端 |
| src/backend/features/mod.rs | 创建 Services，显式共享祈愿元数据索引 |
| src/backend/features/*/model.rs | 业务数据类型和持久化时的 serde 约定 |
| src/backend/features/*/service.rs | 业务逻辑与外部服务访问 |
| src/ui/mod.rs | 应用状态、请求生命周期、页面和弹层分派 |
| src/ui/widgets.rs、motion.rs | 控件、主题和动效 |
| src/ui/visual.rs | 仅限离线隔离档案的 GPUI 场景与交互测试 |

## 增加业务功能

1. 在对应业务目录添加类型与服务方法，返回 AppResult。保持现有数据库和配置中的字段名兼容。新模块在 features/mod.rs 的 Services 中注册。
2. 页面使用 Shell::job 提交请求，成功时在主线程更新状态，失败时默认显示错误。若需要专门的失败处理，使用 Shell::request。相同任务键在执行期间只允许一次请求。切换角色、档案或壁纸时，检查返回结果对应的 UID 或请求序号。
3. 文件解码和长时间同步计算放入 spawn_blocking 或专用工作线程。不要把 GPUI 实体和窗口传入后台。导入数据时使用事务，保留已有记录。不要把用户凭据、验证码和完整 URL 写进日志。
4. 下载等连续进度通过异步通道传给主线程，适合合并的高频进度只保留最新值。阶段增量事件按 ID 合并。仅在活动动画期间请求下一帧。
5. 添加独立单元测试或使用 tempfile 创建隔离目录。真实账号登录、修改游戏安装和执行外部程序不属于普通回归测试。

## 数据和资源

数据目录中的 userdata.db 保存账号、祈愿、实时便笺和角色详情。SQLite 使用 WAL，请使用在线备份接口或只读事务导出，避免仅复制运行中的主文件。祈愿独立测试见 [archives.rs](../tests/archives.rs)。

静态资源通过 RustEmbed 嵌入。动态资源复用 HTTP 客户端和磁盘缓存，图片按用途缩放并由 GPUI 管理。Windows 视频解码线程通过单帧通道提供图像，按页面生成清晰帧或低分辨率模糊帧，过渡期间同时生成两种帧。隐藏窗口时继续播放，保留最新帧，切换到静态模式后停止。主页和设置界面偏好保存在 gpui.json，应用配置保存在 config.json。

测试命令和场景清单见 [GPUI 迁移验收](GPUI-MIGRATION.md)。
