//! WebAssembly boundary: the whole `ctyp` runtime for browsers and Node.
//!
//! This module only builds with the `wasm` feature. It exposes the engine,
//! the versioned measurement client, and the exporters over JSON values so
//! JavaScript callers cross exactly one boundary type. Fonts ship embedded;
//! callers configure nothing.
//!
//! [`CompiledDoc`] compiles once and renders many times: callers rendering
//! several pages of one document pay exactly one compilation.

use std::collections::{BTreeMap, HashMap, VecDeque};
use std::sync::Arc;

use wasm_bindgen::prelude::*;

use crate::measure::{MeasureClient, MeasureFormat, MeasureItem, fnv1a64, fnv1a64_update};
use crate::{CompileRequest, Typesetter};

fn error(message: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&message.to_string())
}

/// A clock given from JavaScript as a number: whole Unix seconds, far inside the exact range of a double.
#[allow(clippy::cast_possible_truncation)]
fn clock_seconds(value: f64) -> Result<i64, JsValue> {
    if value.is_finite() && value.fract() == 0.0 && value.abs() <= 9.0e15 {
        Ok(value as i64)
    } else {
        Err(error("the fixed clock is a whole number of Unix seconds"))
    }
}

fn parse_map(raw: &str) -> Result<BTreeMap<String, String>, String> {
    let value: serde_json::Value =
        serde_json::from_str(raw).map_err(|fault| format!("inputs are not JSON: {fault}"))?;
    let object = value
        .as_object()
        .ok_or_else(|| "inputs must be a JSON object".to_owned())?;
    object
        .iter()
        .map(|(key, value)| {
            value
                .as_str()
                .map(|text| (key.clone(), text.to_owned()))
                .ok_or_else(|| "input values must be strings".to_owned())
        })
        .collect()
}

/// Package-relative paths and bytes of one registered Typst package.
type PackageFiles = Vec<(String, Vec<u8>)>;

/// The runtime's typesetter: the embedded document fonts, the correspondence packages (the
/// `Typesetter` registers them itself, the same set the native side has) and every package the
/// caller added, each with the generated `correspondence.typ` (native
/// `TypesetterBuilder::package_with_correspondence`), and the fixed clock if there is one.
fn build_typesetter(
    packages: &[(String, PackageFiles)],
    fixed_clock: Option<i64>,
) -> crate::Result<Typesetter> {
    let mut builder = Typesetter::builder()?;
    if let Some(seconds) = fixed_clock {
        builder = builder.fixed_clock(seconds);
    }
    for (spec, files) in packages {
        builder = builder.package_with_correspondence(spec, files.clone())?;
    }
    builder.build()
}

/// Overlay paths name the same file with or without the leading slash.
fn same_path(left: &str, right: &str) -> bool {
    left.trim_start_matches('/') == right.trim_start_matches('/')
}

/// One `ctyp` runtime: embedded fonts, measurement, compilation, export.
#[wasm_bindgen]
pub struct Ctyp {
    typesetter: Arc<Typesetter>,
    /// The fixed clock given to [`Ctyp::open`], kept for every typesetter built after it.
    fixed_clock: Option<i64>,
    packages: Vec<(String, PackageFiles)>,
    overlays: Vec<(String, Overlay)>,
    measure: MeasureClient,
    raw_hits: HashMap<u64, String>,
    raw_order: VecDeque<u64>,
}

/// Bounded raw request cache: at most this many responses are retained.
const RAW_CACHE_MAX: usize = 64;

enum Overlay {
    Source(String),
    Binary(Vec<u8>),
}

#[wasm_bindgen]
impl Ctyp {
    /// Open a runtime on the embedded document font pack.
    ///
    /// `fixed_clock` fixes the date `datetime.today()` gives, as whole Unix seconds (a number;
    /// `Math.floor(Date.now() / 1000)` is today). Without it the host's clock is read.
    ///
    /// # Errors
    ///
    /// JavaScript sees a string error when no embedded font parses, or when the clock is not a
    /// whole number of seconds Typst can read a date from.
    #[wasm_bindgen(constructor)]
    pub fn open(fixed_clock: Option<f64>) -> Result<Ctyp, JsValue> {
        let fixed_clock = fixed_clock.map(clock_seconds).transpose()?;
        let typesetter = Arc::new(
            build_typesetter(&[], fixed_clock)
                .map_err(|fault| error(format!("cannot open ctyp: {fault}")))?,
        );
        let measure = MeasureClient::new(crate::fonts::documents())
            .map_err(|fault| error(format!("cannot open measurement: {fault}")))?;
        Ok(Self {
            typesetter,
            fixed_clock,
            packages: Vec::new(),
            overlays: Vec::new(),
            measure,
            raw_hits: HashMap::new(),
            raw_order: VecDeque::new(),
        })
    }

    /// Crate and protocol versions for cache keys and diagnostics.
    #[must_use]
    pub fn versions() -> String {
        serde_json::json!({
            "ctyp": env!("CARGO_PKG_VERSION"),
            "protocol": crate::measure::PROTOCOL_VERSION,
        })
        .to_string()
    }

    /// Pin a virtual text source visible to every later compilation.
    ///
    /// Replaces any overlay already pinned at the same path, so repeated
    /// asset uploads stay bounded. This is for Typst sources (`#import`, `#include`, the entry of
    /// [`Ctyp::compile_entry`]). Data files a document reads, such as with `toml()` and `json()`,
    /// go through [`Ctyp::add_binary`]: those functions read only the binary overlay.
    pub fn add_source(&mut self, path: String, content: String) {
        self.replace_overlay(path, Overlay::Source(content));
    }

    /// Pin a virtual binary asset visible to every later compilation.
    ///
    /// Replaces any overlay already pinned at the same path.
    pub fn add_binary(&mut self, path: String, content: Vec<u8>) {
        self.replace_overlay(path, Overlay::Binary(content));
    }

    /// Register a Typst package so `#import "@namespace/name:version"` resolves in every later
    /// compilation.
    ///
    /// `files` is a JavaScript object mapping package-relative paths (`typst.toml`, `lib.typ`,
    /// `src/util.typ`) to `Uint8Array` bytes or strings; the manifest must name `spec` and a
    /// supplied entrypoint. Registering a spec that is already registered replaces it. The
    /// correspondence packages are registered at [`Ctyp::open`] and need no call.
    ///
    /// Every package also gets the generated `correspondence.typ`, as on the native side
    /// (`TypesetterBuilder::package_with_correspondence`): a file of the package, or a style
    /// package in it, writes `#import "correspondence.typ": *` and reaches the letter rules without
    /// naming the version of the `@preview/cletter` package. A package that supplies a file of
    /// that name itself is refused, naming the package and the path.
    ///
    /// The typesetter holds its packages from construction, so a registration builds a new one:
    /// the embedded fonts are parsed again and Typst's compilation cache starts empty. Register
    /// every package before the first compilation. Documents compiled earlier keep the typesetter
    /// they were compiled with and stay renderable.
    pub fn add_package(&mut self, spec: &str, files: &JsValue) -> Result<(), JsValue> {
        let files = package_files(files)?;
        self.add_package_files(spec, files)
            .map_err(|fault| error(format!("cannot add package {spec}: {fault}")))
    }

    fn replace_overlay(&mut self, path: String, overlay: Overlay) {
        if let Some(slot) = self.overlays.iter_mut().find(|(pinned, _)| *pinned == path) {
            slot.1 = overlay;
        } else {
            self.overlays.push((path, overlay));
        }
    }

    /// Measure a JSON array of items with a JSON format object.
    ///
    /// Returns `{results, calibration}` or a string error. Never throws.
    /// Byte-identical repeat requests skip parsing entirely and return the
    /// retained response: the warm path is two hashes plus a map lookup.
    pub fn measure_all(&mut self, format_json: &str, items_json: &str) -> Result<String, JsValue> {
        let key = fnv1a64_update(fnv1a64(format_json.as_bytes()), items_json.as_bytes());
        if let Some(hit) = self.raw_hits.get(&key) {
            return Ok(hit.clone());
        }
        let format: MeasureFormat = serde_json::from_str(format_json)
            .map_err(|fault| error(format!("format is not a measure format: {fault}")))?;
        let items: Vec<MeasureItem> = serde_json::from_str(items_json)
            .map_err(|fault| error(format!("items are not measure items: {fault}")))?;
        let results = self
            .measure
            .measure_all(&format, &items)
            .map_err(|fault| error(format!("measurement failed: {fault}")))?;
        let calibration = self.measure.calibration();
        let encoded = serde_json::to_string(&serde_json::json!({
            "results": results,
            "calibration": calibration,
        }))
        .map_err(|fault| error(format!("cannot encode results: {fault}")))?;
        if self.raw_hits.len() >= RAW_CACHE_MAX
            && let Some(old) = self.raw_order.pop_front()
        {
            self.raw_hits.remove(&old);
        }
        self.raw_order.push_back(key);
        self.raw_hits.insert(key, encoded.clone());
        Ok(encoded)
    }

    /// Compile a source string with JSON inputs into a reusable document.
    ///
    /// The string is the entry document at `main.typ`.
    pub fn compile(&self, source: &str, inputs_json: &str) -> Result<CompiledDoc, JsValue> {
        self.compile_with("main.typ", Some(source), inputs_json)
            .map_err(error)
    }

    /// Compile an overlay file as the entry document, with JSON inputs (`sys.inputs`).
    ///
    /// `entry_path` names a file added with `add_source`; relative imports and includes in it
    /// resolve from its own directory. The path is matched with or without the leading slash. Fails, naming the
    /// path, when no source was added there; the check runs before the name can become a Typst file id.
    pub fn compile_entry(
        &self,
        entry_path: &str,
        inputs_json: &str,
    ) -> Result<CompiledDoc, JsValue> {
        self.compile_entry_checked(entry_path, inputs_json)
            .map_err(error)
    }

    fn compile_entry_checked(
        &self,
        entry_path: &str,
        inputs_json: &str,
    ) -> Result<CompiledDoc, String> {
        // Typst interns every distinct entry name into a process-global table of 65,535 file ids, and
        // panics when it is full. A name that was never added must be refused here, before anything
        // turns it into a file id, so a host cannot exhaust the table (or trap) with arbitrary names.
        if !self.overlays.iter().any(|(path, overlay)| {
            same_path(path, entry_path) && matches!(overlay, Overlay::Source(_))
        }) {
            return Err(format!("entry {entry_path} was not added with add_source"));
        }
        self.compile_with(entry_path, None, inputs_json)
    }

    fn compile_with(
        &self,
        entry: &str,
        entry_source: Option<&str>,
        inputs_json: &str,
    ) -> Result<CompiledDoc, String> {
        let inputs = parse_map(inputs_json)?;
        let mut request = CompileRequest::new(entry.to_owned());
        if let Some(source) = entry_source {
            request = request.source_file(entry.to_owned(), source.to_owned());
        }
        for (path, overlay) in &self.overlays {
            request = match overlay {
                Overlay::Source(content) => request.source_file(path.clone(), content.clone()),
                Overlay::Binary(bytes) => request.binary_file(path.clone(), bytes.clone()),
            };
        }
        request = request.inputs(inputs);
        let document = self
            .typesetter
            .compile(request)
            .map(|output| output.document)
            .map_err(|fault| format!("compilation failed: {fault}"))?;
        Ok(CompiledDoc {
            typesetter: Arc::clone(&self.typesetter),
            document,
        })
    }
}

impl Ctyp {
    /// `add_package` for Rust callers: package-relative paths and their bytes.
    ///
    /// On error the runtime keeps the packages it had.
    pub fn add_package_files(&mut self, spec: &str, files: PackageFiles) -> crate::Result<()> {
        let parsed = spec
            .parse::<typst::syntax::package::PackageSpec>()
            .map_err(|reason| crate::files::invalid_package(spec, reason))?
            .to_string();
        let mut packages = self.packages.clone();
        match packages.iter_mut().find(|(known, _)| *known == parsed) {
            Some(slot) => slot.1 = files,
            None => packages.push((parsed, files)),
        }
        self.typesetter = Arc::new(build_typesetter(&packages, self.fixed_clock)?);
        self.packages = packages;
        Ok(())
    }
}

/// The files of a package from a JavaScript object: path to `Uint8Array` or string.
#[cfg(target_arch = "wasm32")]
fn package_files(files: &JsValue) -> Result<PackageFiles, JsValue> {
    use wasm_bindgen::JsCast as _;

    let object = files
        .dyn_ref::<js_sys::Object>()
        .filter(|_| files.is_object())
        .ok_or_else(|| error("package files must be an object of path to bytes"))?;
    js_sys::Object::entries(object)
        .iter()
        .map(|entry| {
            let pair = js_sys::Array::from(&entry);
            let path = pair
                .get(0)
                .as_string()
                .ok_or_else(|| error("package file paths must be strings"))?;
            let value = pair.get(1);
            let bytes = if let Some(text) = value.as_string() {
                text.into_bytes()
            } else if let Some(array) = value.dyn_ref::<js_sys::Uint8Array>() {
                array.to_vec()
            } else {
                return Err(error(format!(
                    "package file {path} must be a Uint8Array or a string"
                )));
            };
            Ok((path, bytes))
        })
        .collect()
}

/// Only a JavaScript host can hand over an object; Rust callers use `add_package_files`.
#[cfg(not(target_arch = "wasm32"))]
fn package_files(_files: &JsValue) -> Result<PackageFiles, JsValue> {
    Err(error(
        "add_package needs a JavaScript host; Rust callers use add_package_files",
    ))
}

/// One compiled document: rendered many times without recompiling.
#[wasm_bindgen]
pub struct CompiledDoc {
    typesetter: Arc<Typesetter>,
    document: crate::Document,
}

#[wasm_bindgen]
impl CompiledDoc {
    /// Page count of the compiled document.
    #[must_use]
    pub fn page_count(&self) -> usize {
        self.document.pages().len()
    }

    /// Render one zero-based page to SVG text.
    pub fn svg_page(&self, page: usize) -> Result<String, JsValue> {
        self.typesetter
            .svg_page(&self.document, page)
            .map_err(|fault| error(format!("SVG export failed: {fault}")))
    }

    /// Render all pages into one merged SVG document with `gap_pt` between pages.
    pub fn svg_merged(&self, gap_pt: f64) -> Result<String, JsValue> {
        if !gap_pt.is_finite() || gap_pt < 0.0 {
            return Err(error("SVG gap must be finite and non-negative"));
        }
        Ok(typst_svg::svg_merged(
            &self.document,
            &typst_svg::SvgOptions {
                render_bleed: false,
                pretty: false,
            },
            typst::layout::Abs::pt(gap_pt),
        ))
    }

    /// Export a deterministic PDF (epoch 0).
    pub fn pdf(&self) -> Result<Vec<u8>, JsValue> {
        self.typesetter
            .pdf(&self.document)
            .map_err(|fault| error(format!("PDF export failed: {fault}")))
    }
}

#[cfg(test)]
mod tests {
    use super::Ctyp;

    const MANIFEST: &str =
        "[package]\nname = \"ccvl\"\nversion = \"1.0.0\"\nentrypoint = \"lib.typ\"\n";

    fn ccvl_files() -> Vec<(String, Vec<u8>)> {
        vec![
            ("typst.toml".to_owned(), MANIFEST.as_bytes().to_vec()),
            (
                "lib.typ".to_owned(),
                b"#let greeting(name) = [Hello #name]\n#let answer = 42\n".to_vec(),
            ),
        ]
    }

    /// The consumer order: `add_package`, `add_source`, `compile_entry`.
    pub(super) fn entry_in_subdirectory_with_package_and_relative_import() {
        let mut runtime = Ctyp::open(None).expect("runtime opens on embedded fonts");
        runtime
            .add_package_files("@local/ccvl:1.0.0", ccvl_files())
            .expect("package registers");
        runtime.add_source(
            "/sub/helper.typ".to_owned(),
            "#let tag = \"from-helper\"".to_owned(),
        );
        runtime.add_source(
            "/sub/entry.typ".to_owned(),
            [
                "#import \"@local/ccvl:1.0.0\": greeting, answer",
                "#import \"helper.typ\": tag",
                "#import sys: inputs",
                "#set page(width: 100pt, height: 100pt)",
                "#greeting(inputs.name)",
                "#metadata((answer: answer, tag: tag, name: inputs.name)) <probe>",
                "#pagebreak()",
                "second page",
            ]
            .join("\n"),
        );
        let document = runtime
            .compile_entry("/sub/entry.typ", "{\"name\": \"Ada\"}")
            .expect("entry compiles");
        assert_eq!(document.page_count(), 2);
        let probe = crate::query_json(&document.document, "probe").expect("query succeeds");
        assert_eq!(
            probe,
            [serde_json::json!({"answer": 42, "tag": "from-helper", "name": "Ada"})]
        );
    }

    #[test]
    fn native_entry_in_subdirectory_with_package_and_relative_import() {
        entry_in_subdirectory_with_package_and_relative_import();
    }

    #[test]
    fn correspondence_packages_are_registered_on_open() {
        let runtime = Ctyp::open(None).expect("runtime opens");
        let source = format!(
            "#import \"{}\": *\nok",
            crate::correspondence::typst::spec()
        );
        let document = runtime
            .compile(&source, "{}")
            .expect("the cletter package resolves with no registration");
        assert_eq!(document.page_count(), 1);
    }

    const STYLE_MANIFEST: &str =
        "[package]\nname = \"style\"\nversion = \"1.0.0\"\nentrypoint = \"lib.typ\"\n";

    /// A style package whose entrypoint re-exports the generated `correspondence.typ` and nothing
    /// else, the way a host's style package does.
    fn style_files() -> Vec<(String, Vec<u8>)> {
        vec![
            ("typst.toml".to_owned(), STYLE_MANIFEST.as_bytes().to_vec()),
            (
                "lib.typ".to_owned(),
                b"#import \"correspondence.typ\": *\n".to_vec(),
            ),
        ]
    }

    /// A document that imports the letter rules through the style package, with no import line of
    /// the cletter package (and so no version) of its own.
    const STYLE_DOCUMENT: &str = "#import \"@local/style:1.0.0\": closing\n\
        #metadata(closing(\"de-ch\")) <probe>\n\
        x";

    /// The module arrives through `add_package`: a host's document typesets and reads the letter
    /// rules through its style package, as on the native side.
    pub(super) fn the_correspondence_module_arrives_through_add_package() {
        let mut runtime = Ctyp::open(None).expect("runtime opens");
        runtime
            .add_package_files("@local/style:1.0.0", style_files())
            .expect("a style package that imports correspondence.typ registers");
        let document = runtime
            .compile(STYLE_DOCUMENT, "{}")
            .expect("the document typesets without writing the cletter import itself");
        assert_eq!(document.page_count(), 1);
        let probe = crate::query_json(&document.document, "probe").expect("query succeeds");
        assert_eq!(probe, [serde_json::json!("Freundliche Grüsse")]);
    }

    #[test]
    fn native_the_correspondence_module_arrives_through_add_package() {
        the_correspondence_module_arrives_through_add_package();
    }

    #[test]
    fn add_package_refuses_a_package_that_supplies_the_generated_module() {
        let mut runtime = Ctyp::open(None).expect("runtime opens");
        let mut files = style_files();
        files.push(("correspondence.typ".to_owned(), b"#let own = 1\n".to_vec()));
        let fault = runtime
            .add_package_files("@local/style:1.0.0", files)
            .expect_err("a package must not carry the generated file");
        assert!(
            matches!(fault, crate::Error::GeneratedFile { ref package, path }
                if package == "@local/style:1.0.0" && path == "correspondence.typ"),
            "{fault}"
        );
        // The runtime keeps the packages it had and stays usable.
        runtime
            .add_package_files("@local/style:1.0.0", style_files())
            .expect("a good style package still registers");
        assert_eq!(
            runtime
                .compile(STYLE_DOCUMENT, "{}")
                .expect("compiles")
                .page_count(),
            1
        );
    }

    /// `toml()` and `json()` read the binary overlay: a file added with `add_binary` is data, a
    /// file added with `add_source` is a Typst source and is not.
    pub(super) fn data_files_go_through_add_binary() {
        let document_for = |add: fn(&mut Ctyp)| {
            let mut runtime = Ctyp::open(None).expect("runtime opens");
            add(&mut runtime);
            runtime.compile_with(
                "main.typ",
                Some(
                    "#let t = toml(\"/data.toml\")\n#let j = json(\"/data.json\")\n\
                     #metadata((t.answer, j.answer)) <probe>\nx",
                ),
                "{}",
            )
        };
        let as_binary = document_for(|runtime| {
            runtime.add_binary("/data.toml".to_owned(), b"answer = 42\n".to_vec());
            runtime.add_binary("/data.json".to_owned(), b"{\"answer\": 7}".to_vec());
        })
        .unwrap_or_else(|fault| panic!("data added with add_binary reads: {fault}"));
        assert_eq!(
            crate::query_json(&as_binary.document, "probe").expect("query succeeds"),
            [serde_json::json!([42, 7])]
        );
        let as_source = document_for(|runtime| {
            runtime.add_source("/data.toml".to_owned(), "answer = 42\n".to_owned());
            runtime.add_source("/data.json".to_owned(), "{\"answer\": 7}".to_owned());
        });
        assert!(
            as_source.is_err(),
            "data added with add_source is not read by toml() and json()"
        );
    }

    #[test]
    fn native_data_files_go_through_add_binary() {
        data_files_go_through_add_binary();
    }

    #[test]
    fn compile_entry_error_names_an_entry_that_was_never_added() {
        let runtime = Ctyp::open(None).expect("runtime opens");
        let fault = runtime
            .compile_entry_checked("/missing.typ", "{}")
            .err()
            .expect("a missing entry fails");
        assert!(
            fault.contains("entry /missing.typ was not added with add_source"),
            "{fault}"
        );
    }

    #[test]
    fn compile_entry_error_names_a_binary_entry() {
        let mut runtime = Ctyp::open(None).expect("runtime opens");
        runtime.add_binary("/image.typ".to_owned(), vec![0xff, 0xfe, 1, 2]);
        let fault = runtime
            .compile_entry_checked("/image.typ", "{}")
            .err()
            .expect("a binary entry fails");
        assert!(
            fault.contains("entry /image.typ was not added with add_source"),
            "{fault}"
        );
    }

    #[test]
    fn compile_entry_finds_an_entry_with_or_without_the_leading_slash() {
        let mut runtime = Ctyp::open(None).expect("runtime opens");
        runtime.add_source("/a.typ".to_owned(), "From a".to_owned());
        runtime.add_source("b.typ".to_owned(), "From b".to_owned());
        for entry in ["a.typ", "/a.typ", "b.typ", "/b.typ"] {
            let document = runtime
                .compile_entry_checked(entry, "{}")
                .unwrap_or_else(|fault| panic!("{entry} compiles: {fault}"));
            assert_eq!(document.page_count(), 1);
        }
    }

    /// Entry paths that are not valid virtual paths: they escape the root or hold a backslash.
    pub(super) const INVALID_ENTRIES: [&str; 4] =
        ["../x.typ", "/../x.typ", "a/../../x.typ", "a\\b.typ"];

    #[test]
    fn compile_entry_refuses_an_invalid_entry_path_and_stays_usable() {
        let mut runtime = Ctyp::open(None).expect("runtime opens");
        runtime.add_source("/good.typ".to_owned(), "Good".to_owned());
        for entry in INVALID_ENTRIES {
            let fault = runtime
                .compile_entry_checked(entry, "{}")
                .err()
                .expect("an invalid entry path is refused");
            assert!(fault.contains(entry), "{entry}: {fault}");
            let document = runtime
                .compile_entry_checked("/good.typ", "{}")
                .expect("the runtime still compiles");
            assert_eq!(document.page_count(), 1);
        }
    }

    #[test]
    fn compile_still_compiles_a_source_string() {
        let runtime = Ctyp::open(None).expect("runtime opens");
        let document = runtime.compile("Hello", "{}").expect("compiles");
        assert_eq!(document.page_count(), 1);
    }

    #[test]
    fn add_package_rejects_a_bad_package_and_keeps_the_runtime_usable() {
        let mut runtime = Ctyp::open(None).expect("runtime opens");
        let missing_manifest = vec![("lib.typ".to_owned(), b"#let a = 1".to_vec())];
        assert!(
            runtime
                .add_package_files("@local/ccvl:1.0.0", missing_manifest)
                .is_err()
        );
        assert!(
            runtime
                .add_package_files("not a spec", ccvl_files())
                .is_err()
        );
        runtime
            .add_package_files("@local/ccvl:1.0.0", ccvl_files())
            .expect("a good package still registers");
    }

    #[test]
    fn add_package_replaces_a_package_registered_under_the_same_spec() {
        let mut runtime = Ctyp::open(None).expect("runtime opens");
        runtime
            .add_package_files("@local/ccvl:1.0.0", ccvl_files())
            .expect("first registration");
        let mut changed = ccvl_files();
        changed[1].1 = b"#let answer = 7\n".to_vec();
        runtime
            .add_package_files("@local/ccvl:1.0.0", changed)
            .expect("second registration replaces the first");
        runtime.add_source(
            "/e.typ".to_owned(),
            "#import \"@local/ccvl:1.0.0\": answer\n#metadata(answer) <probe>\nx".to_owned(),
        );
        let document = runtime.compile_entry("/e.typ", "{}").expect("compiles");
        assert_eq!(
            crate::query_json(&document.document, "probe").expect("query"),
            [serde_json::json!(7)]
        );
    }

    #[test]
    fn repeated_overlays_replace_instead_of_accumulating() {
        let mut runtime = Ctyp::open(None).expect("runtime opens on embedded fonts");
        runtime.add_source("/x.typ".to_owned(), "Version one".to_owned());
        runtime.add_source("/x.typ".to_owned(), "Version two".to_owned());
        runtime.add_binary("/x.bin".to_owned(), vec![1, 2, 3]);
        runtime.add_binary("/x.bin".to_owned(), vec![4, 5]);
        let document = runtime
            .compile("#include \"/x.typ\"", "{}")
            .expect("overlay include compiles");
        assert_eq!(document.page_count(), 1);
    }

    #[test]
    fn a_fixed_clock_reaches_the_templates() {
        let source = "#assert(datetime.today().year() == 2023)\nOk";
        let fixed = Ctyp::open(Some(1_700_000_000.0)).expect("runtime opens with a fixed clock");
        assert!(fixed.compile(source, "{}").is_ok());
        assert_eq!(
            super::clock_seconds(1_700_000_000.0).ok(),
            Some(1_700_000_000)
        );
    }

    #[test]
    fn a_fixed_clock_survives_adding_a_package() {
        let mut fixed =
            Ctyp::open(Some(1_700_000_000.0)).expect("runtime opens with a fixed clock");
        fixed
            .add_package_files("@local/ccvl:1.0.0", ccvl_files())
            .expect("package registers");
        let source = "#assert(datetime.today().year() == 2023)\nOk";
        assert!(fixed.compile(source, "{}").is_ok());
    }
}

#[cfg(all(test, target_arch = "wasm32"))]
mod wasm_tests {
    use wasm_bindgen_test::wasm_bindgen_test;

    #[wasm_bindgen_test]
    fn wasm_entry_in_subdirectory_with_package_and_relative_import() {
        super::tests::entry_in_subdirectory_with_package_and_relative_import();
    }

    #[wasm_bindgen_test]
    fn wasm_compile_entry_throws_for_an_entry_never_added() {
        let runtime = super::Ctyp::open(None).expect("opens");
        let thrown = runtime
            .compile_entry("/missing.typ", "{}")
            .err()
            .expect("throws");
        assert!(
            thrown
                .as_string()
                .expect("string error")
                .contains("/missing.typ")
        );
    }

    #[wasm_bindgen_test]
    fn wasm_compile_entry_throws_for_an_invalid_entry_path_and_stays_usable() {
        let mut runtime = super::Ctyp::open(None).expect("opens");
        runtime.add_source("/good.typ".to_owned(), "Good".to_owned());
        for entry in super::tests::INVALID_ENTRIES {
            let thrown = runtime
                .compile_entry(entry, "{}")
                .err()
                .expect("throws, does not trap");
            assert!(thrown.as_string().expect("string error").contains(entry));
            assert_eq!(
                runtime
                    .compile_entry("/good.typ", "{}")
                    .expect("still compiles")
                    .page_count(),
                1
            );
        }
    }

    #[wasm_bindgen_test]
    fn wasm_the_correspondence_module_arrives_through_add_package() {
        super::tests::the_correspondence_module_arrives_through_add_package();
    }

    #[wasm_bindgen_test]
    fn wasm_add_package_from_a_javascript_object_gets_the_correspondence_module() {
        let files = js_sys::Object::new();
        js_sys::Reflect::set(
            &files,
            &"typst.toml".into(),
            &js_sys::Uint8Array::from(
                b"[package]\nname = \"style\"\nversion = \"1.0.0\"\nentrypoint = \"lib.typ\"\n"
                    .as_slice(),
            ),
        )
        .expect("set manifest");
        js_sys::Reflect::set(
            &files,
            &"lib.typ".into(),
            &"#import \"correspondence.typ\": *".into(),
        )
        .expect("set lib");
        let mut runtime = super::Ctyp::open(None).expect("opens");
        runtime
            .add_package("@local/style:1.0.0", files.as_ref())
            .expect("registers from a JavaScript object");
        // A host that also writes the file itself is refused with a string error, and nothing is lost.
        js_sys::Reflect::set(&files, &"correspondence.typ".into(), &"#let own = 1".into())
            .expect("set own module");
        let thrown = runtime
            .add_package("@local/style:1.0.0", files.as_ref())
            .expect_err("throws");
        assert!(
            thrown
                .as_string()
                .expect("string error")
                .contains("correspondence.typ")
        );
        runtime.add_source(
            "/e.typ".to_owned(),
            "#import \"@local/style:1.0.0\": closing\n#metadata(closing(\"de-ch\")) <probe>\nx"
                .to_owned(),
        );
        assert_eq!(
            runtime
                .compile_entry("/e.typ", "{}")
                .expect("typesets without the cletter import line")
                .page_count(),
            1
        );
    }

    #[wasm_bindgen_test]
    fn wasm_data_files_go_through_add_binary() {
        super::tests::data_files_go_through_add_binary();
    }

    #[wasm_bindgen_test]
    fn wasm_add_package_takes_a_javascript_object_of_bytes() {
        let files = js_sys::Object::new();
        js_sys::Reflect::set(
            &files,
            &"typst.toml".into(),
            &js_sys::Uint8Array::from(
                b"[package]\nname = \"ccvl\"\nversion = \"1.0.0\"\nentrypoint = \"lib.typ\"\n"
                    .as_slice(),
            ),
        )
        .expect("set manifest");
        js_sys::Reflect::set(&files, &"lib.typ".into(), &"#let answer = 42".into())
            .expect("set lib");
        let mut runtime = super::Ctyp::open(None).expect("opens");
        runtime
            .add_package("@local/ccvl:1.0.0", files.as_ref())
            .expect("registers from a JavaScript object");
        runtime.add_source(
            "/e.typ".to_owned(),
            "#import \"@local/ccvl:1.0.0\": answer\n#answer".to_owned(),
        );
        assert_eq!(
            runtime
                .compile_entry("/e.typ", "{}")
                .expect("compiles")
                .page_count(),
            1
        );
    }
}
