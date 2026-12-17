//! The letter rules for JavaScript: a small WebAssembly boundary without the Typst engine.
//!
//! This module only builds with the feature `wasm_correspondence`, which is meant to be the only
//! feature of its build (no engine, no fonts): a second, small WebAssembly artefact beside the
//! engine's. The release tool does not build it yet, and `js/ctyp` does not wrap it yet; both are
//! described in ARCHITECTURE.md. Every function takes and returns strings
//! (or lists of strings), so JavaScript crosses one plain boundary; structured results travel as
//! JSON text and the wrapper parses them. The function names are the camelCase names the letter
//! rules have in JavaScript.

use wasm_bindgen::prelude::*;

use crate::Paper;
use crate::correspondence as rules;

fn pairs_json(pairs: &[[String; 2]]) -> String {
    serde_json::to_string(pairs).expect("string pairs serialize")
}

/// `normalizeLocaleId(input)`.
#[wasm_bindgen(js_name = normalizeLocaleId)]
#[must_use]
pub fn normalize_locale_id(input: &str) -> String {
    rules::normalize_locale_id(input)
}

/// `normalizeLanguage(input)`: the lowercase code, or nothing.
#[wasm_bindgen(js_name = normalizeLanguage)]
#[must_use]
pub fn normalize_language(input: &str) -> Option<String> {
    rules::normalize_language(input)
}

/// `countryFromLocation(location)`: the uppercase country code, or nothing.
#[wasm_bindgen(js_name = countryFromLocation)]
#[must_use]
pub fn country_from_location(location: &str) -> Option<String> {
    rules::country_from_location(location).map(str::to_owned)
}

/// `resolveLocale(language?, location?)`.
#[wasm_bindgen(js_name = resolveLocale)]
#[must_use]
#[allow(clippy::needless_pass_by_value)]
pub fn resolve_locale(language: Option<String>, location: Option<String>) -> String {
    rules::resolve_locale(language.as_deref(), location.as_deref())
}

/// `resolveDocumentLocale(language?, location?, region?, defaultLocale?)` as JSON text:
/// `{"locale", "date_locale", "region"}`, the last two `null` when unknown.
#[wasm_bindgen(js_name = resolveDocumentLocaleJson)]
#[must_use]
#[allow(clippy::needless_pass_by_value)]
pub fn resolve_document_locale_json(
    language: Option<String>,
    location: Option<String>,
    region: Option<String>,
    default_locale: Option<String>,
) -> String {
    let document = rules::resolve_document_locale(
        language.as_deref(),
        location.as_deref(),
        region.as_deref(),
        default_locale.as_deref(),
    );
    serde_json::json!({
        "locale": document.locale,
        "date_locale": document.date_locale,
        "region": document.region,
    })
    .to_string()
}

/// `opening(locale, name?, override?)`.
#[wasm_bindgen(js_name = opening)]
#[must_use]
#[allow(clippy::needless_pass_by_value)]
pub fn opening(locale: &str, name: Option<String>, override_opening: Option<String>) -> String {
    rules::opening(locale, name.as_deref(), override_opening.as_deref())
}

/// `subject(locale, title?, prefixOverride?)`.
#[wasm_bindgen(js_name = subject)]
#[must_use]
#[allow(clippy::needless_pass_by_value)]
pub fn subject(locale: &str, title: Option<String>, prefix_override: Option<String>) -> String {
    rules::subject(locale, title.as_deref(), prefix_override.as_deref())
}

/// `salutation(locale, name)`.
#[wasm_bindgen(js_name = salutation)]
#[must_use]
pub fn salutation(locale: &str, name: &str) -> String {
    rules::salutation(locale, name)
}

/// `closing(locale, override?)`.
#[wasm_bindgen(js_name = closing)]
#[must_use]
#[allow(clippy::needless_pass_by_value)]
pub fn closing(locale: &str, override_closing: Option<String>) -> String {
    rules::closing(locale, override_closing.as_deref()).to_owned()
}

/// `availableLocales()`.
#[wasm_bindgen(js_name = availableLocales)]
#[must_use]
pub fn available_locales() -> Vec<String> {
    rules::available_locales()
        .into_iter()
        .map(str::to_owned)
        .collect()
}

/// `orthographyReplacements(locale)` as JSON text: a list of `[source, replacement]` pairs.
#[wasm_bindgen(js_name = orthographyReplacementsJson)]
#[must_use]
pub fn orthography_replacements_json(locale: &str) -> String {
    pairs_json(rules::orthography_replacements(locale))
}

/// `orthographyIssues(locale, text)` as JSON text: a list of `[source, replacement]` pairs.
#[wasm_bindgen(js_name = orthographyIssuesJson)]
#[must_use]
pub fn orthography_issues_json(locale: &str, text: &str) -> String {
    let pairs: Vec<[String; 2]> = rules::orthography_issues(locale, text)
        .into_iter()
        .cloned()
        .collect();
    pairs_json(&pairs)
}

/// `applyOrtho(locale, text)`.
#[wasm_bindgen(js_name = applyOrtho)]
#[must_use]
pub fn apply_ortho(locale: &str, text: &str) -> String {
    rules::apply_ortho(locale, text)
}

/// `warnings(location, locale, name)`.
#[wasm_bindgen(js_name = warnings)]
#[must_use]
pub fn warnings(location: &str, locale: &str, name: &str) -> Vec<String> {
    rules::warnings(location, locale, name)
}

/// `salutationSupported(locale)`.
#[wasm_bindgen(js_name = salutationSupported)]
#[must_use]
pub fn salutation_supported(locale: &str) -> bool {
    rules::salutation_supported(locale)
}

/// `salutationHonorific(locale, name)`.
#[wasm_bindgen(js_name = salutationHonorific)]
#[must_use]
pub fn salutation_honorific(locale: &str, name: &str) -> String {
    rules::salutation_honorific(locale, name).to_owned()
}

/// `salutationTitles(locale, name)`.
#[wasm_bindgen(js_name = salutationTitles)]
#[must_use]
pub fn salutation_titles(locale: &str, name: &str) -> Vec<String> {
    rules::salutation_titles(locale, name)
        .into_iter()
        .map(str::to_owned)
        .collect()
}

/// `salutationSurname(locale, name)`.
#[wasm_bindgen(js_name = salutationSurname)]
#[must_use]
pub fn salutation_surname(locale: &str, name: &str) -> String {
    rules::salutation_surname(locale, name).to_owned()
}

/// `salutationLastName(name)`.
#[wasm_bindgen(js_name = salutationLastName)]
#[must_use]
pub fn salutation_last_name(name: &str) -> String {
    rules::salutation_last_name(name).to_owned()
}

/// `recipientSalutationWarning(location, name)`.
#[wasm_bindgen(js_name = recipientSalutationWarning)]
#[must_use]
pub fn recipient_salutation_warning(location: &str, name: &str) -> Option<String> {
    rules::recipient_salutation_warning(location, name)
}

/// `honorificWarning(location, locale, name)`.
#[wasm_bindgen(js_name = honorificWarning)]
#[must_use]
pub fn honorific_warning(location: &str, locale: &str, name: &str) -> Option<String> {
    rules::honorific_warning(location, locale, name)
}

/// `longDate(locale, year, month, day)`.
#[wasm_bindgen(js_name = longDate)]
#[must_use]
pub fn long_date(locale: &str, year: i32, month: u32, day: u32) -> Option<String> {
    rules::long_date(locale, year, month, day)
}

/// `mediumDate(locale, year, month, day)`.
#[wasm_bindgen(js_name = mediumDate)]
#[must_use]
pub fn medium_date(locale: &str, year: i32, month: u32, day: u32) -> Option<String> {
    rules::medium_date(locale, year, month, day)
}

/// `shortDate(locale, year, month, day)`.
#[wasm_bindgen(js_name = shortDate)]
#[must_use]
pub fn short_date(locale: &str, year: i32, month: u32, day: u32) -> Option<String> {
    rules::short_date(locale, year, month, day)
}

/// `monthYear(locale, year, month)`.
#[wasm_bindgen(js_name = monthYear)]
#[must_use]
pub fn month_year(locale: &str, year: i32, month: u32) -> Option<String> {
    rules::month_year(locale, year, month)
}

/// `isValidDate(year, month, day)`.
#[wasm_bindgen(js_name = isValidDate)]
#[must_use]
pub fn is_valid_date(year: i32, month: u32, day: u32) -> bool {
    rules::is_valid_date(year, month, day)
}

/// `paperForLocale(locale)`: the Typst paper name, `us-letter` or `a4`.
#[wasm_bindgen(js_name = paperForLocale)]
#[must_use]
pub fn paper_for_locale(locale: &str) -> String {
    Paper::for_locale(locale).typst_name().to_owned()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn structured_results_travel_as_json() {
        assert_eq!(
            resolve_document_locale_json(Some("en".into()), Some("Zürich, Zug".into()), None, None),
            r#"{"date_locale":"en-ch","locale":"en","region":"CH"}"#
        );
        assert_eq!(
            resolve_document_locale_json(None, None, None, None),
            r#"{"date_locale":null,"locale":"en","region":null}"#
        );
        assert_eq!(
            orthography_replacements_json("de-ch"),
            r#"[["ß","ss"],["ẞ","SS"]]"#
        );
        assert_eq!(orthography_replacements_json("en"), "[]");
        assert_eq!(
            orthography_issues_json("de-li", "Grüße GROẞ"),
            r#"[["ß","ss"],["ẞ","SS"]]"#
        );
        assert_eq!(orthography_issues_json("de-li", "Gruesse"), "[]");
    }

    #[test]
    fn optional_arguments_and_results_cross_as_options() {
        assert_eq!(closing("de-ch", None), "Freundliche Grüsse");
        assert_eq!(
            closing("de-ch", Some("Beste Grüsse".into())),
            "Beste Grüsse"
        );
        assert_eq!(
            opening("de-ch", None, None),
            rules::opening("de-ch", None, None)
        );
        assert_eq!(opening("en", Some("Ada".into()), Some("Hi".into())), "Hi");
        assert_eq!(subject("en", None, None), rules::subject("en", None, None));
        assert_eq!(normalize_language("DE_li").as_deref(), Some("de-li"));
        assert_eq!(normalize_language("xx"), None);
        assert_eq!(country_from_location("Zürich, Zug").as_deref(), Some("CH"));
        assert_eq!(country_from_location("nowhere"), None);
        assert_eq!(
            resolve_locale(Some("de".into()), Some("Zürich, Zug".into())),
            "de-ch"
        );
        assert_eq!(resolve_locale(None, None), "en");
    }

    #[test]
    fn dates_lists_and_paper_follow_the_rules() {
        assert_eq!(
            long_date("de-ch", 2026, 9, 7).as_deref(),
            Some("7. September 2026")
        );
        assert_eq!(long_date("de-ch", 2026, 13, 7), None);
        assert!(is_valid_date(2026, 9, 7));
        assert!(!is_valid_date(2026, 2, 30));
        assert_eq!(available_locales().len(), rules::available_locales().len());
        assert!(available_locales().iter().any(|locale| locale == "de-ch"));
        assert!(salutation_supported("de-ch"));
        assert!(!salutation_supported("xx"));
        assert_eq!(salutation_honorific("de-ch", "Frau Dr. Müller"), "Frau");
        assert_eq!(paper_for_locale("en-US"), "us-letter");
        assert_eq!(paper_for_locale("de-CH"), "a4");
    }
}
