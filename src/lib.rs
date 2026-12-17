#![forbid(unsafe_code)]
//! `ctyp`: safe, deterministic, embedded Typst for Rust applications.
//!
//! One crate holds the closed Typst engine and everything a document maker builds on it. It is
//! the only typesetting crate an application imports: the letter rules of `cletter` are part of
//! it ([`correspondence`]), so nobody depends on `cletter` directly.
//!
//! The default features hold everything. `default-features = false, features =
//! ["correspondence"]` gives the letter rules and [`paper`] alone, without the Typst engine; every
//! other feature turns the engine on (feature `engine`).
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

#[cfg(feature = "engine")]
pub mod blocks;
#[cfg(feature = "engine")]
mod config;
#[cfg(feature = "conformance")]
pub mod conformance;
#[cfg(feature = "correspondence")]
pub mod correspondence;
#[cfg(feature = "engine")]
mod engine;
#[cfg(feature = "engine")]
mod error;
#[cfg(feature = "engine")]
mod files;
#[cfg(feature = "correspondence")]
pub mod paper;
#[cfg(feature = "engine")]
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

#[cfg(feature = "engine")]
pub use config::{
    CompileOutput, CompileReport, CompileRequest, DiagnosticsPolicy, Limits, PageConstraint,
};
#[cfg(feature = "engine")]
pub use engine::{Engine, EngineBuilder};
#[cfg(feature = "engine")]
pub use error::{Error, Result};
#[cfg(feature = "format")]
pub use format::format_source;
#[cfg(feature = "correspondence")]
pub use paper::Paper;
#[cfg(feature = "engine")]
pub use query::query_json;
#[cfg(feature = "raster")]
pub use raster::{MAX_PIXEL_PER_PT, MIN_PIXEL_PER_PT, RasterPage};
#[cfg(feature = "document-fonts")]
pub use typesetter::{Typesetter, TypesetterBuilder};
#[cfg(feature = "engine")]
pub use typst_layout::PagedDocument as Document;

/// Version of `cletter` this crate is built over.
#[cfg(feature = "correspondence")]
pub const CLETTER_VERSION: &str = cletter::typst::VERSION;
