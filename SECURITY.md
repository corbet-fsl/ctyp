# Security model

`ctyp` provides a narrow, deterministic I/O boundary around embedded Typst. It is designed for
applications that own and review their Typst templates while supplying user data as inputs or
virtual files. It is a capability boundary, not an execution sandbox: Typst compilation runs in the
caller's process.

## What the engine bounds

| Surface | What holds | Where |
|---|---|---|
| Files | With no root the engine reads no filesystem file at all. With a root, every read stays below its canonical directory (links included), reads regular files only, and is byte-limited while it happens: per file, in total, in file count and in paths consulted | `src/files.rs` `SafeFsResolver::resolve_bytes` |
| Network, packages | No network client is linked. A package import resolves only to a package the application registered, served from memory; any other spec or version fails with its name; package paths never reach the filesystem or the virtual files | `src/files.rs` `Packages::resolve_binary`, `SafeFsResolver::resolve_bytes` |
| Virtual files | Paths, files, count and total bytes are limited when they are supplied; request overlays are applied atomically and rolled back | `src/files.rs` `VirtualFiles::apply_updates` |
| Fonts | Count, bytes per file and in total, parsed faces; no system fonts | `src/engine.rs` `EngineBuilder::build` |
| Inputs | Count and bytes of `sys.inputs` | `src/engine.rs` `compile_request` |
| Warnings | Fail the compilation unless the caller accepts them | `src/engine.rs` `compile_request` |
| Outputs | Pages, after layout; PDF bytes, after export; SVG bytes per page, after export (it bounds the result, not the memory spent building it; unbounded until set, and the WebAssembly and Python bindings cannot set it); raster pixels, before rendering | `src/engine.rs` `compile_request`, `check_pdf_size`, `check_svg_size`, `check_raster_size` |
| Layout walk | `Engine::layout` counts every item of the pages it visits and every box it widens, and stops at `max_layout_items`; it bounds the time and the memory of the walk, not of the compilation before it | `src/layout.rs` `Walker::charge` |
| Recursion and loops | Typst's own fixed caps: call depth 80, show-rule depth 64, layout depth 72, 10 000 iterations of one `while` loop. They are constants of Typst, not settings of `ctyp` | typst-library `engine.rs` `Route`, typst-eval `flow.rs` |

## What nothing bounds

| Surface | Why |
|---|---|
| CPU time | Typst has no interruption point; nested `for` loops are not capped (a 2400 by 2400 loop runs in about two seconds, and the time grows with the product). A time limit on a compilation in this process cannot stop it |
| Memory during compilation | Only inputs and outputs are sized; what a template builds in between is not counted |
| Pages before the page limit | The whole document is laid out first, then the count is checked |
| WebAssembly plugins | Typst's `plugin()` takes raw bytes as well as a path, so a template can build a module inside its own source; no filtering of files can prevent it, and Typst offers no switch |
| One engine for many compilations | Compilations of one engine run one after another under a lock; a long one holds up the rest |
| `datetime.today()` | Returns the real date unless the caller fixes the clock (`EngineBuilder::fixed_clock` and `TypesetterBuilder::fixed_clock` in Unix seconds, the browser runtime's `new Ctyp(fixedClock)` and the Python `Engine(fixed_clock=...)`); a template that prints it is not reproducible otherwise |

Do not compile untrusted template code in a privileged or long-lived process. Put it in a separate
worker with OS-enforced memory, CPU, wall-clock, process, and filesystem limits. A style supplied by
a stranger is template code in this sense. Treat the configured root as non-adversarial during a
compilation; canonical path checks do not promise protection against concurrent filesystem
replacement attacks.

## Limits and their defaults

`Limits::default()` (values are the application's to change; `EngineBuilder::limits` and
`TypesetterBuilder::limits` set them; `Limits` is `#[non_exhaustive]`, so set fields on `Limits::default()`):

| Field | Default | Error |
|---|---|---|
| `max_path_bytes` | 4 KiB | `Error::Limit` |
| `max_files` | 256 | `Error::Limit` |
| `max_file_bytes` | 16 MiB | `Error::Limit` |
| `max_total_bytes` | 64 MiB | `Error::Limit` |
| `max_fonts` | 64 | `Error::Limit` |
| `max_font_bytes` | 16 MiB | `Error::Limit` |
| `max_total_font_bytes` | 64 MiB | `Error::Limit` |
| `max_inputs` | 256 | `Error::Limit` |
| `max_input_bytes` | 2 MiB | `Error::Limit` |
| `max_pages` | 32 | `Error::PageCount` |
| `max_pdf_bytes` | 64 MiB | `Error::Limit` |
| `max_raster_pixels` | 20 000 000 | `Error::Limit` |
| `max_svg_bytes` | unbounded (`usize::MAX`) | `Error::Limit` |
| `max_layout_items` | 2 000 000 | `Error::Limit` |

A limit hit during a compilation (files, bytes, paths consulted) reaches the caller as a Typst
diagnostic inside `Error::Compile`, because Typst reports it through the file it could not read.

Typst packages are never downloaded. Registered package files are trusted application code, like
templates: review them as such.

Report suspected vulnerabilities privately to the repository owner through
GitHub's private vulnerability reporting. Do not include personal data or
other secrets in a public issue.

<!-- ccid:security:begin (rendered by ccid render; do not edit by hand) -->
## How dependencies and security fixes are handled

- Dependencies are checked by [Renovate](https://docs.renovatebot.com/), with vulnerability alerts from [OSV](https://osv.dev/).
- Updates are grouped, and a group is merged into the primary branch only when its tests are green; a red update is not merged and stays visible as an issue until it is fixed.
- Renovate's dependency dashboard issue lists every pending, blocked and merged update.

## Copies run no CI

This repository may be mirrored to other forges. The copies run no CI: everything is built and tested once, on the primary forge, so a copy never produces a different result and no compute is spent twice. Releases, where a project has them, are built there and published to the copies.

## Reporting a problem

Open an issue in this repository's issue tracker on the forge you are using. On a public GitHub copy where private vulnerability reporting is enabled, use the Security tab and choose "Report a vulnerability" instead. Describe the impact; leave out working exploit details from a public issue.
<!-- ccid:security:end -->
