#![forbid(unsafe_code)]
//! `ctyp`: safe, deterministic, embedded Typst for Rust applications.
//!
//! One crate holds the closed Typst engine and everything a document maker builds on it:
//!
//! - [`Engine`]: compile, query and export through one closed engine (no network, no system
//!   fonts, no package downloads);
//! - [`fonts`]: the embedded document fonts (feature `document-fonts`);
//! - [`paper`]: paper sizes with their Typst names and dimensions;
//! - [`blocks`]: the Typst packages a document engine registers (cletter and its family);
//! - [`correspondence`]: salutations, closings, openings, subjects, dates, orthography, signature
//!   images (all of `cletter`, with cnice, cdate and cink);
//! - [`Typesetter`]: an engine with the document fonts and the correspondence packages
//!   registered;
//! - [`measure`]: the measure-v1 text measurement client (feature `measure`);
//! - [`pdf`]: deterministic PDF export and PDF normalization (features `pdf`, `pdf-normalize`).

pub mod blocks;
mod config;
#[cfg(feature = "conformance")]
pub mod conformance;
pub mod correspondence;
mod engine;
mod error;
mod files;
pub mod paper;
mod query;
#[cfg(feature = "document-fonts")]
mod typesetter;

#[cfg(feature = "document-fonts")]
pub mod fonts;
#[cfg(feature = "format")]
mod format;
#[cfg(feature = "measure")]
pub mod measure;
#[cfg(feature = "pdf")]
pub mod pdf;
#[cfg(feature = "pdf-normalize")]
mod pdf_normalize;
#[cfg(feature = "raster")]
mod raster;
#[cfg(feature = "svg")]
mod svg;
#[cfg(feature = "wasm")]
pub mod wasm;

pub use config::{
    CompileOutput, CompileReport, CompileRequest, DiagnosticsPolicy, Limits, PageConstraint,
};
pub use engine::{Engine, EngineBuilder};
pub use error::{Error, Result};
#[cfg(feature = "format")]
pub use format::format_source;
pub use paper::Paper;
pub use query::query_json;
#[cfg(feature = "raster")]
pub use raster::RasterPage;
#[cfg(feature = "document-fonts")]
pub use typesetter::{Typesetter, TypesetterBuilder};
pub use typst_layout::PagedDocument as Document;

/// Version of `cletter` this crate is built over.
pub const CLETTER_VERSION: &str = cletter::typst::VERSION;
