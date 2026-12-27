use axum::extract::{Path, State};
use axum::{Json, http::StatusCode};
use chrono::NaiveDate;
use deadpool_postgres::Pool;

use crate::error::{AppError, check_body};
use crate::models::{Student, StudentInput, StudentPatch};

pub const SELECT: &str = "
    SELECT s.student_id, s.last_name, s.first_name, s.middle_name, s.birth_date::text AS birth_date,
           c.class_id, c.number, c.letter
    FROM student s
    JOIN classes c ON c.class_id = s.class_id";

// GET /api/students - все студенты
pub async fn list(State(pool): State<Pool>) -> Result<Json<Vec<Student>>, AppError> {
    let conn = pool.get().await.map_err(|e| AppError::Db(e.to_string()))?;
    let rows = conn
        .query(&format!("{SELECT} ORDER BY s.student_id"), &[])
        .await?;
    Ok(Json(rows.into_iter().map(Student::from).collect()))
}

async fn find(conn: &deadpool_postgres::Client, id: i32) -> Result<Option<Student>, AppError> {
    let row = conn
        .query_opt(&format!("{SELECT} WHERE s.student_id = $1"), &[&id])
        .await?;
    Ok(row.map(Student::from))
}

// GET /api/students/{id} - один студент
pub async fn get(
    State(pool): State<Pool>,
    Path(student_id): Path<i32>,
) -> Result<Json<Student>, AppError> {
    let conn = pool.get().await.map_err(|e| AppError::Db(e.to_string()))?;
    match find(&conn, student_id).await? {
        Some(student) => Ok(Json(student)),
        None => Err(AppError::NotFound("Student not found".into())),
    }
}

fn validate(
    last_name: &str,
    first_name: &str,
    birth_date: &str,
    class_id: i32,
) -> Vec<(String, String)> {
    let mut errors = Vec::new();
    if last_name.trim().is_empty() {
        errors.push(("last_name".into(), "Must be NOT NULL".into()));
    }
    if first_name.trim().is_empty() {
        errors.push(("first_name".into(), "Must be NOT NULL".into()));
    }
    if NaiveDate::parse_from_str(birth_date.trim(), "%Y-%m-%d").is_err() {
        errors.push((
            "birth_date".into(),
            "Must be date in format YYYY-MM-DD".into(),
        ));
    }
    if class_id <= 0 {
        errors.push(("class_id".into(), "Must be positive".into()));
    }
    errors
}

// есть ли класс с таким ключом
async fn class_exists(conn: &deadpool_postgres::Client, class_id: i32) -> Result<bool, AppError> {
    let opt = conn
        .query_opt(
            "SELECT class_id FROM classes WHERE class_id = $1",
            &[&class_id],
        )
        .await?;
    Ok(opt.is_some())
}

// POST /api/students - создать студента
pub async fn create(
    State(pool): State<Pool>,
    body: Result<Json<StudentInput>, axum::extract::rejection::JsonRejection>,
) -> Result<(StatusCode, Json<Student>), AppError> {
    let input = check_body(body)?;
    let conn = pool.get().await.map_err(|e| AppError::Db(e.to_string()))?;

    let mut errors = validate(
        &input.last_name,
        &input.first_name,
        &input.birth_date,
        input.class_id,
    );
    // ссылка на справочник: класс должен существовать
    if input.class_id > 0 && !class_exists(&conn, input.class_id).await? {
        errors.push(("class_id".into(), "Class doesn't exists".into()));
    }
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }

    let row = conn
        .query_one(
            "INSERT INTO student (last_name, first_name, middle_name, birth_date, class_id)
             VALUES ($1, $2, $3, $4::text::date, $5)
             RETURNING student_id",
            &[
                &input.last_name.trim(),
                &input.first_name.trim(),
                &input.middle_name.as_deref(),
                &input.birth_date.trim(),
                &input.class_id,
            ],
        )
        .await?;

    let student = find(&conn, row.get("student_id"))
        .await?
        .expect("just inserted");
    Ok((StatusCode::CREATED, Json(student)))
}

// PUT /api/students/{id} - обновить студента
pub async fn update(
    State(pool): State<Pool>,
    Path(student_id): Path<i32>,
    body: Result<Json<StudentPatch>, axum::extract::rejection::JsonRejection>,
) -> Result<Json<Student>, AppError> {
    let patch = check_body(body)?;
    let conn = pool.get().await.map_err(|e| AppError::Db(e.to_string()))?;
    let old = match find(&conn, student_id).await? {
        Some(old) => old,
        None => return Err(AppError::NotFound("Student not found".into())),
    };

    // неприсланые поля берём из старой строки
    let last_name = patch.last_name.unwrap_or(old.last_name);
    let first_name = patch.first_name.unwrap_or(old.first_name);
    let middle_name = patch.middle_name.or(old.middle_name);
    let birth_date = patch.birth_date.unwrap_or(old.birth_date);
    let class_id = patch.class_id.unwrap_or(old.class.class_id);

    let mut errors = validate(&last_name, &first_name, &birth_date, class_id);
    if class_id > 0 && !class_exists(&conn, class_id).await? {
        errors.push(("class_id".into(), "Class doesn't exists".into()));
    }
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }

    conn.execute(
        "UPDATE student
         SET last_name = $2, first_name = $3, middle_name = $4, birth_date = $5::text::date, class_id = $6
         WHERE student_id = $1",
        &[
            &student_id,
            &last_name.trim(),
            &first_name.trim(),
            &middle_name.as_deref(),
            &birth_date.trim(),
            &class_id,
        ],
    )
    .await?;

    let student = find(&conn, student_id).await?.expect("just updated");
    Ok(Json(student))
}

// DELETE /api/students/{id} - удалить студента
pub async fn delete(
    State(pool): State<Pool>,
    Path(student_id): Path<i32>,
) -> Result<Json<serde_json::Value>, AppError> {
    let conn = pool.get().await.map_err(|e| AppError::Db(e.to_string()))?;
    // если студент сдавал нормативы, база не даст удалить (23503)
    let deleted = conn
        .execute("DELETE FROM student WHERE student_id = $1", &[&student_id])
        .await?;
    match deleted {
        0 => Err(AppError::NotFound("Student not found".into())),
        _ => Ok(Json(serde_json::json!({ "deleted_rows": deleted }))),
    }
}
