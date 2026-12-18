//! The tests that pin the Typst package of the letter rules to its own version line.
//!
//! This file is written for ctyp and follows the blanket licence of the crate. The package itself
//! (`typst.rs`, `typst.toml`, `letter.typ` and the tables) comes from the `cletter` crate and keeps
//! the licence it has there. `src/lib.rs` declares this module for tests only.

use crate::correspondence::typst::{FILES, NAME, VERSION, packages, spec};

/// Every released version of the package with the SHA-256 of its files (path, length and bytes
/// of each, in path order, before the family imports are pinned), oldest first.
const RELEASES: &[(&str, &str)] = &[(
    "0.6.0",
    "4db67b16187575e9e59a9284b919f57cc311a948a9f37013c75a5819293551ff",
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

/// The value of `key = "..."` in the manifest `typst.toml`.
fn manifest_value(key: &str) -> String {
    let (_, bytes) = FILES
        .iter()
        .find(|(path, _)| *path == "typst.toml")
        .expect("typst.toml is a package file");
    let manifest = std::str::from_utf8(bytes).expect("typst.toml is UTF-8");
    manifest
        .lines()
        .find_map(|line| {
            let (name, value) = line.split_once('=')?;
            (name.trim() == key).then(|| value.trim().trim_matches('"').to_owned())
        })
        .unwrap_or_else(|| panic!("typst.toml has no {key}"))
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
        "the files of the package changed: set the next VERSION (here and in typst.toml) and \
         append (version, digest) to RELEASES"
    );
}

#[test]
fn manifest_names_this_package_and_an_embedded_entrypoint() {
    assert_eq!(manifest_value("name"), NAME);
    assert_eq!(manifest_value("version"), VERSION);
    assert_eq!(spec(), format!("@preview/cletter:{VERSION}"));
    let entrypoint = manifest_value("entrypoint");
    let own = &packages()[0];
    assert!(own.files.iter().any(|(path, _)| *path == entrypoint));
    let paths: Vec<&str> = own.files.iter().map(|(path, _)| *path).collect();
    let mut sorted = paths.clone();
    sorted.sort_unstable();
    assert_eq!(paths, sorted, "package files are sorted by path");
}
