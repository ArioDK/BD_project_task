use serde::{Deserialize, Serialize};
use tokio_postgres::Row;

#[derive(Serialize)]
pub struct Normative {
    pub norm_id: i32,
    pub name: String,
    pub unit: String,
    pub threshold_3: i32,
    pub threshold_4: i32,
    pub threshold_5: i32,
    pub direction: String,
}

impl From<Row> for Normative {
    fn from(row: Row) -> Self {
        Normative {
            norm_id: row.get("norm_id"),
            name: row.get("name"),
            unit: row.get("unit"),
            threshold_3: row.get("threshold_3"),
            threshold_4: row.get("threshold_4"),
            threshold_5: row.get("threshold_5"),
            direction: row.get("direction"),
        }
    }
}

#[derive(Deserialize)]
pub struct NormativeInput {
    pub name: String,
    pub unit: String,
    pub threshold_3: i32,
    pub threshold_4: i32,
    pub threshold_5: i32,
    pub direction: String,
}

#[derive(Deserialize)]
pub struct NormativePatch {
    pub name: Option<String>,
    pub unit: Option<String>,
    pub threshold_3: Option<i32>,
    pub threshold_4: Option<i32>,
    pub threshold_5: Option<i32>,
    pub direction: Option<String>,
}

#[derive(Serialize)]
pub struct Class {
    pub class_id: i32,
    pub number: i32,
    pub letter: String,
}

impl From<Row> for Class {
    fn from(row: Row) -> Self {
        Class {
            class_id: row.get("class_id"),
            number: row.get("number"),
            letter: row.get("letter"),
        }
    }
}

#[derive(Serialize)]
pub struct Student {
    pub student_id: i32,
    pub last_name: String,
    pub first_name: String,
    pub middle_name: Option<String>,
    pub birth_date: String,
    pub class: Class,
}

impl From<Row> for Student {
    fn from(row: Row) -> Self {
        Student {
            student_id: row.get("student_id"),
            last_name: row.get("last_name"),
            first_name: row.get("first_name"),
            middle_name: row.get("middle_name"),
            // дату из базы берём уже текстом, в формате YYYY-MM-DD
            birth_date: row.get("birth_date"),
            class: Class::from(row),
        }
    }
}

#[derive(Deserialize)]
pub struct StudentInput {
    pub last_name: String,
    pub first_name: String,
    pub middle_name: Option<String>,
    pub birth_date: String,
    pub class_id: i32,
}

#[derive(Deserialize)]
pub struct StudentPatch {
    pub last_name: Option<String>,
    pub first_name: Option<String>,
    pub middle_name: Option<String>,
    pub birth_date: Option<String>,
    pub class_id: Option<i32>,
}
