use std::fmt;

use axum::response::{IntoResponse, Response};
use rootcause::Report;

#[derive(Debug, Clone)]
pub enum WebError {
    /// JSON 请求体语法错误、类型不匹配、或 DTO 校验失败（含自定义 Deserialize）。
    InvalidRequestBody(String),
    /// Path 参数无法反序列化到目标类型（如 `{id}` 与路径参数类型不匹配）。
    InvalidPathParams(String),
    /// Query 字符串无法反序列化到目标类型。
    InvalidQueryParams(String),
    /// 本地化 KEY
    L10n(String),
}

impl fmt::Display for WebError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            WebError::InvalidRequestBody(s) => write!(f, "{s}"),
            WebError::InvalidPathParams(s) => write!(f, "{s}"),
            WebError::InvalidQueryParams(s) => write!(f, "{s}"),
            WebError::L10n(s) => write!(f, "{s}"),
        }
    }
}

impl std::error::Error for WebError {}

impl IntoResponse for WebError {
    fn into_response(self) -> Response {
        let mut response = Response::default();
        response.extensions_mut().insert(self);
        response
    }
}

impl From<Report> for WebError {
    fn from(report: Report) -> Self {
        tracing::error!(error = %report, "Request failed");
        report_to_web_error(report)
    }
}

const L10N_PREFIX: &str = "l10n:";

fn report_to_web_error(report: Report) -> WebError {
    let msg = report.format_current_context().to_string();
    match msg.strip_prefix(L10N_PREFIX) {
        Some(key) => WebError::L10n(key.to_string()),
        None => WebError::L10n("internal_server_error".to_string()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[derive(Debug)]
    struct FakeL10nError;

    impl fmt::Display for FakeL10nError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "l10n:user_not_found")
        }
    }

    impl std::error::Error for FakeL10nError {}

    #[derive(Debug)]
    struct FakeInternalError;

    impl fmt::Display for FakeInternalError {
        fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            write!(f, "connection refused")
        }
    }

    impl std::error::Error for FakeInternalError {}

    #[test]
    fn test_report_with_l10n_prefix() {
        let report = Report::from(FakeL10nError);
        let web_err = report_to_web_error(report);
        assert!(matches!(web_err, WebError::L10n(key) if key == "user_not_found"));
    }

    #[test]
    fn test_report_without_l10n_prefix() {
        let report = Report::from(FakeInternalError);
        let web_err = report_to_web_error(report);
        assert!(matches!(web_err, WebError::L10n(key) if key == "internal_server_error"));
    }
}
