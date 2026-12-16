pub mod account;
mod migration;
pub mod transfer;

use sea_orm::{Database, DatabaseConnection, DbErr};
use sea_orm_migration::prelude::MigratorTrait;

pub async fn connect(url: &str) -> Result<DatabaseConnection, DbErr> {
    let db = Database::connect(url).await?;
    migration::Migrator::up(&db, None).await?;
    Ok(db)
}
