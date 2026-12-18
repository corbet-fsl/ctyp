//! The vector files, parsed: `vectors/*.json` (moved from the `cletter` crate, licensed with the
//! letter rules) and `ctyp_vectors/*.json` (written for ctyp), both beside this file.

use std::path::PathBuf;

/// The directories that hold vector files, relative to this file's directory.
const DIRECTORIES: [&str; 2] = ["vectors", "ctyp_vectors"];

/// Every vector file as `(file name, parsed vectors)`, in name order.
pub fn vector_files() -> Vec<(String, Vec<serde_json::Value>)> {
    let base = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/correspondence");
    let mut paths: Vec<PathBuf> = DIRECTORIES
        .iter()
        .flat_map(|directory| {
            std::fs::read_dir(base.join(directory))
                .expect("the vector directory exists")
                .map(|entry| entry.expect("readable vector entry").path())
        })
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    paths.sort_by(|a, b| a.file_name().cmp(&b.file_name()));
    paths
        .into_iter()
        .map(|path| {
            let raw = std::fs::read_to_string(&path).expect("readable vector file");
            let vectors = serde_json::from_str(&raw).expect("vector file is valid JSON");
            (
                path.file_name()
                    .expect("vector file name")
                    .to_string_lossy()
                    .into_owned(),
                vectors,
            )
        })
        .collect()
}
