//! The typesetter is the one complete entry: whatever an application adds to a document engine
//! goes through its builder, and the result is the engine a hand-assembled builder would give.

use std::collections::BTreeMap;

use ctyp::fonts::Pack;
use ctyp::{CompileRequest, Engine, Error, Limits, Typesetter, blocks, fonts};

const ARCHIVO_DOCUMENT: &str = "#set text(font: \"Archivo\")\nHello";

fn compile_main(typesetter: &Typesetter, source: &str) -> ctyp::Result<ctyp::CompileOutput> {
    typesetter.compile_source(source, BTreeMap::new())
}

#[test]
fn the_archivo_pack_renders_like_an_engine_with_only_archivo() {
    let direct = Engine::builder().fonts(fonts::archivo()).build().unwrap();
    let typesetter = Typesetter::builder()
        .unwrap()
        .font_pack(Pack::Archivo)
        .build()
        .unwrap();
    let request = || CompileRequest::new("main.typ").source_file("main.typ", ARCHIVO_DOCUMENT);
    let a = direct.compile(request()).unwrap();
    let b = typesetter.compile(request()).unwrap();
    assert_eq!(
        direct.pdf(&a.document, 0).unwrap(),
        typesetter.pdf(&b.document).unwrap()
    );
    // The pack decides which faces exist: the document pack has families the Archivo pack lacks.
    let garamond = "#set text(font: \"EB Garamond\", fallback: false)\nHello";
    let Err(Error::Warnings { diagnostics, .. }) = compile_main(&typesetter, garamond) else {
        panic!("the Archivo pack must not know EB Garamond");
    };
    assert!(diagnostics.contains("unknown font family"), "{diagnostics}");
    let full = Typesetter::builder().unwrap().build().unwrap();
    assert!(
        compile_main(&full, garamond).is_ok(),
        "the document pack knows EB Garamond"
    );
}

#[test]
fn fonts_beyond_the_pack_follow_the_pack() {
    let typesetter = Typesetter::builder()
        .unwrap()
        .fonts([fonts::documents()[0]])
        .build()
        .unwrap();
    assert!(compile_main(&typesetter, ARCHIVO_DOCUMENT).is_ok());
    // An invalid font is reported by its position behind the pack's sixteen files.
    let error = Typesetter::builder()
        .unwrap()
        .fonts([b"not a font".as_slice()])
        .build()
        .err()
        .unwrap();
    assert!(matches!(error, Error::InvalidFont { index: 16 }), "{error}");
}

#[test]
fn a_package_with_correspondence_imports_the_letter_rules() {
    let manifest = "[package]\nname = \"product\"\nversion = \"1.0.0\"\nentrypoint = \"lib.typ\"\n";
    let files = [
        ("typst.toml", manifest.as_bytes().to_vec()),
        ("lib.typ", b"#import \"correspondence.typ\"\n".to_vec()),
    ];
    let typesetter = Typesetter::builder()
        .unwrap()
        .package_with_correspondence("@local/product:1.0.0", files)
        .unwrap()
        .build()
        .unwrap();
    let output = compile_main(
        &typesetter,
        "#import \"@local/product:1.0.0\": correspondence\n\
         #import correspondence: closing\n\
         #set text(font: \"Archivo\")\n\
         #metadata(closing(\"de-ch\")) <probe>\n\
         #closing(\"de-ch\")",
    )
    .unwrap();
    assert_eq!(
        typesetter.query_json(&output.document, "probe").unwrap(),
        [serde_json::json!("Freundliche Grüsse")]
    );
}

#[test]
fn a_package_cannot_supply_the_generated_correspondence_module() {
    let manifest = "[package]\nname = \"product\"\nversion = \"1.0.0\"\nentrypoint = \"lib.typ\"\n";
    let error = Typesetter::builder()
        .unwrap()
        .package_with_correspondence(
            "@local/product:1.0.0",
            [
                ("typst.toml", manifest.as_bytes().to_vec()),
                ("lib.typ", b"x".to_vec()),
                (blocks::CORRESPONDENCE_MODULE, b"x".to_vec()),
            ],
        )
        .err()
        .unwrap();
    assert!(
        matches!(&error, Error::GeneratedFile { package, path }
            if package == "@local/product:1.0.0" && *path == blocks::CORRESPONDENCE_MODULE),
        "{error}"
    );
}

#[test]
fn the_pdf_timestamp_is_the_builders() {
    let source = "#set text(font: \"Archivo\")\nHello";
    let epoch = 1_700_000_000;
    let dated = Typesetter::builder()
        .unwrap()
        .pdf_timestamp(epoch)
        .build()
        .unwrap();
    let plain = Typesetter::builder().unwrap().build().unwrap();
    let document = compile_main(&dated, source).unwrap().document;
    let plain_document = compile_main(&plain, source).unwrap().document;
    assert_eq!(
        dated.pdf(&document).unwrap(),
        dated.engine().pdf(&document, epoch).unwrap()
    );
    assert_eq!(
        plain.pdf(&plain_document).unwrap(),
        plain.engine().pdf(&plain_document, 0).unwrap()
    );
    assert_ne!(
        dated.pdf(&document).unwrap(),
        plain.pdf(&plain_document).unwrap(),
        "the timestamp reaches the file"
    );
}

#[test]
fn limits_reach_the_engine() {
    let mut limits = Limits::default();
    limits.max_pages = 1;
    let typesetter = Typesetter::builder()
        .unwrap()
        .limits(limits)
        .build()
        .unwrap();
    let error = compile_main(
        &typesetter,
        "#set text(font: \"Archivo\")\nOne\n#pagebreak()\nTwo",
    )
    .err()
    .unwrap();
    assert!(
        matches!(error, Error::PageCount { actual: 2, .. }),
        "{error}"
    );
}

const TODAY: &str = "#set text(font: \"Archivo\")\n\
                     #metadata(datetime.today().display(\"[year]-[month]-[day]\")) <today>";

fn today(typesetter: &Typesetter) -> Vec<serde_json::Value> {
    let output = compile_main(typesetter, TODAY).unwrap();
    typesetter.query_json(&output.document, "today").unwrap()
}

fn utc_date_now() -> serde_json::Value {
    let date = time::OffsetDateTime::now_utc().date();
    serde_json::json!(format!(
        "{:04}-{:02}-{:02}",
        date.year(),
        u8::from(date.month()),
        date.day()
    ))
}

#[test]
fn a_fixed_clock_gives_every_compilation_the_same_date() {
    let fixed = |seconds: i64| {
        Typesetter::builder()
            .unwrap()
            .fixed_clock(seconds)
            .build()
            .unwrap()
    };
    assert_eq!(
        today(&fixed(1_700_000_000)),
        [serde_json::json!("2023-11-14")]
    );
    assert_eq!(today(&fixed(-86_400)), [serde_json::json!("1969-12-31")]);
    // The last second Typst can read a date from; the first one is accepted too.
    assert_eq!(
        today(&fixed(253_402_300_799)),
        [serde_json::json!("9999-12-31")]
    );
    fixed(-377_705_116_800);
    // Without a fixed clock the date is the system's UTC date (read before and after: midnight).
    let system = Typesetter::builder().unwrap().build().unwrap();
    let before = utc_date_now();
    let seen = today(&system);
    let after = utc_date_now();
    assert!(seen == [before] || seen == [after], "{seen:?}");
}

#[test]
fn a_time_typst_cannot_read_a_date_from_is_refused_when_the_engine_is_built() {
    for seconds in [i64::MIN, -377_705_116_801, 253_402_300_800, i64::MAX] {
        let error = Typesetter::builder()
            .unwrap()
            .fixed_clock(seconds)
            .build()
            .err()
            .unwrap();
        assert!(
            matches!(error, Error::InvalidClock(given) if given == seconds),
            "{error}"
        );
    }
}

#[test]
fn without_an_embedded_pack_the_caller_supplies_every_font() {
    let error = Typesetter::builder()
        .unwrap()
        .font_pack(Pack::Empty)
        .build()
        .err()
        .unwrap();
    assert!(matches!(error, Error::NoValidFont), "{error}");
    let typesetter = Typesetter::builder()
        .unwrap()
        .font_pack(Pack::Empty)
        .fonts(fonts::archivo())
        .build()
        .unwrap();
    assert!(compile_main(&typesetter, ARCHIVO_DOCUMENT).is_ok());
}

#[test]
fn the_pdf_creator_is_the_builders() {
    const SOURCE: &str = "#set text(font: \"Archivo\")\nHello";
    let pdf_of = |creator: Option<Option<&str>>| {
        let mut builder = Typesetter::builder().unwrap();
        if let Some(creator) = creator {
            builder = builder.pdf_creator(creator);
        }
        let typesetter = builder.build().unwrap();
        let output = compile_main(&typesetter, SOURCE).unwrap();
        let pdf = typesetter.pdf(&output.document).unwrap();
        // The document information and the XMP metadata are both written uncompressed.
        (
            String::from_utf8_lossy(&pdf).into_owned(),
            pdf,
            typesetter.engine().pdf(&output.document, 0).unwrap(),
        )
    };

    let (text, pdf, engine_pdf) = pdf_of(None);
    assert!(text.contains("/Creator(Typst "), "today's creator");
    assert!(text.contains("<xmp:CreatorTool>Typst "), "today's creator");
    assert_eq!(pdf, engine_pdf);

    let (text, _, engine_pdf) = pdf_of(Some(Some("Invoice Press")));
    assert!(text.contains("/Creator(Invoice Press)"));
    assert!(text.contains("<xmp:CreatorTool>Invoice Press</xmp:CreatorTool>"));
    assert!(!text.contains("Typst "));
    assert!(String::from_utf8_lossy(&engine_pdf).contains("/Creator(Typst "));

    let (text, ..) = pdf_of(Some(None));
    assert!(!text.contains("/Creator"));
    assert!(!text.contains("CreatorTool"));
    assert!(!text.contains("Typst "));
}
