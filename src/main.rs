mod db;
mod error;
mod models;
mod normatives;
mod students;

use axum::Router;
use axum::routing::get;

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

    let app = Router::new()
        .route(
            "/api/normatives",
            get(normatives::list).post(normatives::create),
        )
        .route(
            "/api/normatives/{norm_id}",
            get(normatives::get)
                .put(normatives::update)
                .delete(normatives::delete),
        )
        .route("/api/students", get(students::list).post(students::create))
        .route(
            "/api/students/{student_id}",
            get(students::get)
                .put(students::update)
                .delete(students::delete),
        )
        .with_state(pool);

    let listener = tokio::net::TcpListener::bind("127.0.0.1:8000")
        .await
        .expect("port 8000 is busy");
    println!("Server started: http://127.0.0.1:8000");
    axum::serve(listener, app).await.unwrap();
}
