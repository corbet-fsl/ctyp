//! The letter rules through `ctyp` alone. This test target builds with every feature set that has
//! `correspondence`, the engine-free one included:
//! `cargo test --no-default-features --features correspondence --test correspondence`.
//!
//! Every cletter conformance vector is replayed through `ctyp::correspondence` (the vectors and
//! runner ship in cletter's `conformance` feature; nothing is copied here).

use ctyp::Paper;
use ctyp::correspondence;

#[test]
fn conformance_vectors() {
    let ran = correspondence::conformance::run_all();
    assert!(ran >= 100, "only {ran} vectors ran");
}

#[test]
fn letter_rules_and_paper_need_no_engine() {
    assert_eq!(correspondence::normalize_locale_id("de_CH"), "de-ch");
    assert_ne!(correspondence::salutation("de-ch", "Muster"), "");
    assert_ne!(correspondence::closing("en-us", None), "");
    assert_eq!(Paper::for_locale("en-US"), Paper::UsLetter);
    assert_eq!(Paper::for_locale("de-CH"), Paper::A4);
    assert_eq!(ctyp::CLETTER_VERSION, correspondence::typst::VERSION);
}
