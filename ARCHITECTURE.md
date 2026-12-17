# ctyp architecture

Status: the native engine, the measurement protocol with its Rust and npm adapters, the font pack, the
letter rules and the one-call `Typesetter` exist in this repository. What a consumer still has to
migrate is recorded in the consumer's own repository, not here.

## 1. What ctyp is

One crate, one version, two artifacts cut from the same tag:

| Artifact | Holds |
|---|---|
| Rust crate `ctyp` | the closed Typst engine, the `Typesetter` entry, the document fonts, paper sizes, the letter rules (feature `correspondence`), measurement, PDF, SVG and raster export |
| npm and JSR package `@corbet-labs/ctyp` | the Typst-WASM adapter, the measurement program, protocol types, the font manifest and font files, the WebAssembly build of the engine, and the `./correspondence` subpath (today a re-export of the published `@corbet-labs/cletter` package; see below) |

Features keep a consumer lean; `correspondence` needs no Typst engine, every other feature turns the
engine on (`Cargo.toml`, README).

## 2. Layers of the crate

```text
ctyp/
├── src/
│   ├── correspondence/           the letter rules: Rust functions, locale tables, Typst package
│   │   ├── mod.rs                locale resolution, opening, subject, orthography, advisories
│   │   ├── typst.rs              the letter-rules package and its family, as embedded data
│   │   ├── letter.typ            the Typst module (reads the same tables as the Rust code)
│   │   └── tables/*.json         ONE copy of each table
│   ├── engine.rs, files.rs       the closed engine and its capability-limited files
│   ├── config.rs                 Limits, requests, diagnostics policy
│   ├── typesetter.rs             the one entry a document maker uses
│   ├── blocks.rs                 the generated correspondence module a package of yours imports
│   ├── fonts.rs                  the embedded document fonts and the Pack a typesetter starts with
│   ├── paper.rs                  paper sizes
│   ├── pdf.rs, pdf_normalize.rs, svg.rs, raster.rs   exports
│   └── measure.rs                Rust adapter of the measurement protocol, feature = "measure"
├── typst/measure-v1.typ          the one measurement implementation
├── protocol/measure-v1/          schema, conformance requests, canonical outputs
├── js/ctyp/                      Typst-WASM adapter and packaged assets
├── bindings/python/              Python binding
├── fonts/                        manifest and canonical font bytes
└── tests/                        engine, package, typesetter, measurement and conformance contracts
```

`Typesetter` is the one entry. It is an `Engine` with the document fonts and the correspondence
packages already registered, and its builder takes everything an application adds: the font pack
(document pack or Archivo only), fonts of its own, Typst packages (also with the generated
`correspondence.typ` that re-exports the letter rules), virtual files, a filesystem root, the limits,
the PDF timestamp and a fixed clock for `datetime.today()`. An application does not assemble an
`Engine` for a document; ctyp's own browser runtime and Python binding build through it.
`Engine::builder()` is the engine under it with nothing registered.

The letter rules have one source in this repository for Rust and Typst. The Rust functions and the Typst
module read the same two table files; no table is generated into a second committed copy. Every
conformance vector is replayed through the Rust functions (`tests/correspondence.rs`) and asserted inside the
Typst package (`tests/correspondence_typst.rs`).

The npm `./correspondence` subpath is not on that source yet: it still re-exports the published
`@corbet-labs/cletter` package. The Rust side of its replacement exists: the feature `wasm_correspondence`
builds the letter rules alone (no engine, no fonts) as a small WebAssembly boundary
(`src/correspondence/wasm.rs`: the names of the rules in camelCase, strings in and out, structured results as
JSON text). The release tool has to build it as the second artefact of the npm package, and `js/ctyp` has to wrap it,
before the dependency on `@corbet-labs/cletter` can go.

## 3. Measurement: one semantic implementation

Typst measurement is central document infrastructure. It has one semantic implementation, not several
implementations kept approximately equivalent by fixtures. `ctyp` is the source of truth for:

- the product-neutral Typst measurement program;
- its versioned request and result protocol;
- the document font pack and its manifest;
- the native Rust adapter;
- the Typst-WASM adapter used by browser and Node runtimes; and
- cross-runtime conformance.

Consumers own only the translation between their model and the shared protocol, plus their own
policy. A consumer MUST NOT generate its own measurement program, reproduce calibration or line
derivation, or define a parallel cache-key contract.

This unifies semantics, not compiler technology. Native applications use the Rust Typst engine; the
browser uses Typst WASM. Both execute the same versioned Typst program and exchange the same data
shape. A hosted compiler service consumes the same released assets and takes part in
compiler-version conformance; it is not a separate measurement API.

The architecture does not centralize product templates, a consumer's tree serializer, its document
rules, output storage, or UI behavior. It also does not claim to sandbox hostile Typst programs
(see [SECURITY.md](SECURITY.md)) or move unique code merely to make a consumer repository smaller.

### Data flow

```text
consumer model
    │ consumer-owned mapping
    ▼
measure-v1 request data
    │ Rust or Typst-WASM adapter
    ▼
measure-v1.typ in the runtime VFS
    │ one compile + metadata query
    ▼
typed measure-v1 results
    │ consumer-owned policy
    ▼
overflow indicator, document gate, or advice
```

The request is data, not generated Typst source. Raw text and identifiers are supplied through a
JSON/VFS or system-input channel. `measure-v1.typ` owns the single escaping and supported-markup
policy before creating content, so no host language has its own source builder.

The protocol is product-neutral. A request describes the font, leading, and items to measure. Each
item carries an opaque ID, text, style, available width, and any explicitly defined character-unit
count needed to preserve the v1 character-budget behavior.

The shared result contains the exact common facts consumers need: opaque item ID; natural width in
points; wrapped height in points; derived line count; fill percentage; and the character budget when
requested. Calibration and line derivation execute inside `measure-v1.typ`: repeating four small
calibration measurements on a cache miss is cheaper and safer than maintaining equivalent arithmetic
and calibration state in two host languages.

### Runtime adapters

The Rust adapter lives in this crate behind the `measure` feature. It installs the versioned Typst
asset in the engine's virtual namespace, serializes the request, compiles it, queries
`<ctyp-measure-v1>`, validates every result, and returns typed values. A separate crate would add a
release and dependency boundary without an independent lifecycle.

The npm adapter performs the same transport and validation around Typst.js. It may integrate with an
existing compiler/world instance so the browser keeps its worker, incremental compiler, and font
initialization. It MUST NOT reimplement measurement semantics in TypeScript.

Cache storage is runtime-local because browser and native lifetimes differ. Cache semantics are
shared: key the exact serialized item and relevant format fields; include protocol version, Typst
asset hash, font manifest hash, and compiler version; cache validated results only; treat cache keys
as implementation details, not cross-language behavior vectors.

Missing IDs, duplicate IDs, unknown protocol versions, non-finite dimensions, incomplete query
results, and compiler warnings MUST fail the request. No adapter may silently omit a result or fall
back to another ruler.

## 4. Ownership boundary

| `ctyp` owns | Consumers own |
|---|---|
| Typst measurement mechanics | Mapping their records, nodes and fields to measurement items |
| Safe text-to-content policy | Their ids and the meaning of those ids |
| Calibration and line derivation | Allowed line counts and fill ranges |
| Natural width, wrapped height, fill math | Region, paragraph, and document rules |
| Protocol labels and typed result validation | Failure and advice wording and UI presentation |
| Runtime-neutral conformance vectors | Templates, document wording, and record schemas |
| Font bytes, license metadata, and hashes | Output paths, persistence, publishing, and workflow |
| Engine limits and deterministic PDF export | Semantic PDF checks such as required text or claims |
| The letter rules and their locale tables | Which locale a document is in, and the text around the rules |

A generic numeric comparison would save little code while coupling `ctyp` to a consumer's policy, so
consumer gates stay with the consumer.

### Typst layout helpers

A packing algorithm that needs the active layout context (candidate measurement and packing) stays
entirely Typst-side; it MUST NOT be split into a host candidate generator plus per-candidate Typst
calls. It stays with its consumer while that consumer is its only user. If a second consumer needs the
same exact packing, graduate the complete algorithm unchanged into a separately versioned
`typst/layout-v1.typ` asset and add cross-consumer conformance before migrating either.

The same rule applies to text-layer inspection, byte-reproducibility checks, and semantic PDF
verification: keep them consumer-side until two consumers have the same behavior. Page constraints,
bounded output, and deterministic PDF timestamps already belong to the engine.

## 5. Contracts and versioning

`ctyp` owns one immutable generic contract named `ctyp-measure-v1`. It specifies observable
measurement behavior, not generated source bytes or cache key strings. A behavior change creates
`ctyp-measure-v2`; implementation and performance changes that preserve the vectors remain
v1-compatible. Product contracts remain with their products.

The Typst package of the letter rules is `@preview/cletter`. It keeps its own version line, which
continues the one of the crate it came from (0.6.0 is the first release inside ctyp) and never follows
the version of `ctyp`; a test fails when a file of the package changes without a new entry in its
release table. Its manifest is written from the constants of `src/correspondence/typst.rs`, and its
imports of the family packages are pinned to the versions Cargo resolved.

## 6. Fonts

`fonts/` is the only source tree for the document font bytes. The Rust crate embeds them. The npm
package exposes bundler-friendly font assets and the same manifest. The browser loads package-produced
URLs, and a hosted compiler resolves the package assets at build time.

Consumers may keep their own font selection and fallback policy, and may add fonts beyond the pack
(`TypesetterBuilder::fonts`), but MUST NOT keep copies of the canonical bytes. Legal bundles use the
packaged license and notice data rather than a second font tree. CI compares the Rust and npm
artifact manifests byte for byte.

## 7. Hosted compiler

A hosted compiler is a deployment concern, not another measurement authority: it MUST NOT carry a
measurement implementation of its own. It consumes the exact `@corbet-labs/ctyp` asset version and pins its Typst.js
dependencies exactly. A browser and a hosted compiler should use the same underlying Typst release;
unavoidable runtime version skew is explicit in the conformance matrix and cannot ship when it changes
canonical results.

Do not casually replace a hosted WASM process with an in-process native `ctyp` HTTP server. This crate
constrains I/O but does not sandbox hostile Typst programs. A native hosted service requires separate
OS-enforced CPU, memory, time, and filesystem limits.

## 8. Release gate

Every `ctyp-measure-v1` release runs the same requests through:

1. the Rust adapter with the native Typst engine;
2. the npm adapter with the browser Typst-WASM version; and
3. the npm adapter with a hosted compiler's Typst-WASM version while that version differs.

The gate compares typed results with explicitly documented numeric tolerances. It also verifies that
Rust and npm artifacts contain identical Typst and font hashes. The gate runs in Forgejo Actions
because it spans the complete controlled runtime matrix.

Consumer CI additionally rejects reintroduction of owned implementation names such as a local
measurement source builder, local calibration or line derivation, or a copy of `<ctyp-measure-v1>`.

## 9. What a finished migration looks like

A consumer has migrated when:

- one source-owned measurement Typst program is used by every consumer;
- no consumer implements measurement escaping, calibration, line derivation, or measurement source
  generation;
- no consumer assembles a document engine by hand: it takes a `Typesetter` and adds its own packages,
  fonts and limits to the builder;
- no consumer keeps a copy of the letter rules, their tables or the canonical font bytes;
- every consumer pins released adapters and fails on protocol mismatch; and
- native, browser, and hosted conformance plus the consumer's behavior tests pass.
