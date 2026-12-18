//! The letter-rules Typst package and its family packages as embedded data, for Rust hosts that
//! run Typst in-process.
//!
//! The package is `letter.typ` with the two locale tables it reads (`tables/*.json`, the same
//! files the Rust functions of [`super`] read) and its manifest, `typst.toml`.
//! `letter.typ` imports the family packages `@preview/cnice`, `@preview/cdate` and
//! `@preview/cink`, which their own crates embed. [`packages`] returns the letter-rules package
//! together with those three, so a host registers the complete correspondence family with one
//! call instead of downloading or vendoring copies:
//!
//! ```
//! let packages = ctyp::correspondence::typst::packages();
//! assert_eq!(packages[0].spec, ctyp::correspondence::typst::spec());
//! for package in &packages {
//!     for (path, bytes) in &package.files {
//!         // Register `bytes` at package-relative `path` for `package.spec`.
//!         assert!(!path.starts_with('/') && !bytes.is_empty());
//!     }
//! }
//! ```
//!
//! # Import versions
//!
//! A Typst import names one exact version, while Cargo may resolve a newer semver compatible
//! release of cnice, cdate or cink than the minimum this crate requires. The `letter.typ` source
//! imports those minimum versions. [`packages`] rewrites the version of every family import in
//! it to the release Cargo actually linked (`cnice::typst::VERSION` and so on), so the Typst code
//! always runs against the exact packages registered beside it, and Rust and Typst behave
//! identically.

use std::borrow::Cow;

/// Package namespace used in Typst imports (`@preview/...`).
pub const NAMESPACE: &str = "preview";

/// Package name.
pub const NAME: &str = "cletter";

/// Package version; the Typst package keeps its own version line, which continues the one of
/// `cletter`.
pub const VERSION: &str = "0.6.0";

/// Package files as `(package-relative path, contents)`, sorted by path, exactly as on disk.
/// Paths use `/` separators; `typst.toml` names the entrypoint. Hosts register [`packages`]
/// instead, which pins the family imports to the resolved crate versions.
pub(crate) const FILES: &[(&str, &[u8])] = &[
    ("letter.typ", include_bytes!("letter.typ")),
    ("tables.typ", include_bytes!("tables.typ")),
    (
        "tables/countries.json",
        include_bytes!("tables/countries.json"),
    ),
    ("tables/locales.json", include_bytes!("tables/locales.json")),
    ("typst.toml", include_bytes!("typst.toml")),
];

/// Package specification for Typst imports: `@preview/cletter:<version>`.
#[must_use]
pub fn spec() -> String {
    format!("@{NAMESPACE}/{NAME}:{VERSION}")
}

/// One Typst package, ready to register with a Typst world.
#[derive(Clone, Debug, PartialEq, Eq)]
#[non_exhaustive]
pub struct Package {
    /// Import specification, `@namespace/name:version`.
    pub spec: String,
    /// Package-relative paths with their contents, sorted by path.
    pub files: Vec<(&'static str, Cow<'static, [u8]>)>,
}

/// One family package that `letter.typ` imports.
struct Family {
    namespace: &'static str,
    name: &'static str,
    version: &'static str,
    files: &'static [(&'static str, &'static [u8])],
}

/// The packages `letter.typ` imports, at the versions Cargo resolved.
const FAMILY: [Family; 3] = [
    Family {
        namespace: cnice::typst::NAMESPACE,
        name: cnice::typst::NAME,
        version: cnice::typst::VERSION,
        files: cnice::typst::FILES,
    },
    Family {
        namespace: cdate::typst::NAMESPACE,
        name: cdate::typst::NAME,
        version: cdate::typst::VERSION,
        files: cdate::typst::FILES,
    },
    Family {
        namespace: cink::typst::NAMESPACE,
        name: cink::typst::NAME,
        version: cink::typst::VERSION,
        files: cink::typst::FILES,
    },
];

/// The letter-rules package followed by cnice, cdate and cink: everything a Typst world needs to
/// import [`spec`]. The family imports are pinned to the linked crate versions (see
/// [Import versions](self#import-versions)).
///
/// `ctyp::Typesetter` registers all of them (feature `document-fonts`).
#[must_use]
pub fn packages() -> Vec<Package> {
    let own = Package {
        spec: spec(),
        files: FILES
            .iter()
            .map(|&(path, bytes)| (path, pin_imports(bytes)))
            .collect(),
    };
    std::iter::once(own)
        .chain(FAMILY.iter().map(|family| {
            Package {
                spec: format!("@{}/{}:{}", family.namespace, family.name, family.version),
                files: family
                    .files
                    .iter()
                    .map(|&(path, bytes)| (path, Cow::Borrowed(bytes)))
                    .collect(),
            }
        }))
        .collect()
}

/// Replace the version of every `"@namespace/name:version"` family import with the resolved crate
/// version; other text stays untouched.
fn pin_imports(source: &'static [u8]) -> Cow<'static, [u8]> {
    let Ok(text) = std::str::from_utf8(source) else {
        return Cow::Borrowed(source);
    };
    let mut pinned = Cow::Borrowed(text);
    for family in &FAMILY {
        let prefix = format!("\"@{}/{}:", family.namespace, family.name);
        if !pinned.contains(&prefix) {
            continue;
        }
        let mut output = String::with_capacity(pinned.len());
        let mut rest: &str = &pinned;
        while let Some(start) = rest.find(&prefix) {
            let (before, after) = rest.split_at(start + prefix.len());
            output.push_str(before);
            let end = after.find('"').unwrap_or(after.len());
            output.push_str(family.version);
            rest = &after[end..];
        }
        output.push_str(rest);
        pinned = Cow::Owned(output);
    }
    match pinned {
        Cow::Borrowed(_) => Cow::Borrowed(source),
        Cow::Owned(text) => Cow::Owned(text.into_bytes()),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every `"@namespace/name:version"` package import in `text`.
    fn imports(text: &str) -> Vec<String> {
        text.split('"')
            .skip(1)
            .step_by(2)
            .filter(|literal| literal.starts_with('@') && literal.contains(':'))
            .map(str::to_owned)
            .collect()
    }

    fn letter(package: &Package) -> String {
        let (_, bytes) = package
            .files
            .iter()
            .find(|(path, _)| *path == "letter.typ")
            .expect("letter.typ is registered");
        String::from_utf8(bytes.to_vec()).expect("letter.typ is UTF-8")
    }

    fn family_specs() -> Vec<String> {
        vec![
            cnice::typst::spec(),
            cdate::typst::spec(),
            cink::typst::spec(),
        ]
    }

    #[test]
    fn packages_are_the_letter_rules_then_their_family() {
        let packages = packages();
        let specs: Vec<String> = packages
            .iter()
            .map(|package| package.spec.clone())
            .collect();
        let mut expected = vec![spec()];
        expected.extend(family_specs());
        assert_eq!(specs, expected);
        let family = [cnice::typst::FILES, cdate::typst::FILES, cink::typst::FILES];
        for (package, files) in packages[1..].iter().zip(family) {
            let registered: Vec<(&str, &[u8])> = package
                .files
                .iter()
                .map(|(path, bytes)| (*path, bytes.as_ref()))
                .collect();
            assert_eq!(registered, files, "{} is its crate's package", package.spec);
        }
    }

    #[test]
    fn family_imports_name_exactly_the_registered_packages() {
        let source = std::str::from_utf8(FILES[0].1).expect("letter.typ is UTF-8");
        assert_eq!(FILES[0].0, "letter.typ");
        let registered = imports(&letter(&packages()[0]));
        let mut seen = registered.clone();
        seen.sort();
        seen.dedup();
        let mut expected = family_specs();
        expected.sort();
        assert_eq!(seen, expected, "letter.typ imports each family package");
        assert_eq!(
            registered.len(),
            imports(source).len(),
            "pinning keeps every import"
        );
        // Only the import versions change.
        let strip = |text: &str| -> String {
            let mut text = text.to_owned();
            for literal in imports(&text) {
                let name = literal.split(':').next().unwrap().to_owned();
                text = text.replace(&format!("\"{literal}\""), &format!("\"{name}\""));
            }
            text
        };
        assert_eq!(strip(&letter(&packages()[0])), strip(source));
    }

    #[test]
    fn source_imports_are_compatible_with_the_resolved_crates() {
        let source = std::str::from_utf8(FILES[0].1).expect("letter.typ is UTF-8");
        let numbers = |version: &str| -> Vec<u64> {
            version
                .split('.')
                .map(|part| part.parse().expect("numeric version"))
                .collect()
        };
        for literal in imports(source) {
            let (name, version) = literal.split_once(':').unwrap();
            let family = FAMILY
                .iter()
                .find(|family| format!("@{}/{}", family.namespace, family.name) == name)
                .unwrap_or_else(|| panic!("{literal} is not a family package"));
            let (required, resolved) = (numbers(version), numbers(family.version));
            assert_eq!(
                required[..2],
                resolved[..2],
                "{literal} and the linked {} {} share a 0.x release line",
                family.name,
                family.version
            );
            assert!(
                required <= resolved,
                "{literal} is not newer than the crate"
            );
        }
    }

    #[test]
    fn pinning_replaces_any_import_version_and_nothing_else() {
        let source: &'static [u8] =
            b"#import \"@preview/cnice:0.0.1\": greet\n#import \"@preview/cdate:9.9.9\" as d\n\
              #let note = \"@preview/cnicer:0.0.1 stays\"\n";
        let pinned = String::from_utf8(pin_imports(source).into_owned()).unwrap();
        assert_eq!(
            pinned,
            format!(
                "#import \"{}\": greet\n#import \"{}\" as d\n\
                 #let note = \"@preview/cnicer:0.0.1 stays\"\n",
                cnice::typst::spec(),
                cdate::typst::spec()
            )
        );
        let untouched: &'static [u8] = b"#let plain = 1\n";
        assert!(matches!(pin_imports(untouched), Cow::Borrowed(_)));
    }
}
