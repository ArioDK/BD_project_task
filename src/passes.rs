use std::collections::HashMap;

use axum::Json;
use axum::extract::{Path, Query, State};
use axum::http::StatusCode;
use chrono::NaiveDateTime;
use deadpool_postgres::Pool;

use crate::error::{AppError, check_body};
use crate::models::{Pass, PassInput, PassPatch};

// сдача с названием норматива и оценкой
const SELECT: &str = "
    SELECT sn.norm_id, n.name, n.unit, sn.pass_date::text AS pass_date, sn.result,
           calc_grade(n.direction, n.threshold_3, n.threshold_4, n.threshold_5, sn.result) AS grade
    FROM student_normatives sn
    JOIN normatives n ON n.norm_id = sn.norm_id";

async fn find(
    conn: &deadpool_postgres::Client,
    student_id: i32,
    norm_id: i32,
    pass_date: &str,
) -> Result<Option<Pass>, AppError> {
    let row = conn
        .query_opt(
            &format!("{SELECT} WHERE sn.student_id = $1 AND sn.norm_id = $2 AND sn.pass_date = $3::text::timestamp"),
            &[&student_id, &norm_id, &pass_date],
        )
        .await?;
    Ok(row.map(Pass::from))
}

fn pass_date_from(query: &HashMap<String, String>) -> Result<String, AppError> {
    let value = query
        .get("pass_date")
        .map(String::as_str)
        .unwrap_or("")
        .trim()
        .to_string();
    if NaiveDateTime::parse_from_str(&value, "%Y-%m-%d %H:%M:%S").is_err() {
        return Err(AppError::Validation(vec![(
            "pass_date".into(),
            "Must be datetime in format YYYY-MM-DD HH:MM:SS".into(),
        )]));
    }
    Ok(value)
}

// GET /api/students/{id}/normatives - все сдачи ученика
pub async fn list(
    Path(student_id): Path<i32>,
    State(pool): State<Pool>,
) -> Result<Json<Vec<Pass>>, AppError> {
    let conn = pool.get().await.map_err(|e| AppError::Db(e.to_string()))?;
    let rows = conn
        .query(
            &format!("{SELECT} WHERE sn.student_id = $1 ORDER BY sn.pass_date"),
            &[&student_id],
        )
        .await?;
    Ok(Json(rows.into_iter().map(Pass::from).collect()))
}

// GET /api/students/{id}/normatives/{norm_id}?pass_date=... - одна сдача
pub async fn list_one(
    Path((student_id, norm_id)): Path<(i32, i32)>,
    Query(query): Query<HashMap<String, String>>,
    State(pool): State<Pool>,
) -> Result<Json<Pass>, AppError> {
    let pass_date = pass_date_from(&query)?;
    let conn = pool.get().await.map_err(|e| AppError::Db(e.to_string()))?;
    match find(&conn, student_id, norm_id, &pass_date).await? {
        Some(pass) => Ok(Json(pass)),
        None => Err(AppError::NotFound("Result not found".into())),
    }
}

// POST /api/students/{id}/normatives - зафиксировать сдачу норматива
pub async fn create(
    Path(student_id): Path<i32>,
    State(pool): State<Pool>,
    body: Result<Json<PassInput>, axum::extract::rejection::JsonRejection>,
) -> Result<(StatusCode, Json<Pass>), AppError> {
    let input = check_body(body)?;
    let norm_id = input.norm_id;
    let conn = pool.get().await.map_err(|e| AppError::Db(e.to_string()))?;

    // обе ссылки должны существовать
    let student = conn
        .query_opt(
            "SELECT student_id FROM student WHERE student_id = $1",
            &[&student_id],
        )
        .await?;
    if student.is_none() {
        return Err(AppError::NotFound("Student not found".into()));
    }

    let mut errors = Vec::new();
    let norm = conn
        .query_opt(
            "SELECT norm_id FROM normatives WHERE norm_id = $1",
            &[&norm_id],
        )
        .await?;
    if norm.is_none() {
        errors.push(("norm_id".into(), "Normative doesn't exists".into()));
    }
    if NaiveDateTime::parse_from_str(input.pass_date.trim(), "%Y-%m-%d %H:%M:%S").is_err() {
        errors.push((
            "pass_date".into(),
            "Must be datetime in format YYYY-MM-DD HH:MM:SS".into(),
        ));
    }
    if input.result < 0 {
        errors.push(("result".into(), "Must be positive".into()));
    }
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }

    conn.execute(
        "INSERT INTO student_normatives (student_id, norm_id, pass_date, result)
         VALUES ($1, $2, $3::text::timestamp, $4)",
        &[
            &student_id,
            &norm_id,
            &input.pass_date.trim(),
            &input.result,
        ],
    )
    .await?;

    let pass = find(&conn, student_id, norm_id, input.pass_date.trim())
        .await?
        .expect("just inserted");
    Ok((StatusCode::CREATED, Json(pass)))
}

// PUT /api/students/{id}/normatives/{norm_id}?pass_date=... - исправить результат сдачи
pub async fn update(
    Path((student_id, norm_id)): Path<(i32, i32)>,
    Query(query): Query<HashMap<String, String>>,
    State(pool): State<Pool>,
    body: Result<Json<PassPatch>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<Pass>, AppError> {
    let patch = check_body(body)?;
    let pass_date = pass_date_from(&query)?;
    let conn = pool.get().await.map_err(|e| AppError::Db(e.to_string()))?;

    let old = find(&conn, student_id, norm_id, &pass_date)
        .await?
        .ok_or_else(|| AppError::NotFound("Result not found".into()))?;

    let result = patch.result.unwrap_or(old.result);
    if result < 0 {
        return Err(AppError::Validation(vec![(
            "result".into(),
            "Must be positive".into(),
        )]));
    }

    conn.execute(
        "UPDATE student_normatives SET result = $4
         WHERE student_id = $1 AND norm_id = $2 AND pass_date = $3::text::timestamp",
        &[&student_id, &norm_id, &pass_date, &result],
    )
    .await?;

    let pass = find(&conn, student_id, norm_id, &pass_date)
        .await?
        .expect("just updated");
    Ok(Json(pass))
}

// DELETE /api/students/{id}/normatives/{norm_id}?pass_date=... - удалить сдачу
pub async fn delete(
    Path((student_id, norm_id)): Path<(i32, i32)>,
    Query(query): Query<HashMap<String, String>>,
    State(pool): State<Pool>,
) -> Result<Json<serde_json::Value>, AppError> {
    let pass_date = pass_date_from(&query)?;
    let conn = pool.get().await.map_err(|e| AppError::Db(e.to_string()))?;
    let deleted = conn
        .execute(
            "DELETE FROM student_normatives
             WHERE student_id = $1 AND norm_id = $2 AND pass_date = $3::text::timestamp",
            &[&student_id, &norm_id, &pass_date],
        )
        .await?;
    match deleted {
        0 => Err(AppError::NotFound("Result not found".into())),
        _ => Ok(Json(serde_json::json!({ "deleted_rows": deleted }))),
    }
}
