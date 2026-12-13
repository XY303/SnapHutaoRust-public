# 后端开发指南

## 目录结构

```text
src/
├─ main.rs                 # 只调用 snap_hutao_lib::run()
├─ lib.rs                  # Tauri Builder：插件、setup、命令注册
└─ backend/
   ├─ mod.rs               # setup()：创建 CoreContext 并注册所有 service
   ├─ core/                # 基础设施，不含业务
   │  ├─ error.rs          # AppError / AppResult，序列化为 { code, message }
   │  ├─ context.rs        # CoreContext：paths / config / http / tasks 的统一入口
   │  ├─ config.rs         # AppConfig 定义与 ConfigStore（自动落盘）
   │  ├─ paths.rs          # 数据、缓存、日志、元数据目录约定
   │  ├─ http.rs           # 共享 reqwest 客户端（代理、超时、UA）
   │  ├─ events.rs         # 后端 → 前端事件名与 emit 封装
   │  ├─ tasks.rs          # 后台任务与进度汇报
   │  ├─ store.rs          # JSON 文件原子读写
   │  └─ macros.rs         # not_implemented! 占位宏
   └─ features/            # 业务模块，每个都是一个垂直切片
      ├─ mod.rs            # register()：注册 service；invoke_handler()：汇总命令
      └─ <feature>/
         ├─ mod.rs         # 模块说明、前端路由、对应的 C# ViewModel
         ├─ model.rs       # DTO（serde camelCase）
         ├─ service.rs     # 业务逻辑 ← 主要在这里填充
         └─ commands.rs    # #[tauri::command]，只做转发

front/src/api/
├─ core.js                 # invoke 封装、BackendError、错误码
├─ events.js               # 事件名常量与 onEvent
├─ index.js                # api 聚合入口
└─ modules/<feature>.js    # 每个命令对应一个函数
```

## 调用链

```mermaid
flowchart LR
  View["Vue 页面"] --> Api["api.gachaLog.refresh()"]
  Api --> Invoke["invoke('gacha_log_refresh')"]
  Invoke --> Cmd["commands.rs<br/>gacha_log_refresh"]
  Cmd --> Svc["service.rs<br/>GachaLogService::refresh"]
  Svc --> Ctx["CoreContext<br/>http / config / tasks / paths"]
  Svc -. "events::emit" .-> View
```

## 模块现状

| 模块 | 说明 | 状态 |
| --- | --- | --- |
| `app` | 应用信息、后台任务列表 | ✅ 参考实现 |
| `settings` | 配置读写、重建 HTTP 客户端、广播事件 | ✅ 参考实现 |
| `metadata` | 元数据状态；同步通过后台任务执行 | ⚠️ `sync_metadata` 待填充 |
| `home` `account` `passport` `feedback` `plugin` `launch_game` `gacha_log` `achievement` `daily_note` `avatar_property` `backpack` `cultivation` `spiral_abyss` `role_combat` `hard_challenge` `wiki` | 业务模块 | ⬜ 占位，返回 `NOT_IMPLEMENTED` |

## 填充一个占位方法

占位方法统一写成：

```rust
pub async fn refresh(&self, uid: String) -> AppResult<DailyNote> {
    not_implemented!("daily_note::refresh", uid)
}
```

整行替换为实际逻辑即可。通过 `self.ctx` 获取共享资源：

| 需求 | 用法 |
| --- | --- |
| 读写配置 | `self.ctx.config().get()` / `.update(\|c\| ...)` |
| 发起请求 | `self.ctx.http().client().get(url).send().await?` |
| 文件路径 | `self.ctx.paths().data_dir` 等 |
| 本地 JSON | `store::load_json_or_default(&path)?` / `store::save_json(&path, &v)?` |
| 后台任务 | `self.ctx.tasks().spawn("标题", \|reporter\| async move { ... })`，参考 `metadata/service.rs` |
| 通知前端 | `events::emit(self.ctx.app(), names::XXX, payload)` |
| 返回错误 | `Err(AppError::not_found("..."))`，远端业务错误用 `AppError::Api { code, message }` |

`reqwest`、`std::io`、`serde_json`、`tauri` 的错误都已实现 `From`，可以直接用 `?`。

## 新增命令

1. 在 `service.rs` 中添加方法。
2. 在 `commands.rs` 中添加 `#[tauri::command] pub async fn <feature>_<name>(...)`。命令名必须带模块前缀，避免和其他模块重名。
3. 在 `features/mod.rs` 的 `invoke_handler()` 中登记。
4. 在 `front/src/api/modules/<feature>.js` 中添加对应函数。

## 新增模块

1. 新建 `features/<name>/{mod.rs, model.rs, service.rs, commands.rs}`，可以照抄任意现有模块。
2. 在 `features/mod.rs` 中加入 `pub mod <name>;`，在 `register()` 中 `app.manage(...)`，在 `invoke_handler()` 中登记命令。
3. 新建 `front/src/api/modules/<name>.js`，并加入 `front/src/api/index.js`。
4. 模块需要新的共享资源（数据库、签名客户端等）时，加到 `CoreContext`。

## 前端使用

```js
import { api, BackendError, EVENTS, onEvent } from '../api/index.js';

try {
  const archives = await api.gachaLog.listArchives();
} catch (e) {
  if (e instanceof BackendError && (e.isNotImplemented || e.code === 'NOT_IN_TAURI')) {
    // 回退到演示数据
  }
}

const unlisten = await onEvent(EVENTS.TASK_UPDATED, (task) => { /* 更新后台任务面板 */ });
```

## 约定

- 参数与返回值通过 serde 序列化。Rust 字段用 snake_case，前端看到的是 camelCase；命令参数同样会自动转换（`archive_id` ↔ `archiveId`）。
- service 方法统一使用 `async`，耗时的同步 IO 可以用 `tauri::async_runtime::spawn_blocking`。
- 不要在 service 中 `unwrap()`，统一返回 `AppResult`。
- 数据较多的模块（祈愿、成就、养成）建议接入 SQLite（如 `rusqlite` 或 `sqlx`），连接放进 `CoreContext`，数据库文件路径已预留为 `paths().database_file`。
- 访问外网前需要确认 CSP 不影响：请求都在 Rust 端发起，因此前端 CSP 无需放开 `connect-src`。
