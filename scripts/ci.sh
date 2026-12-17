#!/usr/bin/env bash
# SPDX-FileCopyrightText: 2026 Julian Y. Richard Corbet
# SPDX-License-Identifier: FSL-1.1-ALv2
set -euo pipefail

cd "$(dirname "${BASH_SOURCE[0]}")/.."
ci_root=$PWD
case ${CI_LINKER:-system} in
  system) ;;
  mold)
    ci_mold=$(command -v mold)
    # Nix's linker wrapper prepends flags; -run must reach mold first.
    ci_mold_origin=$(dirname "$(realpath "$ci_mold")")/../nix-support/orig-bintools
    if [[ -f $ci_mold_origin ]]; then
      ci_mold="$(<"$ci_mold_origin")/bin/mold"
    fi
    "$ci_mold" --version
    # Intercept linker execution without invalidating every Cargo fingerprint.
    CI_LINKER=system exec "$ci_mold" -run bash "$ci_root/scripts/ci.sh" "$@"
    ;;
  *)
    printf 'CI_LINKER must be system or mold.\n' >&2
    exit 2
    ;;
esac
# Use the caller's installed compiler. GitHub Actions selects current stable
# with RUSTUP_TOOLCHAIN; the runner supplies its already installed tools.
rust_version() {
  rustc --version --verbose
  cargo --version
}

rust_quality() {
  rust_version
  ci_package_files=$(cargo package --locked --list)
  if printf '%s\n' "$ci_package_files" | grep -E '(^|/)(node_modules|\.venv|__pycache__)/' >/dev/null; then
    printf 'Generated dependencies would enter the crate; use a clean source checkout.\n' >&2
    return 1
  fi
  cargo fmt --check
  cargo fmt --check --manifest-path "$ci_root/tools/release/Cargo.toml"
  cargo clippy --locked --all-targets --all-features -- -D warnings
  cargo clippy --locked --manifest-path "$ci_root/tools/release/Cargo.toml" --target-dir "${CARGO_TARGET_DIR:-$ci_root/target}/release-tool" --all-targets -- -D warnings
  cargo check --locked --no-default-features
  for ci_feature in conformance correspondence document-fonts engine format measure pdf raster svg wasm wasm_correspondence; do
    cargo check --locked --no-default-features --features "$ci_feature"
  done
  # The letter rules alone must not pull the Typst engine (the facade's promise to letter-only users).
  if cargo tree --locked --no-default-features --features correspondence --edges normal --prefix none \
    | grep -E '^typst' >/dev/null; then
    printf 'The correspondence feature alone pulls a typst crate.\n' >&2
    return 1
  fi
  cargo publish --locked --dry-run
}

rust_tests() {
  rust_version
  cargo test --locked --all-features
  cargo test --locked --no-default-features --features correspondence --test correspondence
  cargo test --locked --manifest-path "$ci_root/tools/release/Cargo.toml" --target-dir "${CARGO_TARGET_DIR:-$ci_root/target}/release-tool"
  wasm_tests
}

# The wasm32 face runs in Node through wasm-bindgen-test-runner, which must be the version Cargo.lock names for
# wasm-bindgen. It is installed the way .ci/release-build.sh installs wasm-bindgen-cli (the same package, the
# same cached root), never by hand. The wasm32-unknown-unknown target and node come from the runner image.
wasm_tests() {
  ci_bindgen=$(awk -F'"' '/^name = "wasm-bindgen"$/ {found=1; next} found && /^version = / {print $2; exit}' "$ci_root/Cargo.lock")
  test -n "$ci_bindgen"
  ci_cache_root=${CI_CACHE_ROOT:-${CARGO_HOME:-$HOME/.cache}}
  ci_bindgen_root="$ci_cache_root/release-tools/wasm-bindgen-$ci_bindgen"
  [ -x "$ci_bindgen_root/bin/wasm-bindgen-test-runner" ] \
    || cargo install --locked wasm-bindgen-cli --version "$ci_bindgen" --root "$ci_bindgen_root"
  [ "$("$ci_bindgen_root/bin/wasm-bindgen-test-runner" --version | awk '{print $NF}')" = "$ci_bindgen" ]
  node --version
  CARGO_TARGET_WASM32_UNKNOWN_UNKNOWN_RUNNER="$ci_bindgen_root/bin/wasm-bindgen-test-runner" \
    cargo test --locked --target wasm32-unknown-unknown --no-default-features --features wasm --lib
}

python_checks() (
  cd "$ci_root/bindings/python"
  rust_version
  cargo fmt --check
  cargo clippy --locked --all-targets -- -D warnings
  ci_python=${CI_PYTHON:-python3}
  ci_venv=$(mktemp -d "${TMPDIR:-/tmp}/ctyp-python.XXXXXX")
  trap 'rm -rf -- "$ci_venv"' EXIT
  uv venv --python "$ci_python" "$ci_venv"
  uv pip install --python "$ci_venv/bin/python" 'maturin==1.15.0' 'pytest==9.1.1'
  # shellcheck source=/dev/null # The virtual environment creates this file.
  source "$ci_venv/bin/activate"
  python --version
  maturin develop --locked
  pytest tests/ -q
)

javascript_checks() (
  # Keep generated assets and installed dependencies out of the source package.
  ci_js_workspace=$(mktemp -d "${TMPDIR:-/tmp}/ctyp-javascript.XXXXXX")
  trap 'rm -rf -- "$ci_js_workspace"' EXIT
  tar --exclude=.git --exclude=target --exclude=node_modules --exclude=.venv \
    --exclude=dist --exclude='*.tgz' --exclude="${ci_js_workspace##*/}" \
    -cf - . | tar -C "$ci_js_workspace" -xf -
  ci_js_root=$ci_js_workspace
  cd "$ci_js_root/js/ctyp"
  bun --version
  bun install --frozen-lockfile
  cargo run --quiet --locked --manifest-path "$ci_root/tools/release/Cargo.toml" --target-dir "${CARGO_TARGET_DIR:-$ci_root/target}/release-tool" -- versions "$ci_js_root"
  bash scripts/sync-assets.sh
  bun ./node_modules/typescript/bin/tsc --noEmit -p tsconfig.json
  bun scripts/conformance.mts
  bun scripts/correspondence.mts
  ci_pack_dir=$ci_js_workspace/packed
  mkdir "$ci_pack_dir"
  bun pm pack --destination "$ci_pack_dir" >/dev/null
  test "$(tar tzf "$ci_pack_dir"/*.tgz | grep -c '\.ttf$')" = 16
  # The correspondence subpath ships as source and as declarations, and the archive's manifest names it.
  ci_pack_listing=$(tar tzf "$ci_pack_dir"/*.tgz)
  printf '%s\n' "$ci_pack_listing" | grep -qx 'package/src/correspondence.ts'
  printf '%s\n' "$ci_pack_listing" | grep -qx 'package/dist/correspondence.d.ts'
  tar xzOf "$ci_pack_dir"/*.tgz package/package.json | grep -q '"./correspondence"'
)

license_checks() {
  # shellcheck source=scripts/existing-tool-path.sh
  source "$ci_root/scripts/existing-tool-path.sh"
  ctyp_use_existing_lint_tools reuse
  reuse lint
}

case ${1:-all} in
  quality) rust_quality ;;
  test) rust_tests ;;
  python) python_checks ;;
  javascript) javascript_checks ;;
  license) license_checks ;;
  all) license_checks; rust_quality; rust_tests; python_checks; javascript_checks ;;
  *) printf 'usage: bash scripts/ci.sh [all|quality|test|python|javascript|license]\n' >&2; exit 2 ;;
esac
