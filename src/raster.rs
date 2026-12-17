use typst::utils::Scalar;

use crate::{Document, Engine, Error, Result};

/// Smallest accepted raster scale in pixels per point: 18 dpi, a thumbnail. Below it an A4 page is
/// under 150 pixels wide and text is unreadable, so a value this small is a unit mistake.
pub const MIN_PIXEL_PER_PT: f32 = 0.25;

/// Largest accepted raster scale in pixels per point: 576 dpi, a 4x display at 2x zoom or a 600 dpi
/// print proof. Above it the page buffer outgrows [`crate::Limits::max_raster_pixels`] for any
/// real page; the range keeps the arithmetic well inside `f32` and `u32`, and the limit still
/// bounds the buffer itself.
pub const MAX_PIXEL_PER_PT: f32 = 8.0;

/// One Typst page rendered as tightly packed RGBA8 pixels.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct RasterPage {
    /// Pixel width.
    pub width: u32,
    /// Pixel height.
    pub height: u32,
    /// Tightly packed row-major RGBA8 bytes.
    pub pixels: Vec<u8>,
}

impl Engine {
    /// Rasterize one zero-based page with Typst's native renderer at `pixel_per_pt` pixels per
    /// typographic point (`2.0` is 144 dpi, Typst's own default).
    ///
    /// The scale must lie in [`MIN_PIXEL_PER_PT`]..=[`MAX_PIXEL_PER_PT`] and be finite, else
    /// [`Error::PixelPerPt`]. Pages larger than [`crate::Limits::max_raster_pixels`] at that
    /// scale fail with [`Error::Limit`] before any pixel is drawn. The same document, page and
    /// scale always give the same bytes.
    pub fn rasterize(
        &self,
        document: &Document,
        page: usize,
        pixel_per_pt: f32,
    ) -> Result<RasterPage> {
        if !(MIN_PIXEL_PER_PT..=MAX_PIXEL_PER_PT).contains(&pixel_per_pt) {
            return Err(Error::PixelPerPt {
                value: pixel_per_pt,
                minimum: MIN_PIXEL_PER_PT,
                maximum: MAX_PIXEL_PER_PT,
            });
        }
        let page_ref = document.pages().get(page).ok_or(Error::MissingPage {
            page,
            pages: document.pages().len(),
        })?;
        let size = page_ref.frame.size();
        let width = pixel_dimension(size.x.to_pt(), pixel_per_pt)?;
        let height = pixel_dimension(size.y.to_pt(), pixel_per_pt)?;
        self.check_raster_size(width.saturating_mul(height))?;
        let options = typst_render::RenderOptions {
            pixel_per_pt: Scalar::new(f64::from(pixel_per_pt)),
            render_bleed: false,
        };
        let pixmap = typst_render::render(page_ref, &options);
        let actual_pixels = usize::try_from(pixmap.width())
            .unwrap_or(usize::MAX)
            .saturating_mul(usize::try_from(pixmap.height()).unwrap_or(usize::MAX));
        self.check_raster_size(actual_pixels)?;
        let expected_bytes = actual_pixels.checked_mul(4).ok_or_else(|| {
            Error::Raster("RGBA buffer size overflows the platform integer".to_owned())
        })?;
        if pixmap.data().len() != expected_bytes {
            return Err(Error::Raster(format!(
                "RGBA buffer has {} bytes; expected {expected_bytes}",
                pixmap.data().len()
            )));
        }
        Ok(RasterPage {
            width: pixmap.width(),
            height: pixmap.height(),
            pixels: pixmap.data().to_vec(),
        })
    }
}

fn pixel_dimension(points: f64, pixel_per_pt: f32) -> Result<usize> {
    let pixels = (f64::from(pixel_per_pt) * points).round().max(1.0);
    if !pixels.is_finite() || pixels > f64::from(u32::MAX) {
        return Err(Error::Limit {
            resource: "raster dimension".to_owned(),
            limit_name: "u32 pixels",
            actual: usize::MAX,
            maximum: u32::MAX as usize,
        });
    }
    #[allow(clippy::cast_possible_truncation, clippy::cast_sign_loss)]
    Ok(pixels as usize)
}
