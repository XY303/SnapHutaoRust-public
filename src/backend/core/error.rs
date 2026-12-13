//! 统一错误类型。
//!
//! 所有 service 与 command 都返回 [`AppResult`]。错误序列化给前端时固定为
//! `{ "code": "NOT_FOUND", "message": "..." }`，前端在 `front/src/api/core.js`
//! 中统一转换为 `BackendError`。

use serde::ser::{Serialize, SerializeStruct, Serializer};

/// 后端通用结果类型。
pub type AppResult<T> = Result<T, AppError>;

/// 后端错误。新增变体时同步补充 [`AppError::code`]。
#[derive(Debug, thiserror::Error)]
pub enum AppError {
    /// 功能尚未实现，参数为 `模块::方法` 形式的标识。
    #[error("功能尚未实现：{0}")]
    NotImplemented(&'static str),

    /// 调用方传入的参数不合法。
    #[error("参数无效：{0}")]
    InvalidArgument(String),

    /// 目标资源不存在。
    #[error("未找到：{0}")]
    NotFound(String),

    /// 账号未登录或凭据失效。
    #[error("未登录或登录状态已失效")]
    Unauthorized,

    /// 远端接口返回了业务错误码（例如米游社 `retcode != 0`）。
    #[error("远端接口返回错误（{code}）：{message}")]
    Api { code: i64, message: String },

    /// 网络请求失败。
    #[error("网络请求失败：{0}")]
    Http(#[from] reqwest::Error),

    /// HTTP 响应状态不符合要求。
    #[error("图像下载失败：HTTP {}", .0.as_u16())]
    HttpStatus(reqwest::StatusCode),

    /// 文件读写失败。
    #[error("文件读写失败：{0}")]
    Io(#[from] std::io::Error),

    /// JSON 解析或序列化失败。
    #[error("数据解析失败：{0}")]
    Json(#[from] serde_json::Error),

    /// SQLite 数据库错误。
    #[error("数据库操作失败：{0}")]
    Database(#[from] rusqlite::Error),

    /// Tauri 运行时错误。
    #[error("运行时错误：{0}")]
    Tauri(#[from] tauri::Error),

    /// 其他内部错误。
    #[error("{0}")]
    Internal(String),
}

impl AppError {
    /// 稳定的错误码，前端据此做分支处理，不要随意修改已有取值。
    pub fn code(&self) -> &'static str {
        match self {
            Self::NotImplemented(_) => "NOT_IMPLEMENTED",
            Self::InvalidArgument(_) => "INVALID_ARGUMENT",
            Self::NotFound(_) => "NOT_FOUND",
            Self::Unauthorized => "UNAUTHORIZED",
            Self::Api { .. } => "API_ERROR",
            Self::Http(_) | Self::HttpStatus(_) => "HTTP_ERROR",
            Self::Io(_) => "IO_ERROR",
            Self::Json(_) => "JSON_ERROR",
            Self::Database(_) => "DATABASE_ERROR",
            Self::Tauri(_) => "RUNTIME_ERROR",
            Self::Internal(_) => "INTERNAL_ERROR",
        }
    }

    pub fn invalid_argument(message: impl Into<String>) -> Self {
        Self::InvalidArgument(message.into())
    }

    pub fn not_found(message: impl Into<String>) -> Self {
        Self::NotFound(message.into())
    }

    pub fn internal(message: impl Into<String>) -> Self {
        Self::Internal(message.into())
    }
}

impl Serialize for AppError {
    fn serialize<S: Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
        let mut state = serializer.serialize_struct("AppError", 2)?;
        state.serialize_field("code", self.code())?;
        state.serialize_field("message", &self.to_string())?;
        state.end()
    }
}
