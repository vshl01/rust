use sea_orm_migration::prelude::*;

#[derive(DeriveMigrationName)]
pub struct Migration;

const FROM_INDEX: &str = "transfers_from_account_created_at";
const TO_INDEX: &str = "transfers_to_account_created_at";

/// Keeps "list the transfers of one account" fast when the table is big.
#[async_trait::async_trait]
impl MigrationTrait for Migration {
    async fn up(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        manager
            .create_index(
                Index::create()
                    .name(FROM_INDEX)
                    .table(Transfers::Table)
                    .col(Transfers::FromAccountId)
                    .col(Transfers::CreatedAt)
                    .to_owned(),
            )
            .await?;
        manager
            .create_index(
                Index::create()
                    .name(TO_INDEX)
                    .table(Transfers::Table)
                    .col(Transfers::ToAccountId)
                    .col(Transfers::CreatedAt)
                    .to_owned(),
            )
            .await
    }

    async fn down(&self, manager: &SchemaManager) -> Result<(), DbErr> {
        for name in [FROM_INDEX, TO_INDEX] {
            manager
                .drop_index(Index::drop().name(name).table(Transfers::Table).to_owned())
                .await?;
        }
        Ok(())
    }
}

#[derive(DeriveIden)]
enum Transfers {
    Table,
    FromAccountId,
    ToAccountId,
    CreatedAt,
}
