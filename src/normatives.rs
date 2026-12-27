use axum::extract::{Path, State};
use axum::{Json, http::StatusCode};
use deadpool_postgres::Pool;

use crate::error::{AppError, check_body};
use crate::models::{Normative, NormativeInput, NormativePatch};

// GET /api/normatives - все нормативы
pub async fn list(State(pool): State<Pool>) -> Result<Json<Vec<Normative>>, AppError> {
    let conn = pool.get().await.map_err(|e| AppError::Db(e.to_string()))?;
    let rows = conn
        .query("SELECT * FROM normatives ORDER BY norm_id", &[])
        .await?;
    Ok(Json(rows.into_iter().map(Normative::from).collect()))
}

// GET /api/normatives/{id} - один норматив
pub async fn get(
    State(pool): State<Pool>,
    Path(norm_id): Path<i32>,
) -> Result<Json<Normative>, AppError> {
    let conn = pool.get().await.map_err(|e| AppError::Db(e.to_string()))?;
    let row = conn
        .query_opt("SELECT * FROM normatives WHERE norm_id = $1", &[&norm_id])
        .await?;
    match row {
        Some(row) => Ok(Json(row.into())),
        None => Err(AppError::NotFound("Normative not found".into())),
    }
}

// проверка входных данных
fn validate(
    name: &str,
    unit: &str,
    t3: i32,
    t4: i32,
    t5: i32,
    direction: &str,
) -> Vec<(String, String)> {
    let mut errors = Vec::new();
    if name.trim().is_empty() {
        errors.push(("name".into(), "Must be NOT NULL".into()));
    }
    if unit.trim().is_empty() {
        errors.push(("unit".into(), "Must be NOT NULL".into()));
    }

    match direction {
        "asc" if !(t3 <= t4 && t4 <= t5) => {
            errors.push(("thresholds".into(), "For asc thresholds must grow".into()));
        }
        "desc" if !(t3 >= t4 && t4 >= t5) => {
            errors.push((
                "thresholds".into(),
                "For desc thresholds must decrease".into(),
            ));
        }
        "asc" | "desc" => {}
        _ => errors.push(("direction".into(), "Must be asc or desc".into())),
    }
    errors
}

// POST /api/normatives - создать норматив
pub async fn create(
    State(pool): State<Pool>,
    body: Result<Json<NormativeInput>, axum::extract::rejection::JsonRejection>,
) -> Result<(StatusCode, Json<Normative>), AppError> {
    let input = check_body(body)?;
    let errors = validate(
        &input.name,
        &input.unit,
        input.threshold_3,
        input.threshold_4,
        input.threshold_5,
        &input.direction,
    );
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }

    let conn = pool.get().await.map_err(|e| AppError::Db(e.to_string()))?;
    let row = conn
        .query_one(
            "INSERT INTO normatives (name, unit, threshold_3, threshold_4, threshold_5, direction)
             VALUES ($1, $2, $3, $4, $5, $6)
             RETURNING *",
            &[
                &input.name.trim(),
                &input.unit.trim(),
                &input.threshold_3,
                &input.threshold_4,
                &input.threshold_5,
                &input.direction,
            ],
        )
        .await?;
    Ok((StatusCode::CREATED, Json(row.into())))
}

// PUT /api/normatives/{id} - обновить норматив
pub async fn update(
    State(pool): State<Pool>,
    Path(norm_id): Path<i32>,
    body: Result<Json<NormativePatch>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<Normative>, AppError> {
    let patch = check_body(body)?;
    let conn = pool.get().await.map_err(|e| AppError::Db(e.to_string()))?;
    let old: Normative = match conn
        .query_opt("SELECT * FROM normatives WHERE norm_id = $1", &[&norm_id])
        .await?
    {
        Some(row) => row.into(),
        None => return Err(AppError::NotFound("Normative not found".into())),
    };

    // неприсланые поля берём из старой строки
    let name = patch.name.unwrap_or(old.name);
    let unit = patch.unit.unwrap_or(old.unit);
    let t3 = patch.threshold_3.unwrap_or(old.threshold_3);
    let t4 = patch.threshold_4.unwrap_or(old.threshold_4);
    let t5 = patch.threshold_5.unwrap_or(old.threshold_5);
    let direction = patch.direction.unwrap_or(old.direction);

    let errors = validate(&name, &unit, t3, t4, t5, &direction);
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }

    let row = conn
        .query_one(
            "UPDATE normatives
             SET name = $2, unit = $3, threshold_3 = $4, threshold_4 = $5, threshold_5 = $6, direction = $7
             WHERE norm_id = $1
             RETURNING *",
            &[&norm_id, &name.trim(), &unit.trim(), &t3, &t4, &t5, &direction],
        )
        .await?;
    Ok(Json(row.into()))
}

// DELETE /api/normatives/{id} - удалить норматив
pub async fn delete(
    State(pool): State<Pool>,
    Path(norm_id): Path<i32>,
) -> Result<Json<serde_json::Value>, AppError> {
    let conn = pool.get().await.map_err(|e| AppError::Db(e.to_string()))?;
    let deleted = conn
        .execute("DELETE FROM normatives WHERE norm_id = $1", &[&norm_id])
        .await?;
    match deleted {
        0 => Err(AppError::NotFound("Normative not found".into())),
        _ => Ok(Json(serde_json::json!({ "deleted_rows": deleted }))),
    }
}
