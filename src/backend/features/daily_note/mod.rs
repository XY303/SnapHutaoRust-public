//! 实时便笺：树脂、委托等实时便笺数据与提醒设置。
//!
//! - 前端路由：`/daily-note`
//! - C# 原版：`DailyNoteViewModel`

pub mod commands;
pub mod model;
mod fingerprint;
mod service;

pub use service::DailyNoteService;

pub(super) use service::{post_game_record, prepare_record_device, query_game_record};
