use axum::Json;
use axum::extract::{Path, State};
use axum::http::StatusCode;
use deadpool_postgres::Pool;

use crate::error::{AppError, check_body};
use crate::models::{Class, ClassInput, ClassPatch};

// GET /api/classes - все классы
pub async fn list(State(pool): State<Pool>) -> Result<Json<Vec<Class>>, AppError> {
    let conn = pool.get().await.map_err(|e| AppError::Db(e.to_string()))?;
    let rows = conn
        .query("SELECT * FROM classes ORDER BY number, letter", &[])
        .await?;
    Ok(Json(rows.into_iter().map(Class::from).collect()))
}

// GET /api/classes/{id} - один класс
pub async fn get(
    State(pool): State<Pool>,
    Path(class_id): Path<i32>,
) -> Result<Json<Class>, AppError> {
    let conn = pool.get().await.map_err(|e| AppError::Db(e.to_string()))?;
    let row = conn
        .query_opt("SELECT * FROM classes WHERE class_id = $1", &[&class_id])
        .await?;
    match row {
        Some(row) => Ok(Json(row.into())),
        None => Err(AppError::NotFound("Class not found".into())),
    }
}

fn validate(number: i32, letter: &str) -> Vec<(String, String)> {
    let mut errors = Vec::new();
    let letter = letter.trim();
    if !(1..=11).contains(&number) {
        errors.push(("number".into(), "Must be between 1 and 11".into()));
    }
    if letter.chars().count() != 1 || !letter.chars().all(char::is_alphabetic) {
        errors.push(("letter".into(), "Must be a single letter".into()));
    }
    errors
}

// POST /api/classes - создать класс
pub async fn create(
    State(pool): State<Pool>,
    body: Result<Json<ClassInput>, axum::extract::rejection::JsonRejection>,
) -> Result<(StatusCode, Json<Class>), AppError> {
    let input = check_body(body)?;

    let errors = validate(input.number, &input.letter);
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }

    let conn = pool.get().await.map_err(|e| AppError::Db(e.to_string()))?;
    // повтор номера с буквой база не пустит (23505)
    let row = conn
        .query_one(
            "INSERT INTO classes (number, letter) VALUES ($1, $2) RETURNING *",
            &[&input.number, &input.letter.trim().to_uppercase()],
        )
        .await?;
    Ok((StatusCode::CREATED, Json(row.into())))
}

// PUT /api/classes/{id} - обновить класс
pub async fn update(
    State(pool): State<Pool>,
    Path(class_id): Path<i32>,
    body: Result<Json<ClassPatch>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<Class>, AppError> {
    let patch = check_body(body)?;
    let conn = pool.get().await.map_err(|e| AppError::Db(e.to_string()))?;

    let old: Class = match conn
        .query_opt("SELECT * FROM classes WHERE class_id = $1", &[&class_id])
        .await?
    {
        Some(row) => row.into(),
        None => return Err(AppError::NotFound("Class not found".into())),
    };

    // неприсланые поля берём из старой строки
    let number = patch.number.unwrap_or(old.number);
    let letter = patch.letter.unwrap_or(old.letter);

    let errors = validate(number, &letter);
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }

    let row = conn
        .query_one(
            "UPDATE classes SET number = $2, letter = $3 WHERE class_id = $1 RETURNING *",
            &[&class_id, &number, &letter.trim().to_uppercase()],
        )
        .await?;
    Ok(Json(row.into()))
}

// DELETE /api/classes/{id} - удалить класс
pub async fn delete(
    State(pool): State<Pool>,
    Path(class_id): Path<i32>,
) -> Result<Json<serde_json::Value>, AppError> {
    let conn = pool.get().await.map_err(|e| AppError::Db(e.to_string()))?;
    // если в классе есть ученики, база не даст удалить (23503)
    let deleted = conn
        .execute("DELETE FROM classes WHERE class_id = $1", &[&class_id])
        .await?;
    match deleted {
        0 => Err(AppError::NotFound("Class not found".into())),
        _ => Ok(Json(serde_json::json!({ "deleted_rows": deleted }))),
    }
}
