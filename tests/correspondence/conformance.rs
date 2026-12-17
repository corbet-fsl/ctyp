//! Conformance vectors: the executable contract every port of the letter rules runs.
//!
//! The vector files are `vectors/*.json` beside this file (see [`crate::vectors`]); each is a JSON
//! array of objects with `name`, `fn`, the inputs and `expected`.

use crate::vectors::vector_files;
use ctyp::correspondence::{
    apply_ortho, country_from_location, long_date, medium_date, month_year, normalize_language,
    normalize_locale_id, opening, orthography_issues, orthography_replacements,
    resolve_document_locale, resolve_locale, salutation, short_date, subject, warnings,
};

/// Run one vector against the letter rules.
///
/// # Panics
/// If the vector's result differs from `expected`, or `fn` is unknown.
#[allow(clippy::too_many_lines)]
pub fn run_vector(file: &str, vector: &serde_json::Value) {
    let name = vector["name"].as_str().unwrap_or("<unnamed>");
    let context = format!("{file} :: {name}");
    let actual: serde_json::Value = match vector["fn"].as_str().unwrap_or("") {
        "normalize_locale_id" => normalize_locale_id(vector["input"].as_str().unwrap_or("")).into(),
        "normalize_language" => normalize_language(vector["input"].as_str().unwrap_or("")).into(),
        "country_from_location" => {
            country_from_location(vector["input"].as_str().unwrap_or("")).into()
        }
        "orthography_replacements" => {
            serde_json::to_value(orthography_replacements(vector["locale"].as_str().unwrap()))
                .unwrap()
        }
        "orthography_issues" => serde_json::to_value(orthography_issues(
            vector["locale"].as_str().unwrap(),
            vector["text"].as_str().unwrap(),
        ))
        .unwrap(),
        "resolve_locale" => {
            let language = vector.get("language").and_then(serde_json::Value::as_str);
            let location = vector.get("location").and_then(serde_json::Value::as_str);
            serde_json::Value::String(resolve_locale(language, location))
        }
        "document_locale" => {
            let text = |key: &str| vector.get(key).and_then(serde_json::Value::as_str);
            let document = resolve_document_locale(
                text("language"),
                text("location"),
                text("region"),
                text("default_locale"),
            );
            serde_json::json!({
                "locale": document.locale,
                "date_locale": document.date_locale,
                "region": document.region,
            })
        }
        "opening" => {
            let locale = vector["locale"].as_str().expect("vector needs locale");
            let who = vector.get("person").and_then(serde_json::Value::as_str);
            let override_opening = vector.get("override").and_then(serde_json::Value::as_str);
            serde_json::Value::String(opening(locale, who, override_opening))
        }
        "subject" => {
            let locale = vector["locale"].as_str().expect("vector needs locale");
            let title = vector.get("title").and_then(serde_json::Value::as_str);
            let prefix = vector
                .get("prefix_override")
                .and_then(serde_json::Value::as_str);
            serde_json::Value::String(subject(locale, title, prefix))
        }
        "salutation" => {
            let locale = vector["locale"].as_str().expect("vector needs locale");
            let who = vector
                .get("person")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("");
            serde_json::Value::String(salutation(locale, who))
        }
        "apply_ortho" => {
            let locale = vector["locale"].as_str().expect("vector needs locale");
            let text = vector["text"].as_str().unwrap_or("");
            serde_json::Value::String(apply_ortho(locale, text))
        }
        "warnings" => {
            let location = vector["location"].as_str().expect("vector needs location");
            let locale = vector["locale"].as_str().expect("vector needs locale");
            let who = vector
                .get("person")
                .and_then(serde_json::Value::as_str)
                .unwrap_or("");
            serde_json::Value::Array(
                warnings(location, locale, who)
                    .iter()
                    .map(|warning| serde_json::Value::String(warning.clone()))
                    .collect(),
            )
        }
        "long_date" | "medium_date" | "short_date" => {
            let locale = vector["locale"].as_str().expect("vector needs locale");
            let year = i32::try_from(vector["year"].as_i64().expect("vector needs year"))
                .expect("vector year fits i32");
            let month = u32::try_from(vector["month"].as_u64().expect("vector needs month"))
                .expect("vector month fits u32");
            let day = u32::try_from(
                vector
                    .get("day")
                    .and_then(serde_json::Value::as_u64)
                    .unwrap_or(1),
            )
            .expect("vector day fits u32");
            match vector["fn"].as_str().unwrap_or("") {
                "long_date" => long_date(locale, year, month, day).into(),
                "medium_date" => medium_date(locale, year, month, day).into(),
                _ => short_date(locale, year, month, day).into(),
            }
        }
        "month_year" => {
            let locale = vector["locale"].as_str().expect("vector needs locale");
            let year = i32::try_from(vector["year"].as_i64().expect("vector needs year"))
                .expect("vector year fits i32");
            let month = u32::try_from(vector["month"].as_u64().expect("vector needs month"))
                .expect("vector month fits u32");
            month_year(locale, year, month).into()
        }
        other => panic!("{context}: unknown fn {other:?}"),
    };
    let expected = vector
        .get("expected")
        .cloned()
        .unwrap_or(serde_json::Value::Null);
    assert_eq!(actual, expected, "{context}");
}

/// Run every vector file; returns how many vectors ran.
///
/// # Panics
/// On the first failing vector.
pub fn run_all() -> usize {
    let mut count = 0;
    for (file, vectors) in vector_files() {
        for vector in &vectors {
            run_vector(&file, vector);
            count += 1;
        }
    }
    count
}
