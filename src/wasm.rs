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

use crate::blocks::with_correspondence_packages;
use crate::measure::{MeasureClient, MeasureFormat, MeasureItem, fnv1a64, fnv1a64_update};
use crate::{CompileRequest, Engine, Paper, correspondence};

fn error(message: impl std::fmt::Display) -> JsValue {
    JsValue::from_str(&message.to_string())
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

/// The runtime's engine: the embedded document fonts, the correspondence packages (the same
/// `blocks::with_correspondence_packages` the native `Typesetter` registers) and every package
/// the caller added.
fn build_engine(packages: &[(String, PackageFiles)]) -> crate::Result<Engine> {
    let mut builder =
        with_correspondence_packages(Engine::builder().fonts(crate::fonts::documents()))?;
    for (spec, files) in packages {
        builder = builder.package(spec, files.clone())?;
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
    engine: Arc<Engine>,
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
    /// # Errors
    ///
    /// JavaScript sees a string error when no embedded font parses.
    #[wasm_bindgen(constructor)]
    pub fn open() -> Result<Ctyp, JsValue> {
        let engine = Arc::new(
            build_engine(&[]).map_err(|fault| error(format!("cannot open ctyp: {fault}")))?,
        );
        let measure = MeasureClient::new(crate::fonts::documents())
            .map_err(|fault| error(format!("cannot open measurement: {fault}")))?;
        Ok(Self {
            engine,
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
    /// asset uploads stay bounded.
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
    /// The engine holds its packages from construction, so a registration builds a new engine:
    /// the embedded fonts are parsed again and Typst's compilation cache starts empty. Register
    /// every package before the first compilation. Documents compiled earlier keep the engine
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
            .engine
            .compile(request)
            .map(|output| output.document)
            .map_err(|fault| format!("compilation failed: {fault}"))?;
        Ok(CompiledDoc {
            engine: Arc::clone(&self.engine),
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
        self.engine = Arc::new(build_engine(&packages)?);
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
    engine: Arc<Engine>,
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
        self.engine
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
        self.engine
            .pdf(&self.document, 0)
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
        let mut runtime = Ctyp::open().expect("runtime opens on embedded fonts");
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
        let runtime = Ctyp::open().expect("runtime opens");
        let source = format!(
            "#import \"{}\": *\nok",
            crate::correspondence::typst::spec()
        );
        let document = runtime
            .compile(&source, "{}")
            .expect("the cletter package resolves with no registration");
        assert_eq!(document.page_count(), 1);
    }

    #[test]
    fn compile_entry_error_names_an_entry_that_was_never_added() {
        let runtime = Ctyp::open().expect("runtime opens");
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
        let mut runtime = Ctyp::open().expect("runtime opens");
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
        let mut runtime = Ctyp::open().expect("runtime opens");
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
        let mut runtime = Ctyp::open().expect("runtime opens");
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
        let runtime = Ctyp::open().expect("runtime opens");
        let document = runtime.compile("Hello", "{}").expect("compiles");
        assert_eq!(document.page_count(), 1);
    }

    #[test]
    fn add_package_rejects_a_bad_package_and_keeps_the_runtime_usable() {
        let mut runtime = Ctyp::open().expect("runtime opens");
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
        let mut runtime = Ctyp::open().expect("runtime opens");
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
        let mut runtime = Ctyp::open().expect("runtime opens on embedded fonts");
        runtime.add_source("/x.typ".to_owned(), "Version one".to_owned());
        runtime.add_source("/x.typ".to_owned(), "Version two".to_owned());
        runtime.add_binary("/x.bin".to_owned(), vec![1, 2, 3]);
        runtime.add_binary("/x.bin".to_owned(), vec![4, 5]);
        let document = runtime
            .compile("#include \"/x.typ\"", "{}")
            .expect("overlay include compiles");
        assert_eq!(document.page_count(), 1);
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
        let runtime = super::Ctyp::open().expect("opens");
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
        let mut runtime = super::Ctyp::open().expect("opens");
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
        let mut runtime = super::Ctyp::open().expect("opens");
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

// Correspondence and paper helpers, so a browser host needs no second package for them. wasm-bindgen
// hands optional JavaScript strings over as owned values.

/// JSON `{ctyp}` version record.
#[wasm_bindgen(js_name = ctypVersions)]
#[must_use]
pub fn ctyp_versions() -> String {
    serde_json::json!({
        "ctyp": env!("CARGO_PKG_VERSION"),
    })
    .to_string()
}

/// `correspondence::normalize_locale_id`.
#[wasm_bindgen(js_name = normalizeLocaleId)]
#[must_use]
pub fn normalize_locale_id(input: &str) -> String {
    correspondence::normalize_locale_id(input)
}

/// `correspondence::opening`.
#[wasm_bindgen]
#[must_use]
#[allow(clippy::needless_pass_by_value)]
pub fn opening(locale: &str, name: Option<String>, override_opening: Option<String>) -> String {
    correspondence::opening(locale, name.as_deref(), override_opening.as_deref())
}

/// `correspondence::subject`.
#[wasm_bindgen]
#[must_use]
#[allow(clippy::needless_pass_by_value)]
pub fn subject(locale: &str, title: Option<String>, prefix_override: Option<String>) -> String {
    correspondence::subject(locale, title.as_deref(), prefix_override.as_deref())
}

/// `correspondence::salutation`.
#[wasm_bindgen]
#[must_use]
pub fn salutation(locale: &str, name: &str) -> String {
    correspondence::salutation(locale, name)
}

/// `correspondence::closing`.
#[wasm_bindgen]
#[must_use]
#[allow(clippy::needless_pass_by_value)]
pub fn closing(locale: &str, override_closing: Option<String>) -> String {
    correspondence::closing(locale, override_closing.as_deref()).to_owned()
}

/// `correspondence::apply_ortho`.
#[wasm_bindgen(js_name = applyOrtho)]
#[must_use]
pub fn apply_ortho(locale: &str, text: &str) -> String {
    correspondence::apply_ortho(locale, text)
}

/// Typst paper name for a locale (`us-letter` or `a4`).
#[wasm_bindgen(js_name = paperForLocale)]
#[must_use]
pub fn paper_for_locale(locale: &str) -> String {
    Paper::for_locale(locale).typst_name().to_owned()
}
