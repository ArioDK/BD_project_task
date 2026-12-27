mod db;

#[tokio::main]
async fn main() {
    // подгружаем .env, если он есть
    dotenvy::dotenv().ok();

    let pool = match db::create_pool() {
        Ok(pool) => pool,
        Err(e) => {
            eprintln!("Can`t establish connection to database: {e}");
            return;
        }
    };

    // накатываем миграции при каждом запуске, применённые пропускаются
    if let Err(e) = db::migrate(&pool).await {
        eprintln!("Migrations failed: {e}");
        return;
    }
    println!("Database is ready");
}
