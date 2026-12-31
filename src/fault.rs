//! A diagnostic as data, beside the sentence that [`Error`](crate::Error) carries.

use typst::diag::{Severity, SourceDiagnostic, Tracepoint};
use typst::syntax::{DiagSpan, FileId, VirtualRoot};
use typst::{World as _, WorldExt as _};
use typst_as_lib::TypstWorld;

/// One error or warning of a compilation, as Typst raised it.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Fault {
    /// Error or warning.
    pub severity: FaultSeverity,
    /// The message alone: no file, no line.
    pub message: String,
    /// Where it was raised; `None` for a fault that belongs to no place in a file. A fault
    /// inside a function is placed inside that function: [`Fault::calls`] leads out to the
    /// line that called it.
    pub at: Option<SourcePlace>,
    /// Typst's hints for this fault.
    pub hints: Vec<String>,
    /// How the compilation got there, from the innermost step out.
    pub calls: Vec<CallSite>,
}

/// Whether a [`Fault`] stopped the compilation.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum FaultSeverity {
    /// The compilation failed.
    Error,
    /// The compilation went on; whether it counts is
    /// [`DiagnosticsPolicy`](crate::DiagnosticsPolicy)'s decision.
    Warning,
}

/// A place in a file.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct SourcePlace {
    /// The path without a leading slash for the project's files (virtual or below the root),
    /// and `@namespace/name:version/path` for a package's.
    pub file: String,
    /// Line, counted from 1. `None` when Typst names the file but no text in it, as for a
    /// picture it cannot decode.
    pub line: Option<usize>,
    /// Column in characters, counted from 1. `None` exactly when `line` is.
    pub column: Option<usize>,
}

/// One step of the way to a fault.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct CallSite {
    /// What kind of step it is.
    pub kind: CallKind,
    /// The name of the function, shown element or module; `None` for a function without one.
    pub name: Option<String>,
    /// Where the step was written.
    pub at: Option<SourcePlace>,
}

/// The kind of a [`CallSite`].
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub enum CallKind {
    /// A function call.
    Call,
    /// A show rule at work.
    Show,
    /// A module import.
    Import,
    /// A module include.
    Include,
}

/// The data of one Typst diagnostic.
pub(crate) fn fault(world: &TypstWorld<'_>, diagnostic: &SourceDiagnostic) -> Fault {
    Fault {
        severity: match diagnostic.severity {
            Severity::Error => FaultSeverity::Error,
            Severity::Warning => FaultSeverity::Warning,
        },
        message: diagnostic.message.to_string(),
        at: place(world, diagnostic.span),
        hints: diagnostic
            .hints
            .iter()
            .map(|hint| hint.v.to_string())
            .collect(),
        calls: diagnostic
            .trace
            .iter()
            .map(|step| {
                let (kind, name) = match &step.v {
                    Tracepoint::Call(name) => (CallKind::Call, name.as_ref()),
                    Tracepoint::Show(name) => (CallKind::Show, Some(name)),
                    Tracepoint::Import(name) => (CallKind::Import, Some(name)),
                    Tracepoint::Include(name) => (CallKind::Include, Some(name)),
                };
                CallSite {
                    kind,
                    name: name.map(ToString::to_string),
                    at: place(world, step.span.into()),
                }
            })
            .collect(),
    }
}

/// How diagnostics name a file.
pub(crate) fn file_name(id: FileId) -> String {
    let rooted = id.get();
    match rooted.root() {
        VirtualRoot::Project => rooted.vpath().get_without_slash().to_owned(),
        VirtualRoot::Package(spec) => format!("{spec}{}", rooted.vpath().get_with_slash()),
    }
}

fn place(world: &TypstWorld<'_>, span: DiagSpan) -> Option<SourcePlace> {
    let id = span.id()?;
    let position = world.range(span).and_then(|range| {
        // Data files (TOML, JSON) have no source of their own: count in their bytes.
        if let Ok(source) = world.source(id) {
            return source.lines().byte_to_line_column(range.start);
        }
        line_column(world.file(id).ok()?.get(..range.start)?)
    });
    Some(SourcePlace {
        file: file_name(id),
        line: position.map(|(line, _)| line + 1),
        column: position.map(|(_, column)| column + 1),
    })
}

/// Zero-based line and column, in characters, at the end of `before`.
fn line_column(before: &[u8]) -> Option<(usize, usize)> {
    let before = std::str::from_utf8(before).ok()?;
    let line = before.matches('\n').count();
    let column = before.rsplit('\n').next()?.chars().count();
    Some((line, column))
}
