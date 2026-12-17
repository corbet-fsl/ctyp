//! Per-page SVG export contracts.

#[test]
fn svg_page_renders_vector_text() {
    let engine = ctyp::Engine::builder()
        .fonts(ctyp::fonts::documents())
        .source(
            "main.typ",
            "#set text(font: \"Archivo\", size: 11pt)\nHello *world*",
        )
        .expect("fixture installs")
        .build()
        .expect("engine builds");
    let output = engine
        .compile(ctyp::CompileRequest::new("main.typ".to_owned()))
        .expect("fixture compiles");
    let svg = engine
        .svg_page(&output.document, 0)
        .expect("first page renders");
    assert!(
        svg.starts_with("<svg"),
        "SVG document expected, got {}",
        &svg[..60.min(svg.len())]
    );
    assert!(
        svg.contains("<path"),
        "glyph outlines survive vector export"
    );
    assert!(
        engine.svg_page(&output.document, 1).is_err(),
        "missing page fails"
    );
}

#[test]
fn svg_size_is_unbounded_until_a_limit_is_set() {
    let build = |limits: ctyp::Limits| {
        ctyp::Engine::builder()
            .fonts(ctyp::fonts::documents())
            .limits(limits)
            .source(
                "main.typ",
                "#set text(font: \"Archivo\", size: 11pt)\nHello *world*",
            )
            .expect("fixture installs")
            .build()
            .expect("engine builds")
    };
    let unbounded = build(ctyp::Limits::default());
    let output = unbounded
        .compile(ctyp::CompileRequest::new("main.typ".to_owned()))
        .expect("fixture compiles");
    let svg = unbounded
        .svg_page(&output.document, 0)
        .expect("no default bound");
    let mut limits = ctyp::Limits::default();
    limits.max_svg_bytes = svg.len() - 1;
    let bounded = build(limits);
    let error = bounded
        .svg_page(&output.document, 0)
        .expect_err("one byte over the limit");
    assert!(
        matches!(
            error,
            ctyp::Error::Limit {
                limit_name: "SVG bytes",
                ..
            }
        ),
        "{error}"
    );
}
