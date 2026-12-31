use std::collections::BTreeMap;
use std::path::PathBuf;

#[cfg(feature = "pdf")]
use typst::foundations::Smart;

use crate::blocks::{CORRESPONDENCE_MODULE, correspondence_module, with_correspondence_packages};
use crate::fonts::Pack;
use crate::{
    CompileOutput, CompileReport, CompileRequest, Diagnosis, Document, Engine, EngineBuilder,
    Error, Limits, Result,
};

/// The one entry for a document maker: an engine with the embedded document fonts and the
/// correspondence packages registered, extended through [`TypesetterBuilder`] with everything an
/// application adds (more Typst packages, more fonts, virtual files, a filesystem root, the
/// limits, the PDF timestamp, a fixed clock). Nobody assembles an [`Engine`] by hand for a
/// document.
pub struct Typesetter {
    engine: Engine,
    #[cfg(feature = "pdf")]
    pdf_timestamp: i64,
    #[cfg(feature = "pdf")]
    pdf_creator: Smart<Option<String>>,
}

/// Builds a [`Typesetter`].
pub struct TypesetterBuilder {
    builder: EngineBuilder,
    pack: Pack,
    #[cfg(feature = "pdf")]
    pdf_timestamp: i64,
    #[cfg(feature = "pdf")]
    pdf_creator: Smart<Option<String>>,
}

impl Typesetter {
    /// Start from the document fonts and the correspondence packages.
    pub fn builder() -> Result<TypesetterBuilder> {
        Ok(TypesetterBuilder {
            builder: with_correspondence_packages(Engine::builder())?,
            pack: Pack::default(),
            #[cfg(feature = "pdf")]
            pdf_timestamp: 0,
            #[cfg(feature = "pdf")]
            pdf_creator: Smart::Auto,
        })
    }

    /// The underlying `ctyp` engine, for what a typesetter does not wrap.
    #[must_use]
    pub const fn engine(&self) -> &Engine {
        &self.engine
    }

    /// Compile a request.
    pub fn compile(&self, request: CompileRequest) -> Result<CompileOutput> {
        self.engine.compile(request)
    }

    /// Compile a request and report the files it read.
    #[must_use]
    pub fn compile_tracked(&self, request: CompileRequest) -> CompileReport {
        self.engine.compile_tracked(request)
    }

    /// Compile a request and report what Typst said as data (see [`Engine::compile_diagnosed`]).
    #[must_use]
    pub fn compile_diagnosed(&self, request: CompileRequest) -> Diagnosis {
        self.engine.compile_diagnosed(request)
    }

    /// Compile a single source string with string inputs (`sys.inputs`).
    pub fn compile_source(
        &self,
        source: &str,
        inputs: BTreeMap<String, String>,
    ) -> Result<CompileOutput> {
        self.compile(
            CompileRequest::new("main.typ")
                .source_file("main.typ", source)
                .inputs(inputs),
        )
    }

    /// Export a PDF with the timestamp this typesetter was built with
    /// ([`TypesetterBuilder::pdf_timestamp`]) and its creator
    /// ([`TypesetterBuilder::pdf_creator`]). Without a creator set it is byte-identical to
    /// [`Engine::pdf`].
    #[cfg(feature = "pdf")]
    pub fn pdf(&self, document: &Document) -> Result<Vec<u8>> {
        self.engine
            .pdf_by(document, self.pdf_timestamp, self.pdf_creator.clone())
    }

    /// Export a PDF with locale identifiers normalized (see [`crate::pdf::lowercase_locales`]).
    #[cfg(feature = "pdf-normalize")]
    pub fn pdf_normalized(&self, document: &Document) -> Result<Vec<u8>> {
        crate::pdf::lowercase_locales(&self.pdf(document)?)
    }

    /// Export one page as SVG.
    #[cfg(feature = "svg")]
    pub fn svg_page(&self, document: &Document, page: usize) -> Result<String> {
        self.engine.svg_page(document, page)
    }

    /// Rasterize one page at `pixel_per_pt` pixels per point (see [`Engine::rasterize`]).
    #[cfg(feature = "raster")]
    pub fn rasterize(
        &self,
        document: &Document,
        page: usize,
        pixel_per_pt: f32,
    ) -> Result<crate::RasterPage> {
        self.engine.rasterize(document, page, pixel_per_pt)
    }

    /// Where every labelled element and every run of text stands (see [`Engine::layout`]).
    pub fn layout(&self, document: &Document) -> Result<crate::Layout> {
        self.engine.layout(document)
    }

    /// Values of every `#metadata(...) <label>` in the document.
    pub fn query_json(&self, document: &Document, label: &str) -> Result<Vec<serde_json::Value>> {
        crate::query_json(document, label)
    }
}

impl TypesetterBuilder {
    /// Choose the embedded fonts the typesetter starts with; the complete document pack unless
    /// said otherwise ([`Pack::Empty`]: none, the caller supplies every font). The fonts added
    /// with [`Self::fonts`] come after them.
    #[must_use]
    pub const fn font_pack(mut self, pack: Pack) -> Self {
        self.pack = pack;
        self
    }

    /// Filesystem root for relative reads.
    #[must_use]
    pub fn root(mut self, root: impl Into<PathBuf>) -> Self {
        self.builder = self.builder.root(root);
        self
    }

    /// Add font files beyond the embedded pack.
    #[must_use]
    pub fn fonts<I, B>(mut self, fonts: I) -> Self
    where
        I: IntoIterator<Item = B>,
        B: AsRef<[u8]>,
    {
        self.builder = self.builder.fonts(fonts);
        self
    }

    /// Add a virtual source file.
    pub fn source(mut self, path: impl Into<String>, source: impl Into<String>) -> Result<Self> {
        self.builder = self.builder.source(path, source)?;
        Ok(self)
    }

    /// Add a virtual binary file.
    pub fn binary(mut self, path: impl Into<String>, binary: impl Into<Vec<u8>>) -> Result<Self> {
        self.builder = self.builder.binary(path, binary)?;
        Ok(self)
    }

    /// Register an additional in-memory Typst package.
    pub fn package<I, P, B>(mut self, spec: &str, files: I) -> Result<Self>
    where
        I: IntoIterator<Item = (P, B)>,
        P: Into<String>,
        B: Into<Vec<u8>>,
    {
        self.builder = self.builder.package(spec, files)?;
        Ok(self)
    }

    /// Register an additional in-memory Typst package that re-exports the correspondence
    /// packages: besides `files` it carries the generated [`CORRESPONDENCE_MODULE`]
    /// ([`correspondence_module`]), which the package imports as `correspondence.typ`.
    ///
    /// # Errors
    ///
    /// [`Error::GeneratedFile`] when `files` already holds a file of that name, and every error
    /// [`Self::package`] returns.
    pub fn package_with_correspondence<I, P, B>(self, spec: &str, files: I) -> Result<Self>
    where
        I: IntoIterator<Item = (P, B)>,
        P: Into<String>,
        B: Into<Vec<u8>>,
    {
        let mut files: Vec<(String, Vec<u8>)> = files
            .into_iter()
            .map(|(path, data)| (path.into(), data.into()))
            .collect();
        if files.iter().any(|(path, _)| path == CORRESPONDENCE_MODULE) {
            return Err(Error::GeneratedFile {
                package: spec.to_owned(),
                path: CORRESPONDENCE_MODULE,
            });
        }
        files.push((
            CORRESPONDENCE_MODULE.to_owned(),
            correspondence_module().into_bytes(),
        ));
        self.package(spec, files)
    }

    /// Set the resource limits.
    #[must_use]
    pub fn limits(mut self, limits: Limits) -> Self {
        self.builder = self.builder.limits(limits);
        self
    }

    /// Fix the clock behind Typst's `datetime.today()` at this Unix time (seconds, like
    /// [`Self::pdf_timestamp`]; the date is its UTC date), on every target; the system clock
    /// otherwise. A time outside the years -9999 to 9999 makes [`Self::build`] fail.
    #[must_use]
    pub fn fixed_clock(mut self, unix_seconds: i64) -> Self {
        self.builder = self.builder.fixed_clock(unix_seconds);
        self
    }

    /// Set the Unix timestamp every PDF of this typesetter is written with (`SOURCE_DATE_EPOCH`);
    /// the Unix epoch (0) unless said otherwise.
    #[cfg(feature = "pdf")]
    #[must_use]
    pub const fn pdf_timestamp(mut self, source_date_epoch: i64) -> Self {
        self.pdf_timestamp = source_date_epoch;
        self
    }

    /// Say what made the PDFs of this typesetter: the `/Creator` of the document information
    /// and `xmp:CreatorTool` of the XMP metadata. `Some(name)` writes `name`; `None` writes
    /// neither entry. Without this call they read `Typst` and Typst's version.
    /// [`Engine::pdf`] is not affected.
    #[cfg(feature = "pdf")]
    #[must_use]
    pub fn pdf_creator(mut self, creator: Option<&str>) -> Self {
        self.pdf_creator = Smart::Custom(creator.map(str::to_owned));
        self
    }

    /// Finish the engine.
    pub fn build(self) -> Result<Typesetter> {
        Ok(Typesetter {
            engine: self.builder.fonts_first(self.pack.fonts()).build()?,
            #[cfg(feature = "pdf")]
            pdf_timestamp: self.pdf_timestamp,
            #[cfg(feature = "pdf")]
            pdf_creator: self.pdf_creator,
        })
    }
}
