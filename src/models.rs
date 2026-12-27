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
