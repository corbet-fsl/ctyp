# Changelog

All notable changes to `ctyp` are documented here. The project follows
Semantic Versioning. The entries headed `ctypst` belong to the former `ctypst`
crate, which `ctyp` absorbed in 0.2.0.

## Unreleased

## 0.4.1

- **`TextRun::words`: where each word of a run stands on the page.** In a justified line the spaces are wider than the
  font has them, so a caller that lays words of its own over a drawn page (to select or search them in a browser) cannot work
  the places out from the box of the run. Nothing changes for a caller that does not read it.

## 0.4.0

Breaking changes, each with what to do:

- **The letter rules live in `cletter` 0.6.0 again; `ctyp` depends on `cletter` instead of carrying a copy.**
  `cletter = "0.6.0"` is an optional dependency behind the `correspondence` feature, and `ctyp::correspondence`
  re-exports it unchanged (including `@preview/cletter:0.6.0` and its family Typst packages). The copied source,
  tables, Typst files, copied vectors and LGPL licence files are removed; `serde` and `serde_json` move to the
  `engine` feature. `ctyp::CLETTER_VERSION` remains gone.
- **`Typesetter::pdf(document)` and `Typesetter::pdf_normalized(document)` take no timestamp.** Set it once with
  `TypesetterBuilder::pdf_timestamp(source_date_epoch)` (the Unix epoch by default); `typesetter.engine().pdf(document,
  epoch)` is the explicit form.
- **`Limits` has a new field, `max_svg_bytes`, and is now `#[non_exhaustive]`.** A struct literal, with or without
  `..Limits::default()`, no longer compiles outside the crate: write `let mut limits = Limits::default(); limits.max_pages =
  4096;`. A limit added later no longer breaks a caller.
- **`blocks::with_correspondence_packages` is no longer public.** `Typesetter::builder()` registers the letter-rules packages;
  `blocks::correspondence_module()` stays for a package of yours that imports them.
- **`Error` has two new variants, `GeneratedFile` and `InvalidClock`** (a package supplied a file `ctyp` generates; a fixed
  clock is a time Typst cannot read a date from).
- **`fonts::Pack` is `#[non_exhaustive]`** (it is new in this release, so now is the free moment): a `match` on it needs a
  wildcard arm.
- **The npm and JSR package no longer offers the letter rules.** The `./correspondence` subpath and the dependency on
  `@corbet-labs/cletter` (`package.json`, `jsr.json`, `bun.lock`), the gate `scripts/correspondence.mts` and the release tool's
  check for them are gone, and so are the browser runtime's exports `normalizeLocaleId`, `opening`, `subject`, `salutation`,
  `closing`, `applyOrtho`, `paperForLocale` and `ctypVersions()`. The letter rules are in the Rust crate
  (`ctyp::correspondence`); the published versions of `@corbet-labs/cletter` and of `@corbet-labs/ctyp` 0.2.x remain.
- **Wasm face: `Ctyp.add_package` gives every package the generated `correspondence.typ`, as native
  `package_with_correspondence` does.** A style package writes `#import "correspondence.typ": *` and reaches the letter rules
  without naming the version of `@preview/cletter`, so a host keeps no copy of that version. A package that already supplies a
  file named `correspondence.typ` is now refused, as on the native side, with an error naming the package and the path (the
  runtime keeps the packages it had): a host that wrote that file itself drops it.
- **The browser runtime and the Python binding build through `Typesetter`**, so Typst code they compile can import the
  letter-rules package; the Python `Engine(fonts=[...])` still compiles with exactly the fonts it is given.

Added:

- `Engine::layout` and `Typesetter::layout`: one walk over the finished pages that reports every labelled element with a
  box for each page it touches and every run of text with its box, baseline, font (family, weight, style, size), text and the
  characters the font lacks, in points, and the areas of every link with its address or target point
  (`LayoutPage::links`, `PageLink`, `LinkTarget`). A source needs no position marks and no wrapper blocks for it. New types
  `Layout`, `LayoutPage`, `Element`, `PageBox`, `Rect`, `TextRun` and `FontStyle`, all `#[non_exhaustive]`; a new limit,
  `Limits::max_layout_items` (2 000 000), bounds the walk with `Error::Limit`. Not offered by the browser runtime and
  the Python binding.
- `Engine::compile_diagnosed` and `Typesetter::compile_diagnosed`: the result of `compile_tracked` with every error and
  warning as data beside it (`Diagnosis::faults`): message, file, line, column, hints and the call sites from the
  innermost out. New types `Diagnosis`, `Fault`, `FaultSeverity`, `SourcePlace`, `CallSite` and `CallKind`, all
  `#[non_exhaustive]`. `compile`, `compile_tracked` and the text of `Error` are unchanged. Not offered by the browser
  runtime and the Python binding.
- `TypesetterBuilder::pdf_creator(Option<&str>)`: the creator written into the typesetter's PDFs (document information
  and XMP). `Some(name)` writes the name, `None` writes no creator; without the call it is Typst and its version, as
  before. `Engine::pdf` is unchanged. Not offered by the browser runtime and the Python binding.
- **`TypesetterBuilder` is the one complete entry for a document engine**: `font_pack(fonts::Pack)` (the document pack, only
  Archivo, or `Pack::Empty` for none), `package_with_correspondence(spec, files)` (a package of your own that also gets the
  generated `correspondence.typ`), `fixed_clock(i64)` and `pdf_timestamp`, besides `root`, `fonts`, `source`, `binary`,
  `package` and `limits`.
- `EngineBuilder::fixed_clock(i64)`: the date `datetime.today()` gives, from Unix seconds like the PDF timestamp, the same on
  every target; a time outside the years -9999 to 9999 is refused when the engine is built. Without it the system clock is
  read, as before. The browser runtime takes it as an optional argument, `new Ctyp(fixedClock)` (a number of whole seconds;
  `new Ctyp()` is unchanged), and the Python binding as `Engine(fixed_clock=...)`.
- `fonts::Pack`.
- `Limits::max_svg_bytes`: bounds one exported SVG page with `Error::Limit`. It is unbounded (`usize::MAX`) until the
  application sets it; no other default changed.
- Wasm docs: `add_source` pins Typst sources; the data files a document reads with `toml()` and `json()` go through
  `add_binary`. Wasm32 tests pin both.

Changed:

- SECURITY.md states exactly what each limit bounds and what nothing bounds (CPU time, memory during compilation, pages before
  the page limit, WebAssembly plugins built from bytes).
- README and ARCHITECTURE name no product but one line of the README. The typst-parity fixtures are renamed (`dense-en`,
  `dense-de-ch`, `letter-en`, `letter-de-ch`) and their text is invented: same structure, same word lengths and capitalisation,
  same accented letters in the same places, same page counts; all their render digests are regenerated.

## 0.3.0

Added:

- **Wasm face: `Ctyp.add_package(spec, files)`**: registers a Typst package (`files` is an object of
  package-relative path to `Uint8Array` or string) so `#import "@local/name:1.0.0"` resolves in later
  compilations. A spec registered twice is replaced. The runtime builds a new engine on each call, so register
  every package before the first compile; documents compiled earlier keep working.
- **Wasm face: the correspondence packages (cletter, cnice, cdate, cink) are registered at `Ctyp.open()`**, the
  same set `Typesetter` registers on the native side. Browser hosts need no registration for them.
- **Wasm face: `Ctyp.compile_entry(entryPath, inputsJson)`**: compiles a file added with `add_source` as the entry
  document, so relative imports and includes resolve from its directory and `sys.inputs` come from the given
  object. `compile(source, inputs)` is unchanged. Order for a host: `add_package`, `add_source`, `compile_entry`.

Fixed:

- **`Engine::compile` refuses an entry path that is not a valid virtual path** (`../x.typ`, `/../x.typ`,
  `a/../../x.typ`, a backslash) with `Error::InvalidVirtualPath` naming the path. typst-as-lib panics on such a
  path, which poisoned the engine and trapped the Wasm runtime; `Ctyp.compile_entry` reaches it with a
  host-supplied name.

Changed (breaking):

- **`Engine::rasterize(document, page, pixel_per_pt)` and `Typesetter::rasterize(...)` take the scale.** The
  old two-argument form is gone, not kept beside it; it always rendered at 2 px/pt, so pass `2.0` for the same
  pixels. The scale must be finite and within `MIN_PIXEL_PER_PT..=MAX_PIXEL_PER_PT` (0.25..=8.0), else the new
  `Error::PixelPerPt`; the page is still bounded by `Limits::max_raster_pixels`. Same input gives the same bytes.

## 0.2.1

Added:

- **npm and JSR `@corbet-labs/ctyp/correspondence`**: the letter rules for JavaScript and TypeScript, the same
  facade the crate has as `ctyp::correspondence`. It re-exports everything `@corbet-labs/cletter` exports,
  unchanged, so an application depends on `@corbet-labs/ctyp` alone (the package now depends on
  `@corbet-labs/cletter` `^0.5.1`). The root entry point stays the measurement adapter and does not load the
  letter rules. Replace `import ... from '@corbet-labs/cletter'` with `import ... from
  '@corbet-labs/ctyp/correspondence'` and drop the `@corbet-labs/cletter` dependency.
- `js/ctyp/scripts/correspondence.mts`, part of the `javascript` check and of the release build: it checks the
  manifests, the export map, that every cletter export is re-exported as the same binding and the answers of
  the names an application uses. The release build and the `javascript` check also refuse an npm archive
  without the subpath.

The crate is unchanged apart from its version; 0.2.1 keeps the crate, the npm and JSR packages and the Python
binding on one version, as the release flow requires.

## 0.2.0

`ctyp` is the one typesetting crate: the only one an application imports. Breaking changes, each with what
to do:

- **`ctypst` is part of `ctyp`.** The engine, fonts, measurement, browser package and Python binding of
  `ctypst` 0.3.7 live in `ctyp`, next to `paper`, `blocks`, `correspondence`, `Typesetter` and PDF
  normalization. Replace `ctypst::` with `ctyp::` and drop the `ctypst` dependency; the API is otherwise
  unchanged.
- **`ctyp` is the facade for `cletter` too.** Depend on `ctyp` and use `ctyp::correspondence` (all of
  `cletter`, with cnice, cdate and cink) instead of depending on `cletter`. `ctyp::CLETTER_VERSION` names the
  version it carries.
- **New features `engine` and `correspondence`.** `correspondence` is the letter rules and `paper` alone,
  without the Typst engine: `ctyp = { version = "0.2", default-features = false, features =
  ["correspondence"] }`. `engine` is the closed Typst engine (`Engine`, `EngineBuilder`, `CompileRequest` and
  the other compile types, `Document`, `query_json`, `blocks`, `Error`); every other feature turns it on.
  With `default-features = false` and no features the crate is now empty: name the features you use.
- **`fonts`, `Typesetter` and `TypesetterBuilder` need `document-fonts`** (in `ctyp` 0.1 they were always
  present).
- **The default features are everything but `conformance` and `wasm`**: `correspondence`, `engine`,
  `document-fonts`, `format`, `measure`, `pdf`, `pdf-normalize`, `raster` and `svg` (`ctyp` 0.1 had `pdf`,
  `pdf-normalize`, `svg` and `measure`).
- **`ctyp::pdf` needs only `pdf`**; `pdf-normalize` adds the locale-identifier normalization.
- **The measurement protocol is `ctyp-measure-v1`** (query label `<ctyp-measure-v1>`, virtual paths under
  `/ctyp/`) and the font manifest `ctyp-fonts-v1`. Requests that name `ctypst-measure-v1` are refused, on
  purpose: no compatibility path. Results are unchanged; cache keys change once with the program text.
- **`CTYPST_VERSION` is gone**; `ctypVersions` in the browser package reports `ctyp` and `cletter`.
- **Package names:** npm and JSR `@corbet-labs/ctyp` (was `@corbet-labs/ctypst`), Python `ctyp`.

Fixed:

- WebAssembly builds read the time for `datetime.today()` from JavaScript's `Date.now()`. typst-as-lib 0.18 reads
  the system clock on every compile, which panics on wasm32 ("time not implemented on this platform"); every
  browser measurement and compile failed with it.
- The Python binding's lock file carries the wasm32 clock dependencies (`cargo --locked` refused it).

## ctypst 0.3.7

- Readable Typst diagnostics: compilation and warning failures now report each diagnostic's message with
  its file and 1-based line (for example `assertion failed: ... (main.typ:2)`) instead of the `Debug`
  rendering of the whole diagnostic list. Other error kinds keep their existing text.

## ctypst 0.3.6

- New `conformance` feature: `ctypst::conformance` exposes the measure-v1 request vectors (shipped in
  the package) decoded into typed vectors.

## ctypst 0.3.5

- Republish: the 0.3.3 and 0.3.4 npm packages lacked their Wasm files; no code or behavior
  change.

## ctypst 0.3.4

- Republish: 0.3.3's npm package lacked its Wasm files (`wasm/web`, `wasm/nodejs`); no code
  or behavior change from 0.3.3.

## ctypst 0.3.3

- Add `EngineBuilder::package` to register an exact
  `@namespace/name:version` Typst package from application-supplied files.
  Registered packages resolve offline from memory, including their
  `typst.toml` entrypoint and binary assets; their manifest, normalized paths,
  and existing path, file, and total byte limits are checked at build time.
  Unregistered packages and versions remain rejected and nothing is
  downloaded.

## ctypst 0.3.2

- Add `Engine::compile_tracked` and `CompileReport` for per-compilation
  filesystem dependencies, including failed reads and symlink names, without
  changing the existing `compile` interface or document output.

- Ship TypeScript declarations alongside sources so consumers typecheck
  without repository configuration, and publish the API to JSR.
- Add Python bindings (`ctypst` on PyPI track): measurement, compilation,
  SVG/PDF export, and queries as a native module with protocol
  conformance tests.

## ctypst 0.3.1

- Shrink the browser WebAssembly build by a quarter with size-tuned
  codegen and `wasm-opt -Oz`; the release gates the artifact on a 25 MiB
  distribution budget.

## ctypst 0.3.0

- Add per-page SVG export behind the `svg` Cargo feature.
- Add the `wasm` Cargo feature: the whole runtime (engine, measurement,
  exporters, embedded fonts) as a `wasm-bindgen` boundary for browsers
  and Node, so every runtime executes the same code.

## ctypst 0.2.0

- Add the versioned measurement protocol (`ctypst-measure-v1`): one shared
  Typst measurement program with structured JSON input, frozen
  cross-runtime conformance vectors, and the canonical font manifest with
  a drift test.
- Add the native measurement adapter behind the `measure` Cargo feature:
  typed requests, result caching with compile-count transparency,
  fail-loud validation, calibration observability, and the frozen UTF-16
  character-budget formula.
- Restore the full document font pack (Archivo, EB Garamond, IBM Plex
  Serif, Source Serif 4): every consumer format needs its family, so the
  single source tree carries all sixteen faces again.

## ctypst 0.1.1

- Reduce the embedded `document-fonts` feature to Archivo Regular, Medium,
  Bold, and Italic.
- Remove the twelve unused font assets from the published crate.

## ctypst 0.1.0

- Introduce reusable embedded Typst compilation with bounded filesystem and
  virtual-file capabilities.
- Add deterministic PDF export, JSON metadata queries, RGBA rasterization, and
  Typstyle formatting behind independent Cargo features.
- Bundle the OFL-licensed Archivo, EB Garamond, IBM Plex Serif, and Source Serif
  4 font families, including an Archivo-only subset for measurement workloads.
- Enforce request-scoped virtual-file rollback, finite resource limits, denied
  package imports, canonical-root containment, and warnings-as-errors defaults.
- Test feature boundaries and native execution on Linux, macOS, and Windows.
