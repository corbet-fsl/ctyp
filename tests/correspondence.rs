//! The letter rules without the Typst engine. This test target builds with every feature set that
//! has `correspondence`, the engine-free one included:
//! `cargo test --no-default-features --features correspondence --test correspondence`.
//!
//! Every conformance vector of `tests/correspondence/vectors` and `tests/correspondence/ctyp_vectors`
//! is replayed through `ctyp::correspondence`.

#[allow(clippy::too_many_lines)]
#[path = "correspondence/conformance.rs"]
mod conformance;
#[path = "correspondence/runner.rs"]
mod runner;
#[path = "correspondence/vectors.rs"]
mod vectors;

use ctyp::Paper;
use ctyp::correspondence;

#[test]
fn conformance_vectors() {
    let ran = runner::run_all();
    assert!(ran >= 100, "only {ran} vectors ran");
}

#[test]
fn letter_rules_and_paper_need_no_engine() {
    assert_eq!(correspondence::normalize_locale_id("de_CH"), "de-ch");
    assert_ne!(correspondence::salutation("de-ch", "Muster"), "");
    assert_ne!(correspondence::closing("en-us", None), "");
    assert_eq!(Paper::for_locale("en-US"), Paper::UsLetter);
    assert_eq!(Paper::for_locale("de-CH"), Paper::A4);
}
