use axum::Json;
use serde::Serialize;
use shared_kernel::query::paging_result::PagingResult;
use utoipa::ToSchema;

use crate::error::WebError;

pub type JsonResponseType<T> = Result<Json<JsonResponse<T>>, WebError>;
pub type JsonResponsePagingType<T> = Result<Json<JsonResponse<PagingResult<T>>>, WebError>;
/// 仅用于 utoipa `responses` 宏中声明空 body 的 schema 类型（`body = JsonResponseEmpty`）。
/// **不是** handler 的返回类型，handler 应使用 [`JsonResponseType<()>`]。
pub type JsonResponseEmpty = JsonResponse<()>;

#[derive(Debug, Serialize, ToSchema)]
#[schema(bound = "T: ToSchema")]
pub struct JsonResponse<T = ()>
where
    T: Serialize + ToSchema,
{
    /// 状态码
    #[schema(example = 0)]
    status: u64,
    /// 消息
    #[schema(example = "ok")]
    msg: String,
    /// 数据
    #[serde(skip_serializing_if = "Option::is_none")]
    #[schema(nullable = true)]
    data: Option<T>,
}

impl<T> JsonResponse<T>
where
    T: Serialize + ToSchema,
{
    pub fn ok(data: T) -> JsonResponseType<T> {
        Ok(Json(JsonResponse {
            status: 0,
            msg: "ok".to_string(),
            data: Some(data),
        }))
    }

    pub fn err(code: u64, info: impl AsRef<str>) -> JsonResponseType<T> {
        Ok(Json(JsonResponse {
            status: code,
            msg: info.as_ref().to_string(),
            data: None,
        }))
    }
}
