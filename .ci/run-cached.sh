#!/usr/bin/env bash
# Execute the manifest's selected checks with content-keyed result reuse.
set -euo pipefail
exec 2>&1
: "${CCID_BIN:?Missing verified ccid job runtime}"
: "${CI_COMMIT_SHA:?Missing verified source revision}"
: "${CI_REPOSITORY_URL:?Missing canonical repository identity}"
: "${CHECKS:?Missing declared check selection}"
if [ "$CHECKS" != "quality,test,python,javascript,license,portable-paths" ]; then
  echo "CHECKS must be exactly 'quality,test,python,javascript,license,portable-paths', got: $CHECKS" >&2
  exit 2
fi
cache_root=${CI_CACHE_ROOT:-${CARGO_HOME:-}}
[[ $cache_root = /* ]] || { echo 'An absolute persistent CI_CACHE_ROOT or CARGO_HOME is required' >&2; exit 2; }
namespace=$(printf '%s' "$CI_REPOSITORY_URL" | sha256sum | cut -c1-24)
state="$cache_root/ccid-cached/$namespace"
toolchains=${CI_TOOLCHAIN_ROOT:-$cache_root/ccid-cached/toolchains}
[[ $toolchains = /* ]] || { echo 'CI_TOOLCHAIN_ROOT must be absolute' >&2; exit 2; }
mkdir -p "$state" "$toolchains"
exec 9>"$state/lock"
flock -w "${CI_TIMEOUT:-2700}" 9
mkdir -p "$state/moon-cache/hashes" "$state/moon-cache/outputs" "$state/moon-home"
mkdir -p .moon/cache
# Tool installation is an explicit part of this job, in persistent CI storage.
# Pinned nixpkgs b7c2ada (narHash-pinned): bun 1.3.13 matches
# ci.yml oven-sh/setup-bun bun-version 1.3.13 exactly; python313 3.13.14
# matches ci.yml setup-python 3.13 major; reuse-action is
# fsfe/reuse-action@676e2d5... (v6.0.0) whose Dockerfile is FROM fsfe/reuse:6
# (floating major-6, not a package pin) — runner supplies nix reuse 6.2.0
# (pinned 6.x) and probes `reuse --version`, the `reuse lint` gate itself is
# the requirement; actionlint/shellcheck provide release-guards lint tools
# (verify itself uses reuse only, guards stay separate).
# The uv here only answers the python check's cache_tools; the exact CI uv is installed by scripts/ci.sh python.
tool_source=github:NixOS/nixpkgs/b7c2ada94fe99c15b0dbcf4d11fd7850b957a436?narHash=sha256-IItrdb7Puk05RqOBWZYFC5X6Wl1sJmCfh5MWVHw5iMM=
tool_paths=$(nix build --no-link --print-out-paths "$tool_source#moon" "$tool_source#proto" "$tool_source#bun" "$tool_source#nodejs" "$tool_source#reuse" "$tool_source#actionlint" "$tool_source#shellcheck" "$tool_source#python313" "$tool_source#uv")
for path in $tool_paths; do PATH="$path/bin:$PATH"; done
export PROTO_HOME="$toolchains/proto" RUSTUP_HOME="$toolchains/rustup"
shared_cargo_home=${CARGO_HOME:-}
export CARGO_HOME="$toolchains/cargo" MOON_HOME="$state/moon-home"
export PROTO_AUTO_CLEAN=false PROTO_TELEMETRY=false PROTO_YES=true
export RUSTUP_INIT_SKIP_PATH_CHECK=yes RUSTUP_TOOLCHAIN=stable
export PATH="$(dirname "$CCID_BIN"):$CARGO_HOME/bin:$PROTO_HOME/shims:$PROTO_HOME/bin:$PATH"
export CI_JOBS="${CI_JOBS:-2}" CARGO_BUILD_JOBS="${CI_JOBS:-2}"
export RUST_TEST_THREADS="${CI_TEST_THREADS:-2}"
export RUSTUP_TOOLCHAIN=stable
# Shared-first toolchain lock: jobs share a provisioned toolchain and take
# exclusive only to provision missing pieces. Same lock file, so old
# whole-job-exclusive runners interoperate (they just serialize).
TOOLCHAIN_LOCK_FILE="$toolchains/install.lock"
TOOLCHAIN_LOCK_TIMEOUT="${CI_TIMEOUT:-2700}"
TOOLCHAIN_WANT_NIGHTLY=0
TOOLCHAIN_WASM_TARGETS="stable:wasm32-unknown-unknown"
# shellcheck source=toolchain-lock.sh
source "$(dirname "${BASH_SOURCE[0]}")/toolchain-lock.sh"
toolchain_ensure
cargo_bin=$("$CARGO_HOME/bin/rustup" which --toolchain stable cargo)
test -x "$cargo_bin"
export PATH="$(dirname "$cargo_bin"):$PATH"
export CCID_SOURCE_REVISION="$CI_COMMIT_SHA"
"$CCID_BIN" render --repo "$PWD" --check
proto --version
moon --version
rustc -vV
cargo --version
bun --version
python3 --version
reuse --version
actionlint --version
shellcheck --version
# portable-paths judges tracked file names: run fresh; the others are cached.
"$CCID_BIN" cached --repo "$PWD" --check quality
test -s ".ccid/results/quality.jsonl"
"$CCID_BIN" cached --repo "$PWD" --check test
test -s ".ccid/results/test.jsonl"
"$CCID_BIN" cached --repo "$PWD" --check python
test -s ".ccid/results/python.jsonl"
"$CCID_BIN" cached --repo "$PWD" --check javascript
test -s ".ccid/results/javascript.jsonl"
"$CCID_BIN" cached --repo "$PWD" --check license
test -s ".ccid/results/license.jsonl"
"$CCID_BIN" check --repo "$PWD" --check portable-paths
