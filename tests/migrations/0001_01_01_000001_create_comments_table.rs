use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("comments", |table| {
            table.id();
            table.big_integer("post_id");
            table.string("body");
        })
        .await?;

    tx.schema()
        .create("notes", |table| {
            table.id();
            table.string("body");
        })
        .await
}
