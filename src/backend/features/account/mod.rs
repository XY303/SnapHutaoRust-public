//! 账号：米游社账号（Cookie / SToken）与其下游戏角色的管理，其他模块通过它获取凭据。
//!
//! - C# 原版：`UserViewModel`

pub mod commands;
pub mod model;
mod service;

pub use service::{AccountService, build_cookie_for_bbs};
pub(crate) use service::percent_decode_preserve_plus;
