use laravel::db::AnyTransaction;

pub async fn migrate(tx: &mut AnyTransaction<'_>) -> laravel::Result<()> {
    tx.schema()
        .create("posts", |table| {
            table.id();
            table.string("title");
            table.string("slug");
        })
        .await?;

    tx.schema()
        .create("people", |table| {
            table.id();
            table.string("name");
        })
        .await
}
