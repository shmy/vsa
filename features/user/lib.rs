use app_state::AppState;
use utoipa_axum::{router::OpenApiRouter, routes};

pub(crate) mod create;
pub(crate) mod delete;
pub(crate) mod get;
pub(crate) mod login;
pub(crate) mod logout;
pub(crate) mod refresh;
pub(crate) mod search;
pub(crate) mod token_service;
pub(crate) mod update;

pub fn routing() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(search::handler, create::handler))
        .routes(routes!(get::handler, delete::handler, update::handler))
        .routes(routes!(logout::handler))
}

pub fn public_routing() -> OpenApiRouter<AppState> {
    OpenApiRouter::new()
        .routes(routes!(login::handler))
        .routes(routes!(refresh::handler))
}

#[cfg(test)]
pub(crate) mod tests {
    use std::ops::Deref as _;

    use postgresql::PgPool;

    pub async fn insert_test_user(
        pg: &PgPool,
        account: &str,
    ) -> shared_kernel::value_object::id::ID {
        let id = shared_kernel::value_object::id::ID::try_new().unwrap();
        let password =
            user_kernel::value_object::hashed_password::HashedPassword::try_new("test1234")
                .unwrap();
        let conn = pg.get().await.unwrap();
        conn.execute(
            "INSERT INTO users (id, account, password) VALUES ($1, $2, $3)",
            &[&i64::from(id), &account, &password.deref().to_string()],
        )
        .await
        .unwrap();
        id
    }
}
