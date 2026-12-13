//! 后端内部使用的辅助宏。

/// 占位实现：返回 [`AppError::NotImplemented`](crate::backend::core::AppError::NotImplemented)。
///
/// 额外传入的参数只会被借用一次，用来消除"未使用变量"警告，
/// 这样 service 方法可以保留正式的参数名，填充时整行替换即可。
///
/// ```ignore
/// pub async fn refresh(&self, uid: String) -> AppResult<DailyNote> {
///     not_implemented!("daily_note::refresh", uid)
/// }
/// ```
macro_rules! not_implemented {
    ($name:literal $(, $arg:expr)* $(,)?) => {{
        $( let _ = &$arg; )*
        ::std::result::Result::Err($crate::backend::core::AppError::NotImplemented($name))
    }};
}

pub(crate) use not_implemented;
