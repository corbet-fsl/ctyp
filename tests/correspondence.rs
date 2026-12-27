//! The letter rules without the Typst engine. This test target builds with every feature set that
//! has `correspondence`, the engine-free one included:
//! `cargo test --no-default-features --features correspondence --test correspondence`.

use ctyp::Paper;
use ctyp::correspondence;

#[test]
fn reexport_and_paper_need_no_engine() {
    assert_eq!(correspondence::normalize_locale_id("de_CH"), "de-ch");
    assert_eq!(
        correspondence::resolve_locale(Some("de"), Some("Zürich")),
        "de-ch"
    );
    assert_eq!(
        correspondence::salutation("de-ch", "Frau Dr. Müller"),
        "Sehr geehrte Frau Dr. Müller"
    );
    assert_eq!(correspondence::closing("de-ch", None), "Freundliche Grüsse");
    assert_ne!(
        correspondence::opening("de-ch", Some("Frau Dr. Müller"), None),
        ""
    );
    assert_ne!(correspondence::subject("de-ch", Some("Engineer"), None), "");
    assert!(correspondence::long_date("de-ch", 2026, 12, 27).is_some());
    assert_eq!(Paper::for_locale("en-US"), Paper::UsLetter);
    assert_eq!(Paper::for_locale("de-CH"), Paper::A4);
}

#[test]
fn registered_typst_package_is_cletter_0_6_0() {
    let spec = correspondence::typst::spec();
    assert_eq!(spec, "@preview/cletter:0.6.0");
    let packages = correspondence::typst::packages();
    assert_eq!(packages.len(), 4);
    assert_eq!(packages[0].spec, spec);
}
