//! The letter rules as a Typst package give the answers of the Rust functions: every conformance
//! vector is asserted inside one Typst document compiled through [`ctyp::Typesetter`]. The Typst
//! code reads the same locale tables as the Rust functions (`src/correspondence/tables`), so this
//! proves that reading them through Typst's `json()` agrees with the Rust parsing, key order
//! included.

use std::collections::BTreeMap;
use std::fmt::Write as _;

use ctyp::Typesetter;
use serde_json::Value;

#[path = "correspondence/vectors.rs"]
mod vectors;

/// How a vector's keys become the arguments of the Typst function: a key read as a positional
/// argument, or `(label, key)` for a named one that is given only when the vector has the key.
enum Arg {
    Positional(&'static str),
    Named(&'static str, &'static str),
}

fn arguments(function: &str) -> Vec<Arg> {
    use Arg::{Named, Positional};
    match function {
        "salutation" => vec![Positional("locale"), Positional("person")],
        "closing" => vec![Positional("locale"), Named("override", "override")],
        "long_date" | "medium_date" | "short_date" => vec![
            Positional("locale"),
            Positional("year"),
            Positional("month"),
            Positional("day"),
        ],
        "month_year" => vec![
            Positional("locale"),
            Positional("year"),
            Positional("month"),
        ],
        "resolve_locale" => vec![Named("language", "language"), Named("location", "location")],
        "document_locale" => vec![
            Named("language", "language"),
            Named("location", "location"),
            Named("region", "region"),
            Named("default-locale", "default_locale"),
        ],
        "normalize_locale_id" | "normalize_language" | "country_from_location" => {
            vec![Positional("input")]
        }
        "opening" => vec![
            Positional("locale"),
            Named("name", "person"),
            Named("override", "override"),
        ],
        "subject" => vec![
            Positional("locale"),
            Named("title", "title"),
            Named("prefix-override", "prefix_override"),
        ],
        "apply_ortho" | "orthography_issues" => vec![Positional("locale"), Positional("text")],
        "orthography_replacements" => vec![Positional("locale")],
        "warnings" => vec![
            Positional("location"),
            Positional("locale"),
            Positional("person"),
        ],
        other => panic!("no Typst counterpart is known for the vector function {other:?}"),
    }
}

/// A JSON value as a Typst literal.
fn literal(value: &Value) -> String {
    match value {
        Value::Null => "none".to_owned(),
        Value::Bool(flag) => flag.to_string(),
        Value::Number(number) => number.to_string(),
        Value::String(text) => {
            let mut quoted = String::from("\"");
            for character in text.chars() {
                match character {
                    '\\' => quoted.push_str("\\\\"),
                    '"' => quoted.push_str("\\\""),
                    '\n' => quoted.push_str("\\n"),
                    '\r' => quoted.push_str("\\r"),
                    '\t' => quoted.push_str("\\t"),
                    control if u32::from(control) < 32 => {
                        write!(quoted, "\\u{{{:x}}}", u32::from(control)).unwrap();
                    }
                    other => quoted.push(other),
                }
            }
            quoted.push('"');
            quoted
        }
        Value::Array(items) => {
            let items: Vec<String> = items.iter().map(literal).collect();
            format!(
                "({}{})",
                items.join(", "),
                if items.is_empty() { "" } else { "," }
            )
        }
        Value::Object(entries) if entries.is_empty() => "(:)".to_owned(),
        Value::Object(entries) => {
            let entries: Vec<String> = entries
                .iter()
                .map(|(key, entry)| format!("{key}: {}", literal(entry)))
                .collect();
            format!("({})", entries.join(", "))
        }
    }
}

fn assertion(file: &str, vector: &Value) -> String {
    let function = vector["fn"].as_str().expect("vector names its function");
    let mut vector = vector.clone();
    // A salutation vector may name the recipient `input` (the family packages' vectors do).
    if function == "salutation" && vector.get("person").is_none() && vector.get("input").is_some() {
        vector["person"] = vector["input"].clone();
    }
    // The date vectors give the day only when it is not the first (the Rust runner's default).
    if function.ends_with("_date") && vector.get("day").is_none() {
        vector["day"] = Value::from(1);
    }
    let arguments: Vec<String> = arguments(function)
        .into_iter()
        .filter_map(|argument| match argument {
            Arg::Positional(key) => Some(literal(vector.get(key).unwrap_or(&Value::Null))),
            Arg::Named(label, key) => vector
                .get(key)
                .map(|value| format!("{label}: {}", literal(value))),
        })
        .collect();
    let context = format!(
        "{file} :: {}",
        vector["name"].as_str().unwrap_or("<unnamed>")
    );
    format!(
        "#assert.eq({}({}), {}, message: {})\n",
        function.replace('_', "-"),
        arguments.join(", "),
        literal(vector.get("expected").unwrap_or(&Value::Null)),
        literal(&Value::String(context)),
    )
}

#[test]
fn every_vector_holds_in_the_typst_package() {
    let mut source = ctyp::blocks::correspondence_module();
    source.push_str("#set text(font: \"Archivo\")\n");
    let mut count = 0;
    for (file, vectors) in vectors::vector_files() {
        for vector in &vectors {
            source.push_str(&assertion(&file, vector));
            count += 1;
        }
    }
    assert!(count >= 100, "only {count} vectors found");
    source.push_str("Conformance\n");
    let typesetter = Typesetter::builder().unwrap().build().unwrap();
    if let Err(error) = typesetter.compile_source(&source, BTreeMap::new()) {
        panic!("a vector fails in the Typst package: {error}");
    }
}
