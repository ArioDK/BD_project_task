use axum::Json;
use axum::extract::{Query, State};
use deadpool_postgres::Pool;
use tokio_postgres::types::ToSql;

use crate::error::AppError;
use crate::models::{Student, StudentSearch};
use crate::students::SELECT;

type Params = Vec<Box<dyn ToSql + Send + Sync>>;

const ORDER_COLUMNS: &[(&str, &str)] = &[
    ("student_id", "s.student_id"),
    ("last_name", "s.last_name"),
    ("first_name", "s.first_name"),
    ("middle_name", "s.middle_name"),
    ("birth_date", "s.birth_date"),
    ("class_id", "s.class_id"),
    ("class", "c.number, c.letter"),
];

fn bind(params: &mut Params, value: impl ToSql + Send + Sync + 'static) -> String {
    params.push(Box::new(value));
    format!("${}", params.len())
}

fn ilike(params: &mut Params, column: &str, text: &str) -> String {
    format!(
        "{column} ILIKE '%' || {} || '%'",
        bind(params, text.to_string())
    )
}

fn text(value: &Option<String>) -> Option<String> {
    let value = value.as_deref()?.trim();
    (!value.is_empty()).then(|| value.to_string())
}

fn int_value(
    value: &Option<String>,
    field: &str,
    errors: &mut Vec<(String, String)>,
) -> Option<i32> {
    match text(value) {
        None => None,
        Some(value) => match value.parse::<i32>() {
            Ok(number) if number >= 0 => Some(number),
            _ => {
                errors.push((field.into(), "Must be a non-negative integer".into()));
                None
            }
        },
    }
}

fn int_list(value: &Option<String>, field: &str, errors: &mut Vec<(String, String)>) -> Vec<i32> {
    match text(value) {
        None => Vec::new(),
        Some(value) => value
            .split(',')
            .filter_map(|part| match part.trim().parse::<i32>() {
                Ok(number) => Some(number),
                Err(_) => {
                    errors.push((field.into(), "Must be integers".into()));
                    None
                }
            })
            .collect(),
    }
}

fn range(value: &Option<String>) -> (Option<String>, Option<String>) {
    match text(value) {
        None => (None, None),
        Some(value) => {
            let mut parts = value.split(',').map(str::trim);
            let first = parts.next().filter(|p| !p.is_empty()).map(str::to_string);
            let second = parts.next().filter(|p| !p.is_empty()).map(str::to_string);
            (first, second)
        }
    }
}

// GET /api/students/search - поиск студентов по любым полям
pub async fn search(
    Query(q): Query<StudentSearch>,
    State(pool): State<Pool>,
) -> Result<Json<Vec<Student>>, AppError> {
    let mut errors: Vec<(String, String)> = Vec::new();
    let class_ids = int_list(&q.class_id, "class_id", &mut errors);
    let norm_ids = int_list(&q.norm_id, "norm_id", &mut errors);

    // по умолчанию 5 результатов и без смещения
    let limit = int_value(&q.limit, "limit", &mut errors).unwrap_or(5);
    let offset = int_value(&q.offset, "offset", &mut errors).unwrap_or(0);
    let grade = int_value(&q.grade, "grade", &mut errors);
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }

    let mut params: Params = Vec::new();
    let mut conds: Vec<String> = Vec::new();

    for (column, value) in [
        ("s.last_name", &q.last_name),
        ("s.first_name", &q.first_name),
        ("s.middle_name", &q.middle_name),
    ] {
        if let Some(value) = text(value) {
            conds.push(ilike(&mut params, column, &value));
        }
    }

    let (from, to) = range(&q.birth_date);
    for bound in [&from, &to].into_iter().flatten() {
        if chrono::NaiveDate::parse_from_str(bound, "%Y-%m-%d").is_err() {
            errors.push((
                "birth_date".into(),
                "Must be dates in format YYYY-MM-DD".into(),
            ));
        }
    }
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }
    if let Some(from) = from {
        conds.push(format!(
            "s.birth_date >= {}::text::date",
            bind(&mut params, from)
        ));
    }
    if let Some(to) = to {
        conds.push(format!(
            "s.birth_date <= {}::text::date",
            bind(&mut params, to)
        ));
    }

    let mut class_conds: Vec<String> = Vec::new();
    if !class_ids.is_empty() {
        let placeholders: Vec<String> = class_ids.iter().map(|id| bind(&mut params, *id)).collect();
        class_conds.push(format!("s.class_id IN ({})", placeholders.join(", ")));
    }
    if let Some(value) = text(&q.class_title) {
        class_conds.push(ilike(&mut params, "c.number::text || c.letter", &value));
    }
    if !class_conds.is_empty() {
        conds.push(format!("({})", class_conds.join(" OR ")));
    }

    let mut norm_conds: Vec<String> = Vec::new();
    if !norm_ids.is_empty() {
        let placeholders: Vec<String> = norm_ids.iter().map(|id| bind(&mut params, *id)).collect();
        norm_conds.push(format!("sn.norm_id IN ({})", placeholders.join(", ")));
    }
    if let Some(value) = text(&q.norm_name) {
        norm_conds.push(ilike(&mut params, "n.name", &value));
    }

    let (min, max) = range(&q.result);
    let min = int_value(&min, "result", &mut errors);
    let max = int_value(&max, "result", &mut errors);
    if !errors.is_empty() {
        return Err(AppError::Validation(errors));
    }
    if let Some(min) = min {
        norm_conds.push(format!("sn.result >= {}", bind(&mut params, min)));
    }
    if let Some(max) = max {
        norm_conds.push(format!("sn.result <= {}", bind(&mut params, max)));
    }
    if let Some(grade) = grade {
        if !(2..=5).contains(&grade) {
            errors.push(("grade".into(), "Must be between 2 and 5".into()));
            return Err(AppError::Validation(errors));
        }
        norm_conds.push(format!(
            "calc_grade(n.direction, n.threshold_3, n.threshold_4, n.threshold_5, sn.result) = {}",
            bind(&mut params, grade)
        ));
    }
    if !norm_conds.is_empty() {
        conds.push(format!(
            "EXISTS (SELECT 1 FROM student_normatives sn
                     JOIN normatives n ON n.norm_id = sn.norm_id
                     WHERE sn.student_id = s.student_id AND {})",
            norm_conds.join(" AND ")
        ));
    }

    let mut order: Vec<String> = Vec::new();
    for part in text(&q.order).unwrap_or_default().split(',') {
        let mut words = part.trim().split_whitespace();
        let column = match words.next() {
            Some(name) => ORDER_COLUMNS
                .iter()
                .find(|(param, _)| *param == name)
                .map(|(_, column)| *column),
            None => continue,
        };
        let Some(column) = column else { continue };
        let direction = if words.next() == Some("desc") {
            "DESC"
        } else {
            "ASC"
        };
        order.push(format!("{column} {direction}"));
    }
    if order.is_empty() {
        order.push("s.student_id ASC".into());
    }

    order.push("s.student_id ASC".into());

    let limit_ph = bind(&mut params, limit);
    let offset_ph = bind(&mut params, offset);

    let mut sql = format!("{SELECT}");
    if !conds.is_empty() {
        sql.push_str(" WHERE ");
        sql.push_str(&conds.join(" AND "));
    }
    
    sql.push_str(&format!(
        " ORDER BY {} LIMIT {limit_ph}::int4 OFFSET {offset_ph}::int4",
        order.join(", ")
    ));

    let conn = pool.get().await.map_err(|e| AppError::Db(e.to_string()))?;
    
    let args: Vec<&(dyn ToSql + Sync)> = params
        .iter()
        .map(|p| p.as_ref() as &(dyn ToSql + Sync))
        .collect();
    let rows = conn.query(&sql, &args).await?;
    Ok(Json(rows.into_iter().map(Student::from).collect()))
}
