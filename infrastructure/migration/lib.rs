use postgresql::PgPool;
use refinery::embed_migrations;
use rootcause::Result;

embed_migrations!("./versions");

pub async fn run_migrations(pool: &PgPool) -> Result<()> {
    let mut client = pool.dedicated_connection().await?;
    migrations::runner()
        .set_migration_table_name("_migrations")
        .run_async(&mut client)
        .await?;
    Ok(())
}
