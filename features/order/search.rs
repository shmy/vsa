use axum::extract::State;
use http::extract::valid_query::ValidQuery;
use http::response::json_response::{JsonResponse, JsonResponseType};
use postgresql::PgPool;
use sea_query::extension::postgres::PgExpr;
use sea_query::{Expr, Order, PostgresQueryBuilder, Query};
use sea_query_postgres::PostgresBinder;
use serde::{Deserialize, Serialize};
use serde_with::{NoneAsEmptyString, serde_as};
use shared_kernel::query::cursor_page::finalize_cursor_page;
use shared_kernel::query::paging_query::CursorPagingQuery;
use shared_kernel::query::paging_result::CursorPagingResult;
use shared_kernel::value_object::{amount::Amount, id::ID};
use tokio_postgres_utils::FromRow;
use utoipa::{IntoParams, ToSchema};
use validify::Validify;

const TABLE_NAME: &str = "orders";

#[serde_as]
#[derive(Debug, Deserialize, Validify, IntoParams)]
#[into_params(parameter_in = Query)]
pub(crate) struct SearchOrderQuery {
    #[serde(flatten)]
    #[param(inline)]
    pub paging: CursorPagingQuery,
    /// 搜索关键词（匹配订单 id 文本）
    #[param(example = "test")]
    #[serde_as(as = "NoneAsEmptyString")]
    #[serde(default)]
    pub q: Option<String>,
}

#[derive(Serialize, FromRow, ToSchema)]
pub(crate) struct SearchOrderItem {
    pub id: ID,
    #[column(rename = "amount_cents")]
    pub amount: Amount,
}

#[utoipa::path(
    get,
    path = "/api/v1/orders",
    operation_id = "order_search",
    tag = "order",
    params(SearchOrderQuery),
    responses((status = 200, body = JsonResponse<CursorPagingResult<SearchOrderItem>>)),
    security(("bearerAuth" = []))
)]
#[tracing::instrument]
pub(crate) async fn handler(
    State(pg): State<PgPool>,
    ValidQuery(query): ValidQuery<SearchOrderQuery>,
) -> JsonResponseType<CursorPagingResult<SearchOrderItem>> {
    let response = execute(&pg, query).await?;
    JsonResponse::ok(response)
}

#[tracing::instrument]
async fn execute(
    pg: &PgPool,
    query: SearchOrderQuery,
) -> rootcause::Result<CursorPagingResult<SearchOrderItem>> {
    let SearchOrderQuery { paging, q } = query;
    let q = q.filter(|s| !s.is_empty());
    let input_next_cursor = paging.next_cursor();
    let page_limit = paging.limit();
    let fetch_limit = page_limit + 1;

    let (sql, values) = {
        Query::select()
            .from(TABLE_NAME)
            .column("id")
            .column("amount_cents")
            .and_where_option(q.map(|q| Expr::col("id").cast_as("text").ilike(format!("%{q}%"))))
            .and_where_option(input_next_cursor.map(|next_cursor| Expr::col("id").lt(next_cursor)))
            .order_by("id", Order::Desc)
            .limit(fetch_limit)
            .build_postgres(PostgresQueryBuilder)
    };

    let conn = pg.get().await?;
    let rows = conn.query(sql.as_str(), &values.as_params()).await?;
    let items: Vec<SearchOrderItem> = rows.iter().map(SearchOrderItem::from).collect();

    Ok(finalize_cursor_page(items, page_limit, |item| item.id))
}
