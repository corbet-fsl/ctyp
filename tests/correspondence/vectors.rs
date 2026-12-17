//! The vector files `vectors/*.json` beside this file, parsed.

use std::path::PathBuf;

/// Every vector file as `(file name, parsed vectors)`, in name order.
pub fn vector_files() -> Vec<(String, Vec<serde_json::Value>)> {
    let directory = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("tests/correspondence/vectors");
    let mut paths: Vec<PathBuf> = std::fs::read_dir(&directory)
        .expect("the vector directory exists")
        .map(|entry| entry.expect("readable vector entry").path())
        .filter(|path| {
            path.extension()
                .is_some_and(|extension| extension == "json")
        })
        .collect();
    paths.sort();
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
