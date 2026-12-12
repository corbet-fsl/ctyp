# ctyp

<!-- ccid:security:begin (rendered by ccid render; do not edit by hand) -->
**Security and dependencies:** watched by Renovate (with OSV vulnerability alerts); an update is merged only when its tests pass. See the [security policy](SECURITY.md).
<!-- ccid:security:end -->

`ctyp` is the Typst library of our document makers: CareerVector, the slide
tool and anything else that typesets. One crate holds the embedded engine and
the document layer on top of it. It embeds the compiler and selected fonts,
renders deterministic PDFs, exposes Typst metadata queries, raster pages and
text measurement, and keeps product-specific document rules out of the engine.

| Module | What |
|---|---|
| `Engine` | compile, query and export through one closed engine |
| `fonts` | the embedded OFL document fonts (`documents()`, `archivo()`) |
| `paper` | `Paper` (A4, A5, US Letter, US Legal): Typst names, mm/pt sizes, locale default |
| `blocks` | the correspondence Typst module and the in-memory cletter, cnice, cdate and cink packages |
| `correspondence` | all of [cletter](https://git.corbet.ch/corbet-libre/cletter): salutations, closings, openings, subjects, dates, orthography, signatures (feature `correspondence`, no engine needed) |
| `Typesetter` | an engine with the document fonts and the correspondence packages registered |
| `measure` | measure-v1 text measurement (feature `measure`) |
| `pdf` | deterministic PDF export and locale-identifier normalization (features `pdf`, `pdf-normalize`) |

`ctyp` is the only typesetting crate an application imports: depend on it,
not on `cletter`. Add the latest compatible release from crates.io with only
the capabilities your application needs:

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
- paths, sources, assets, fonts, inputs, pages, PDFs, and rasters have finite limits;
- request-scoped file overrides are compiled atomically and then rolled back;
- one engine instance reuses parsed fonts and Typst caches safely;
- PDF timestamps are explicit and default to the Unix epoch.

The library safely constrains I/O capabilities. It does not claim to make
hostile Typst programs safe inside the caller's process: templates are trusted
application code. Run untrusted templates in a separately limited process with
OS-enforced CPU, memory, time, and filesystem limits. See [SECURITY.md](SECURITY.md).

```rust
use ctyp::{CompileRequest, Engine, PageConstraint, fonts};

let engine = Engine::builder()
    .fonts(fonts::documents())
    .source("main.typ", "#set text(font: \"Archivo\")\nHello")?
    .build()?;

let output = engine.compile(
    CompileRequest::new("main.typ")
        .binary_file("profile.json", br#"{"name":"Ada"}"#.to_vec())
        .pages(PageConstraint::Exactly(1)),
)?;

let pdf = engine.pdf(&output.document, 0)?;
# Ok::<(), ctyp::Error>(())
```

Templates can import a published Typst package without network access when
the application supplies its files. A package is identified by its complete
`@namespace/name:version` spec; its `typst.toml` must name the same package
and version and an entrypoint among the supplied files. Paths are
package-relative and normalized, and the usual path, file, and total byte
limits apply when the engine is built. Every other package or version is
still rejected with an error naming its spec.

```rust
use ctyp::{CompileRequest, Engine, fonts};

let engine = Engine::builder()
    .fonts(fonts::documents())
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

let output = engine.compile(CompileRequest::new("main.typ"))?;
# Ok::<(), ctyp::Error>(())
```

Feature flags keep consumers lean (all but `conformance` and `wasm` are on by
default):

- `correspondence`: the letter rules (`correspondence`, `CLETTER_VERSION`) and
  `paper`, without the Typst engine;
- `engine`: the closed Typst engine (`Engine`, the compile types, `Document`,
  `query_json`, `blocks`, `Error`); every feature below turns it on;
- `document-fonts`: the complete document pack plus an Archivo-only subset, and
  `Typesetter`;
- `format`: Typstyle source formatting;
- `measure`: the measure-v1 text measurement client;
- `conformance`: the frozen measure-v1 request vectors and a decoder;
- `pdf`: deterministic PDF export;
- `pdf-normalize`: locale-identifier normalization of exported PDFs;
- `raster`: RGBA page rendering;
- `svg`: SVG page export;
- `wasm`: the browser and Node package (`js/ctyp`, npm `@corbet-labs/ctyp`).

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
