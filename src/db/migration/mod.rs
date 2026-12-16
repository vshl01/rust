mod m20261216_073246_create_accounts;
mod m20261216_141516_create_transfers;
use sea_orm_migration::prelude::*;

pub struct Migrator;

#[async_trait::async_trait]
impl MigratorTrait for Migrator {
    fn migrations() -> Vec<Box<dyn MigrationTrait>> {
        vec![
            Box::new(m20261216_073246_create_accounts::Migration),
            Box::new(m20261216_141516_create_transfers::Migration),
        ]
    }
}
