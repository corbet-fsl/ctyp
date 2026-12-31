# ctyp

<!-- ccid:security:begin (rendered by ccid render; do not edit by hand) -->
**Security and dependencies:** watched by Renovate (with OSV vulnerability alerts); an update is merged only when its tests pass. See the [security policy](SECURITY.md).
<!-- ccid:security:end -->

`ctyp` is a Typst library for document makers. One crate holds the embedded engine and the document
layer on top of it. It embeds the compiler and selected fonts, renders deterministic PDFs, exposes
Typst metadata queries, raster pages and text measurement, carries the letter rules of business
correspondence, and keeps product-specific document rules out of the engine.

Used by CareerVector, the slide tool and the other document makers of the house.

| Module | What |
|---|---|
| `Typesetter` | **the one entry**: an engine with the document fonts and the correspondence packages registered, extended through its builder (more packages, more fonts, virtual files, a root, limits, the PDF timestamp and creator) |
| `Engine` | the closed engine under it: compile, query and export, for callers that assemble everything themselves |
| `fonts` | the embedded OFL document fonts (`documents()`, `archivo()`) and the `Pack` a typesetter starts with |
| `paper` | `Paper` (A4, A5, US Letter, US Legal): Typst names, mm/pt sizes, locale default |
| `blocks` | the generated correspondence Typst module (`correspondence_module()`) a package of yours imports |
| `correspondence` | the letter rules: salutations, closings, openings, subjects, dates, orthography, signatures (feature `correspondence`, no engine needed; re-exports `cletter`, where the letter rules live) |
| `Layout` | what stands where on the finished pages: labelled elements and runs of text with their boxes, fonts and missing letters (`Engine::layout`) |
| `measure` | measure-v1 text measurement (feature `measure`) |
| `pdf` | deterministic PDF export and locale-identifier normalization (features `pdf`, `pdf-normalize`) |

`ctyp` is the only typesetting crate an application imports. Add the latest compatible release from
crates.io with only the capabilities your application needs:

```toml
[dependencies]
ctyp = { version = "0.2", default-features = false, features = ["document-fonts", "pdf"] }
```

The letter rules alone, without the Typst engine:

```toml
[dependencies]
ctyp = { version = "0.2", default-features = false, features = ["correspondence"] }
```

The default boundary is deliberately closed:

- no Typst executable, system fonts, package downloads, shell, or network;
- filesystem imports stay below one canonical root, including through links;
- Typst package imports are rejected unless the application registers that
  exact package version's files with `EngineBuilder::package`; registered
  packages are served from memory and nothing is ever downloaded;
- warnings fail compilation unless a caller explicitly accepts them;
- paths, sources, assets, fonts, inputs, pages, PDFs, and rasters have finite limits (`Limits`);
- request-scoped file overrides are compiled atomically and then rolled back;
- one engine instance reuses parsed fonts and Typst caches safely;
- PDF timestamps are explicit: the Unix epoch unless the caller sets one.

The library safely constrains I/O capabilities. It does not make hostile Typst programs safe inside
the caller's process: CPU time and memory during a compilation are not bounded, and a template can load
a WebAssembly plugin it builds from bytes. Templates are trusted application code; run untrusted ones in
a separately limited process with OS-enforced CPU, memory, time, and filesystem limits. [SECURITY.md](SECURITY.md)
lists exactly what each limit bounds and what nothing bounds.

```rust
use ctyp::{CompileRequest, PageConstraint, Typesetter};

let typesetter = Typesetter::builder()?
    .pdf_timestamp(0)
    .source("main.typ", "#set text(font: \"Archivo\")\nHello")?
    .build()?;

let output = typesetter.compile(
    CompileRequest::new("main.typ")
        .binary_file("data.json", br#"{"name":"Ada"}"#.to_vec())
        .pages(PageConstraint::Exactly(1)),
)?;

let pdf = typesetter.pdf(&output.document)?;
# Ok::<(), ctyp::Error>(())
```

The builder takes everything an application adds: `font_pack` (the document pack or only Archivo), `fonts`
(your own font bytes after the pack), `package` and `package_with_correspondence` (a Typst package of your own;
the second one also hands it the generated `correspondence.typ` that re-exports the letter rules), `source` and
`binary` (virtual files), `root`, `limits`, `pdf_timestamp` and `fixed_clock` (both in Unix seconds; the second fixes
the date `datetime.today()` gives, on every target: the browser runtime takes it as `new Ctyp(fixedClock)` and the
Python binding as `Engine(fixed_clock=...)`). `fonts::Pack` is `#[non_exhaustive]`; `Pack::Empty` leaves the engine
without an embedded font, for callers that supply all of them.
`pdf_creator` says what made the PDFs, in the `/Creator` of the document information and in `xmp:CreatorTool` of the
XMP metadata: `Some("Invoice Press")` writes that name, `None` writes neither entry, and without the call they name
Typst and its version.
The letter-rules packages are always registered. `Limits` is `#[non_exhaustive]`: start from `Limits::default()`
and set the fields you change. `Engine::builder()` is the engine under it with nothing registered.

Templates can import a published Typst package without network access when
the application supplies its files. A package is identified by its complete
`@namespace/name:version` spec; its `typst.toml` must name the same package
and version and an entrypoint among the supplied files. Paths are
package-relative and normalized, and the usual path, file, and total byte
limits apply when the engine is built. Every other package or version is
still rejected with an error naming its spec.

```rust
use ctyp::{CompileRequest, Typesetter};

let typesetter = Typesetter::builder()?
    .package(
        "@preview/cgrade:0.1.3",
        [
            (
                "typst.toml",
                "[package]\nname = \"cgrade\"\nversion = \"0.1.3\"\nentrypoint = \"typst/grade.typ\"\n",
            ),
            ("typst/grade.typ", "#let format-grade(grade) = [Note #grade]\n"),
        ],
    )?
    .source(
        "main.typ",
        "#import \"@preview/cgrade:0.1.3\": format-grade\n#set text(font: \"Archivo\")\n#format-grade(\"1,7\")",
    )?
    .build()?;

let output = typesetter.compile(CompileRequest::new("main.typ"))?;
# Ok::<(), ctyp::Error>(())
```

## Where things stand on the pages

`layout` walks the finished pages once and reports every labelled element with one box for each page it touches, and
every run of text with its box, its font and the characters that font has no letter for, and on each page the areas of
its links with the address or the point in the document they lead to. The source needs labels and
nothing else: no marks, no wrapper blocks, so asking changes nothing about the pages. It judges nothing; whether a line
is too wide, a table starts too low or a missing letter matters is the caller's decision. All lengths are points from
the top left corner of the page.

```rust
use ctyp::{CompileRequest, Typesetter};

let typesetter = Typesetter::builder()?
    .source(
        "main.typ",
        "#set text(font: \"Archivo\", fallback: false)\n#par[The price is #[1 200 EUR] <price>.]",
    )?
    .build()?;
let output = typesetter.compile(CompileRequest::new("main.typ"))?;
let layout = typesetter.layout(&output.document)?;

// Where is the price?
for at in layout.labelled("price").flat_map(|element| &element.boxes) {
    println!("page {}: {:?}", at.page + 1, at.bounds);
}
// Which letters are missing, and in which font?
for run in layout.pages.iter().flat_map(|page| &page.text) {
    for c in &run.missing {
        println!("{} has no {c:?}", run.font_family);
    }
}
# Ok::<(), ctyp::Error>(())
```

Typst carries a label to the pages for what it lays out as an element: a paragraph written `#par[..] <p>`, content in
brackets (`#[..] <s>`, also inside a sentence, where it may still break over lines), headings, lists, tables and cells
(`#table.cell[..] <c>`), figures, pictures, blocks, boxes, footnotes and metadata. A label after a bare string
(`#"word" <w>`) or after plain markup text is not carried. The box of a `block` or `box` is its whole frame; of
anything else, what it draws. What a running header labels is one element on every page. The walk is bounded by
`Limits::max_layout_items`.

## Faults as data

The sentence in `Error::Compile` is for a person. `compile_diagnosed` compiles the same request, gives the same result,
and hands every error and warning over in parts as well: message, file, line and column, Typst's hints, and the calls,
show rules, imports and includes that led there, from the innermost out. So a fault inside a function of yours also
names the line that called it.

```rust
use ctyp::{CompileRequest, Typesetter};

let typesetter = Typesetter::builder()?
    .source("main.typ", "#let share(n) = 100 / n\n#share(0)")?
    .build()?;
let diagnosis = typesetter.compile_diagnosed(CompileRequest::new("main.typ"));

// Where is the fault?
for fault in &diagnosis.faults {
    let lines = fault.at.iter().chain(fault.calls.iter().filter_map(|call| call.at.as_ref()));
    for at in lines {
        println!("{}: {}:{:?}:{:?}", fault.message, at.file, at.line, at.column);
    }
}
assert!(diagnosis.result.is_err());
# Ok::<(), ctyp::Error>(())
```

Feature flags keep consumers lean (all but `conformance` and `wasm` are on by
default):

- `correspondence`: the letter rules (`correspondence`) and `paper`, without the Typst engine;
- `engine`: the closed Typst engine (`Engine`, the compile types, `Document`,
  `query_json`, `blocks`, `Error`); every feature below turns it on;
- `document-fonts`: the complete document pack plus an Archivo-only subset, and `Typesetter`;
- `format`: Typstyle source formatting;
- `measure`: the measure-v1 text measurement client;
- `conformance`: the frozen measure-v1 request vectors and a decoder;
- `pdf`: deterministic PDF export;
- `pdf-normalize`: locale-identifier normalization of exported PDFs;
- `raster`: RGBA page rendering;
- `svg`: SVG page export;
- `wasm`: the browser and Node package (`js/ctyp`, npm `@corbet-labs/ctyp`): the engine, measurement and exports. It
  does not offer the letter rules; they exist in the Rust crate only.

The crate is pure Rust at runtime and tested on Linux, macOS, and Windows. It
does not require a Typst installation or discover fonts from the host.

`Engine::compile_tracked` returns a `CompileReport` containing the usual
compilation `result` and its filesystem `dependencies`, including attempted
reads when compilation fails. Watchers can follow transitive Typst imports,
data and image reads without parsing source or guessing file extensions.
Reports retain lexical paths and allowed canonical targets for symlink changes,
and remain separate across cached or concurrent compilations. A failed path
may be missing or point outside the permitted root; watchers must apply the
same root boundary before reading it. Caller-supplied virtual files and font
bytes remain the caller's own dependencies. Attempted-path reports contain at
most twice `Limits::max_files` plus one final path for failure recovery; many
symlink aliases can exhaust this budget even when sharing a canonical target.

Developer and CI checks share `bash scripts/ci.sh all`. Individual targets are
`quality`, `test`, `python`, `javascript`, and `license`. Forgejo Actions runs
them through `.ci/ccid.toml`. `rust-toolchain.toml` selects the moving stable
channel; the Cargo `rust-version` field records minimum compatibility, not an
exact compiler pin. Shared commands use the caller's compiler and print its
actual version; they do not install anything. Python checks need Python 3.11+
and uv; JavaScript checks use Bun and the committed dependency lock. These
commands never publish. JavaScript checks use a temporary source copy so
installed dependencies and generated assets do not enter the Rust package.
`CI_LINKER=mold` opts into an already installed mold linker.
Integration contracts share one test executable to avoid repeatedly linking
the embedded compiler; their individual tests and the library unit tests remain
independent checks.

The release is the Forgejo release flow; see [RELEASING.md](RELEASING.md).
