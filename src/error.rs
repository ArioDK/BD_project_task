use axum::{Json, http::StatusCode, response::IntoResponse};
use serde_json::json;

#[derive(Debug)]
pub enum AppError {
    // строка не найдена по ключу
    NotFound(String),
    // неверные входные данные
    Validation(Vec<(String, String)>),
    // нарушена уникальность
    Unique(String),
    // на строку ссылаются строки из других таблиц, нельзя удалить
    HasRelations(String),
    // всё остальное
    Db(String),
}

impl IntoResponse for AppError {
    fn into_response(self) -> axum::response::Response {
        let (status, body) = match self {
            AppError::NotFound(msg) => (StatusCode::NOT_FOUND, json!({ "error": msg })),
            AppError::Validation(errors) => {
                let list: Vec<_> = errors
                    .into_iter()
                    .map(|(field, message)| json!({ "field": field, "message": message }))
                    .collect();
                (StatusCode::BAD_REQUEST, serde_json::Value::Array(list))
            }
            AppError::Unique(msg) => (StatusCode::CONFLICT, json!({ "error": msg })),
            AppError::HasRelations(msg) => (StatusCode::CONFLICT, json!({ "error": msg })),
            AppError::Db(msg) => {
                eprintln!("database error: {msg}");
                (
                    StatusCode::INTERNAL_SERVER_ERROR,
                    json!({ "error": "Internal server error" }),
                )
            }
        };
        (status, Json(body)).into_response()
    }
}

impl From<tokio_postgres::Error> for AppError {
    fn from(e: tokio_postgres::Error) -> Self {
        match e.code().map(|c| c.code()) {
            Some("23505") => AppError::Unique("Name must be unique".into()),
            Some("23503") => AppError::HasRelations("Object has relation objects".into()),
            _ => AppError::Db(e.to_string()),
        }
    }
}
