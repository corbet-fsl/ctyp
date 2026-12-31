//! A diagnostic as data, beside the sentence in the error.

use ctyp::{
    CallKind, CompileRequest, Diagnosis, DiagnosticsPolicy, Engine, Fault, FaultSeverity,
    SourcePlace, fonts,
};

fn diagnose(files: &[(&str, &str)], request: CompileRequest) -> (Engine, Diagnosis) {
    let mut builder = Engine::builder().fonts(fonts::archivo());
    for (path, source) in files {
        builder = builder.source(*path, *source).unwrap();
    }
    let engine = builder.build().unwrap();
    let diagnosis = engine.compile_diagnosed(request);
    (engine, diagnosis)
}

fn place(at: Option<&SourcePlace>) -> (&str, Option<usize>, Option<usize>) {
    let at = at.expect("a place");
    (at.file.as_str(), at.line, at.column)
}

fn only(diagnosis: &Diagnosis) -> &Fault {
    assert_eq!(diagnosis.faults.len(), 1, "{:?}", diagnosis.faults);
    &diagnosis.faults[0]
}

#[test]
fn a_fault_inside_a_function_names_the_line_that_called_it_and_keeps_the_error_text() {
    let files = [
        (
            "lib.typ",
            "#let half(x) = x / 0\n#let total(x) = half(x) + 1\n",
        ),
        ("main.typ", "#import \"lib.typ\": total\n\nÄhm: #total(4)\n"),
    ];
    let (engine, diagnosis) = diagnose(&files, CompileRequest::new("main.typ"));
    let fault = only(&diagnosis);
    assert_eq!(fault.severity, FaultSeverity::Error);
    assert_eq!(fault.message, "cannot divide by zero");
    assert_eq!(place(fault.at.as_ref()), ("lib.typ", Some(1), Some(16)));
    let calls: Vec<_> = fault
        .calls
        .iter()
        .map(|call| (call.kind, call.name.as_deref(), place(call.at.as_ref())))
        .collect();
    assert_eq!(
        calls,
        [
            (CallKind::Call, Some("half"), ("lib.typ", Some(2), Some(17))),
            // The column counts characters, not bytes: `Ä` is one.
            (
                CallKind::Call,
                Some("total"),
                ("main.typ", Some(3), Some(7))
            ),
        ]
    );

    let plain = engine.compile(CompileRequest::new("main.typ"));
    assert_eq!(
        plain.err().unwrap().to_string(),
        diagnosis.result.err().unwrap().to_string()
    );
}

#[test]
fn hints_and_the_way_through_an_import_are_data() {
    let files = [
        ("part.typ", "#let a = 1\n#let b = 2\n#{ a-b }\n"),
        ("main.typ", "#include \"part.typ\"\n"),
    ];
    let (_, diagnosis) = diagnose(&files, CompileRequest::new("main.typ"));
    let fault = only(&diagnosis);
    assert_eq!(fault.message, "unknown variable: a-b");
    assert!(
        fault.hints.iter().any(|hint| hint.contains("subtraction")),
        "{:?}",
        fault.hints
    );
    assert_eq!(place(fault.at.as_ref()), ("part.typ", Some(3), Some(4)));
    let step = fault.calls.last().unwrap();
    assert_eq!(step.kind, CallKind::Include);
    assert_eq!(place(step.at.as_ref()).0, "main.typ");
    assert_eq!(place(step.at.as_ref()).1, Some(1));
}

#[test]
fn warnings_are_data_under_both_policies() {
    let files = [(
        "main.typ",
        "#set text(font: \"Archivo\")\n#text(font: \"No Such Face\")[x]\n",
    )];
    for policy in [
        DiagnosticsPolicy::AllowWarnings,
        DiagnosticsPolicy::DenyWarnings,
    ] {
        let (_, diagnosis) = diagnose(&files, CompileRequest::new("main.typ").diagnostics(policy));
        let fault = only(&diagnosis);
        assert_eq!(fault.severity, FaultSeverity::Warning);
        assert!(fault.message.contains("no such face"), "{}", fault.message);
        assert_eq!(place(fault.at.as_ref()).1, Some(2));
        assert_eq!(
            diagnosis.result.is_ok(),
            policy == DiagnosticsPolicy::AllowWarnings
        );
    }
}

#[test]
fn a_fault_in_a_data_file_of_the_request_is_placed_in_it() {
    let files = [("main.typ", "#toml(\"data.toml\")\n")];
    let request =
        CompileRequest::new("main.typ").binary_file("data.toml", b"a = 1\nb = = 2\n".to_vec());
    let (_, diagnosis) = diagnose(&files, request);
    let fault = only(&diagnosis);
    let (file, line, column) = place(fault.at.as_ref());
    assert_eq!((file, line), ("data.toml", Some(2)), "{fault:?}");
    assert!(column.is_some());
}

#[test]
fn a_request_without_faults_and_one_without_a_source() {
    let files = [("main.typ", "#set text(font: \"Archivo\")\nFine.\n")];
    let (_, diagnosis) = diagnose(&files, CompileRequest::new("main.typ"));
    assert!(diagnosis.result.is_ok());
    assert_eq!(diagnosis.faults, []);

    let (_, diagnosis) = diagnose(&files, CompileRequest::new("other.typ"));
    assert!(diagnosis.result.is_err());
    let fault = only(&diagnosis);
    assert_eq!(fault.at, None);
}
