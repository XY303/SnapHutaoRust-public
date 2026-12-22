//! 后台任务管理。
//!
//! 耗时操作（元数据同步、祈愿记录刷新、资源下载等）通过
//! [`TaskManager::spawn`] 放到后台执行，命令可以立即返回任务 ID。
//! 任务进度通过 [`names::TASK_UPDATED`](super::events::names::TASK_UPDATED)
//! 事件推送给前端的"后台任务"面板。
//!
//! ```ignore
//! let id = ctx.tasks().spawn("静态元数据同步", |reporter| async move {
//!     reporter.progress(10.0, Some("下载清单"));
//!     // ...
//!     Ok(())
//! });
//! ```

use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex};

use serde::Serialize;
use crate::backend::core::events::EventBus;

use super::AppResult;
use super::events::{self, names};

/// 保留的最近任务数量。
const MAX_HISTORY: usize = 20;

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize)]
#[serde(rename_all = "camelCase")]
pub enum TaskStatus {
    Running,
    Succeeded,
    Failed,
}

/// 推送给前端的任务快照。
#[derive(Debug, Clone, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct TaskSnapshot {
    pub id: u64,
    pub title: String,
    pub status: TaskStatus,
    /// 进度百分比，0–100。
    pub progress: f32,
    pub message: Option<String>,
}

struct Inner {
    app: EventBus,
    next_id: AtomicU64,
    tasks: Mutex<Vec<TaskSnapshot>>,
}

impl Inner {
    fn modify(&self, id: u64, f: impl FnOnce(&mut TaskSnapshot)) {
        let snapshot = {
            let Ok(mut tasks) = self.tasks.lock() else { return };
            let Some(task) = tasks.iter_mut().find(|t| t.id == id) else { return };
            f(task);
            task.clone()
        };
        events::emit(&self.app, names::TASK_UPDATED, snapshot);
    }
}

#[derive(Clone)]
pub struct TaskManager {
    inner: Arc<Inner>,
}

impl TaskManager {
    pub fn new(app: EventBus) -> Self {
        Self {
            inner: Arc::new(Inner {
                app,
                next_id: AtomicU64::new(1),
                tasks: Mutex::new(Vec::new()),
            }),
        }
    }

    /// 启动后台任务并返回任务 ID。任务返回 `Err` 时标记为失败并记录错误信息。
    pub fn spawn<F, Fut>(&self, title: impl Into<String>, job: F) -> u64
    where
        F: FnOnce(TaskReporter) -> Fut,
        Fut: Future<Output = AppResult<()>> + Send + 'static,
    {
        let id = self.inner.next_id.fetch_add(1, Ordering::Relaxed);
        let snapshot = TaskSnapshot {
            id,
            title: title.into(),
            status: TaskStatus::Running,
            progress: 0.0,
            message: None,
        };

        if let Ok(mut tasks) = self.inner.tasks.lock() {
            tasks.insert(0, snapshot.clone());
            tasks.truncate(MAX_HISTORY);
        }
        events::emit(&self.inner.app, names::TASK_UPDATED, snapshot);

        let inner = self.inner.clone();
        let future = job(TaskReporter { id, inner: inner.clone() });
        tokio::spawn(async move {
            let result = future.await;
            inner.modify(id, |task| match result {
                Ok(()) => {
                    task.status = TaskStatus::Succeeded;
                    task.progress = 100.0;
                }
                Err(err) => {
                    log::error!("后台任务「{}」失败：{err}", task.title);
                    task.status = TaskStatus::Failed;
                    task.message = Some(err.to_string());
                }
            });
        });

        id
    }

    /// 最近任务列表（新任务在前）。
    pub fn list(&self) -> Vec<TaskSnapshot> {
        self.inner.tasks.lock().map(|t| t.clone()).unwrap_or_default()
    }
}

/// 交给任务体的进度汇报句柄。
#[derive(Clone)]
pub struct TaskReporter {
    id: u64,
    inner: Arc<Inner>,
}

impl TaskReporter {
    pub fn id(&self) -> u64 {
        self.id
    }

    /// 更新进度（0–100）与可选的说明文字。
    pub fn progress(&self, percent: f32, message: Option<&str>) {
        self.inner.modify(self.id, |task| {
            task.progress = percent.clamp(0.0, 100.0);
            task.message = message.map(str::to_owned);
        });
    }
}
