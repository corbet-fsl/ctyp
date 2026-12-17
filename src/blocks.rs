//! The generated Typst module a package of yours imports to reach the letter rules.

#[cfg(feature = "document-fonts")]
use crate::{EngineBuilder, Result};

/// Package-relative path conventionally used for the generated correspondence module.
pub const CORRESPONDENCE_MODULE: &str = "correspondence.typ";

/// Source of a correspondence module: a glob import of the letter-rules package. Typst exports
/// every binding of a module, imported ones included, so importers see the whole letter facade
/// without naming a package version.
#[must_use]
pub fn correspondence_module() -> String {
    format!("#import \"{}\": *\n", crate::correspondence::typst::spec())
}

/// Register the Typst packages embedded in this crate (the letter rules, cnice, cdate and cink),
/// served from memory.
#[cfg(feature = "document-fonts")]
pub(crate) fn with_correspondence_packages(builder: EngineBuilder) -> Result<EngineBuilder> {
    let mut builder = builder;
    for package in crate::correspondence::typst::packages() {
        builder = builder.package(&package.spec, package.files)?;
    }
    Ok(builder)
}
