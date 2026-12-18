//! What ctyp adds to the letter-rules Typst package: its own version line, its manifest and the
//! test that pins its files to a version.
//!
//! This file is written for ctyp and follows the blanket licence of the crate. The package itself
//! (`typst.rs`, `letter.typ` and the tables) comes from the `cletter` crate and keeps the licence
//! it has there; `typst.rs` reaches this file through the two items below and nothing else.

use std::borrow::Cow;

/// Package version. The package keeps its own version line, which continues the one of the
/// `cletter` crate it came from (last release 0.5.1) and never follows the version of `ctyp`.
/// Whoever changes a file of the package sets the next version here and records it in the
/// `RELEASES` table of the tests, which fails otherwise.
pub(super) const VERSION: &str = "0.6.0";

/// Package-relative path of the entrypoint.
const ENTRYPOINT: &str = "letter.typ";

/// The manifest of the package, from the constants of the crate.
fn manifest() -> String {
    format!(
        "[package]\nname = \"{}\"\nversion = \"{VERSION}\"\nentrypoint = \"{ENTRYPOINT}\"\n",
        super::typst::NAME
    )
}

/// The manifest (`typst.toml`) as a package file, to register after the files on disk.
pub(super) fn manifest_file() -> [(&'static str, Cow<'static, [u8]>); 1] {
    [("typst.toml", Cow::Owned(manifest().into_bytes()))]
}

#[cfg(test)]
mod tests {
    use super::super::typst::{FILES, NAME, packages, spec};
    use super::*;

    /// Every released version of the package with the SHA-256 of its files (path, length and
    /// bytes of each, in path order, before the family imports are pinned), oldest first.
    const RELEASES: &[(&str, &str)] = &[(
        "0.6.0",
        "6293b26430366a761862dda5a4974541ffdb427e90bcaeaf92ec8e4a50674a56",
    )];

    fn digest_of_files() -> String {
        use sha2::{Digest, Sha256};
        use std::fmt::Write as _;
        let mut hasher = Sha256::new();
        for (path, bytes) in FILES {
            hasher.update(path.as_bytes());
            hasher.update(b"\0");
            hasher.update(bytes.len().to_string().as_bytes());
            hasher.update(b"\0");
            hasher.update(bytes);
        }
        hasher
            .finalize()
            .iter()
            .fold(String::new(), |mut hex, byte| {
                write!(hex, "{byte:02x}").expect("writing to a string cannot fail");
                hex
            })
    }

    #[test]
    fn the_package_files_never_change_without_a_new_version() {
        let numbers = |version: &str| -> Vec<u64> {
            version
                .split('.')
                .map(|part| part.parse().expect("numeric version"))
                .collect()
        };
        let versions: Vec<Vec<u64>> = RELEASES
            .iter()
            .map(|(version, _)| numbers(version))
            .collect();
        assert!(
            versions.windows(2).all(|pair| pair[0] < pair[1]),
            "RELEASES lists strictly rising versions"
        );
        assert!(
            numbers(RELEASES[0].0) > numbers("0.5.1"),
            "the line continues cletter's last release, 0.5.1"
        );
        let (version, digest) = RELEASES.last().expect("one release at least");
        assert_eq!(
            *version, VERSION,
            "VERSION is the last entry of RELEASES: add the new version there"
        );
        assert_eq!(
            *digest,
            digest_of_files(),
            "the files of the package changed: set the next VERSION and append \
             (version, digest) to RELEASES"
        );
    }

    #[test]
    fn manifest_names_this_package_and_an_embedded_entrypoint() {
        let manifest = manifest();
        assert!(manifest.contains(&format!("name = \"{NAME}\"")));
        assert!(manifest.contains(&format!("version = \"{VERSION}\"")));
        assert!(manifest.contains(&format!("entrypoint = \"{ENTRYPOINT}\"")));
        assert_eq!(spec(), format!("@preview/cletter:{VERSION}"));
        assert_eq!(super::super::typst::VERSION, VERSION);
        let own = &packages()[0];
        assert!(own.files.iter().any(|(path, _)| *path == ENTRYPOINT));
        let paths: Vec<&str> = own.files.iter().map(|(path, _)| *path).collect();
        let mut sorted = paths.clone();
        sorted.sort_unstable();
        assert_eq!(paths, sorted, "package files are sorted by path");
    }
}
