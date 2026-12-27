// нужен для метода .source() у ошибок
use std::error::Error as _;

use axum::Json;
use axum::http::StatusCode;
use axum::response::IntoResponse;
use serde_json::json;

#[derive(Debug)]
pub enum AppError {
    // строка не найдена по ключу
    NotFound(String),
    // неверные входные данные: список пар "поле - сообщение"
    Validation(Vec<(String, String)>),
    // нарушена уникальность
    Unique(String),
    // на строку ссылаются строки из других таблиц, удалить нельзя
    HasRelations(String),
    // всё остальное от базы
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

// ошибки postgres раскладываем по кодам, чтобы ответить понятным сообщением
impl From<tokio_postgres::Error> for AppError {
    fn from(e: tokio_postgres::Error) -> Self {
        match e.code().map(|c| c.code()) {
            // 23505 - уникальность, смотрим какое именно ограничение сработало
            Some("23505") => {
                // имя ограничения спрятано в ошибке базы, она лежит внутри source
                let constraint = e
                    .source()
                    .and_then(|src| src.downcast_ref::<tokio_postgres::error::DbError>())
                    .and_then(|db| db.constraint());
                let msg = match constraint {
                    Some("normatives_name_key") => "Name must be unique",
                    Some("classes_number_letter_key") => "Class already exists",
                    Some("student_normatives_pkey") => {
                        "The normative is already passed by the student at this time"
                    }
                    _ => "Object must be unique",
                };
                AppError::Unique(msg.into())
            }
            // 23503 - внешний ключ, на строку кто-то ссылается
            Some("23503") => AppError::HasRelations("Object has relation objects".into()),
            _ => AppError::Db(e.to_string()),
        }
    }
}

// достаём JSON из тела запроса; битый JSON считаем ошибкой входных данных
pub fn check_body<T>(
    body: Result<Json<T>, axum::extract::rejection::JsonRejection>,
) -> Result<T, AppError> {
    body.map(|Json(value)| value)
        .map_err(|_| AppError::Validation(vec![("body".into(), "Invalid JSON body".into())]))
}
