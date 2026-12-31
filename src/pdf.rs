//! Deterministic PDF export and PDF post-processing.

use typst::foundations::{Datetime, Smart};

use crate::{Document, Engine, Error, Result};

impl Engine {
    /// Export a deterministic PDF with an explicit Unix timestamp.
    pub fn pdf(&self, document: &Document, source_date_epoch: i64) -> Result<Vec<u8>> {
        self.pdf_by(document, source_date_epoch, Smart::Auto)
    }

    /// [`Engine::pdf`] with the creator to write: Typst's own name, another one, or none.
    pub(crate) fn pdf_by(
        &self,
        document: &Document,
        source_date_epoch: i64,
        creator: Smart<Option<String>>,
    ) -> Result<Vec<u8>> {
        let instant = time::OffsetDateTime::from_unix_timestamp(source_date_epoch)
            .map_err(|_| Error::Timestamp(source_date_epoch))?;
        let datetime = Datetime::from_ymd_hms(
            instant.year(),
            u8::from(instant.month()),
            instant.day(),
            instant.hour(),
            instant.minute(),
            instant.second(),
        )
        .ok_or(Error::Timestamp(source_date_epoch))?;
        let options = typst_pdf::PdfOptions {
            timestamp: Some(typst_pdf::Timestamp::new_utc(datetime)),
            creator,
            ..typst_pdf::PdfOptions::default()
        };
        let pdf = typst_pdf::pdf(document, &options)
            .map_err(|errors| Error::Pdf(format!("{errors:?}")))?;
        self.check_pdf_size(pdf.len())?;
        if !pdf.starts_with(b"%PDF-") {
            return Err(Error::Pdf("export did not return a PDF".to_owned()));
        }
        Ok(pdf)
    }
}

#[cfg(feature = "pdf-normalize")]
pub use crate::pdf_normalize::lowercase_locales;
