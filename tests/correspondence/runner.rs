//! Runs every vector file of [`crate::vectors`] through [`crate::conformance::run_vector`].

use crate::conformance::run_vector;
use crate::vectors::vector_files;

/// Run every vector file; returns how many vectors ran.
///
/// # Panics
/// On the first failing vector.
pub fn run_all() -> usize {
    let mut count = 0;
    for (file, vectors) in vector_files() {
        for vector in &vectors {
            run_vector(&file, vector);
            count += 1;
        }
    }
    count
}
