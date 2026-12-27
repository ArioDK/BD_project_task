use deadpool_postgres::{Manager, ManagerConfig, Pool, RecyclingMethod};
use tokio_postgres::NoTls;

const MIGRATIONS: &[(&str, &str)] = &[
    (
        "0001_classes.sql",
        include_str!("../migrations/0001_classes.sql"),
    ),
    (
        "0002_student.sql",
        include_str!("../migrations/0002_student.sql"),
    ),
    (
        "0003_normatives.sql",
        include_str!("../migrations/0003_normatives.sql"),
    ),
    (
        "0004_student_normatives.sql",
        include_str!("../migrations/0004_student_normatives.sql"),
    ),
    ("0006_seed.sql", include_str!("../migrations/0006_seed.sql")),
    (
        "0007_grade_function.sql",
        include_str!("../migrations/0007_grade_function.sql"),
    ),
];

// DSN берём из переменной окружения DATABASE_URL
pub fn create_pool() -> Result<Pool, Box<dyn std::error::Error>> {
    let dsn = std::env::var("DATABASE_URL").expect("DATABASE_URL is not set");
    let config = dsn.parse::<tokio_postgres::Config>()?;

    let mgr_config = ManagerConfig {
        recycling_method: RecyclingMethod::Fast,
    };
    let mgr = Manager::from_config(config, NoTls, mgr_config);
    Ok(Pool::builder(mgr).build()?)
}

// применяет по порядку только те миграции, которых ещё нет в schema_migrations
pub async fn migrate(pool: &Pool) -> Result<(), tokio_postgres::Error> {
    let mut conn = pool.get().await.expect("can`t get connection from pool");

    conn.batch_execute(
        "
        CREATE TABLE IF NOT EXISTS schema_migrations (
            name TEXT PRIMARY KEY,
            applied_at TIMESTAMP NOT NULL DEFAULT CURRENT_TIMESTAMP
        );",
    )
    .await?;

    let applied: Vec<String> = conn
        .query("SELECT name FROM schema_migrations", &[])
        .await?
        .iter()
        .map(|row| row.get(0))
        .collect();

    for (name, sql) in MIGRATIONS {
        if applied.contains(&name.to_string()) {
            continue;
        }
        // одна миграция применяется целиком или не применяется вообще
        let tx = conn.transaction().await?;
        tx.batch_execute(sql).await?;
        tx.execute("INSERT INTO schema_migrations (name) VALUES ($1)", &[&name])
            .await?;
        tx.commit().await?;
        println!("applied: {name}");
    }

    Ok(())
}
