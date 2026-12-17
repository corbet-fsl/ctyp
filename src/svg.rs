//! Deterministic per-page SVG export.
use crate::{Document, Error, Result};

/// Render one zero-based page to an SVG document string.
impl crate::Engine {
    /// Render one zero-based page of an already compiled document.
    ///
    /// # Errors
    ///
    /// Returns an error when the page index is out of range or the SVG exceeds
    /// [`crate::Limits::max_svg_bytes`].
    pub fn svg_page(&self, document: &Document, page: usize) -> Result<String> {
        let frame = document.pages().get(page).ok_or(Error::MissingPage {
            page,
            pages: document.pages().len(),
        })?;
        let svg = typst_svg::svg(
            frame,
            &typst_svg::SvgOptions {
                render_bleed: false,
                pretty: false,
            },
        );
        self.check_svg_size(svg.len())?;
        Ok(svg)
    }
}
