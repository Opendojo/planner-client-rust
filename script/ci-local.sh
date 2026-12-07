#!/usr/bin/env bash
# Fast local mirror of CI (AGENTS.md §5).
# Default: run every gate. --cargo-only: skip the gates that require
# separately installed CLI tools (cargo-audit, cargo-deny).
set -euo pipefail

cd "$(dirname "$0")/.."

cargo_only=0
case "${1:-}" in
    "")
        ;;
    --cargo-only)
        cargo_only=1
        ;;
    -h | --help)
        printf 'Usage: %s [--cargo-only]\n' "$0"
        printf '  (no args)     run all CI gates locally\n'
        printf '  --cargo-only  skip cargo-audit and cargo-deny\n'
        exit 0
        ;;
    *)
        printf 'unknown option: %s\n' "$1" >&2
        exit 2
        ;;
esac

run() {
    printf '\n==> %s\n' "$*"
    "$@"
}

if (( !cargo_only )); then
    for tool in cargo-audit cargo-deny; do
        if ! command -v "$tool" >/dev/null 2>&1; then
            printf '%s is not installed. Install with e.g.\n' "$tool" >&2
            printf '  cargo binstall cargo-audit cargo-deny\n' >&2
            printf 'or use --cargo-only to skip the supply-chain gates.\n' >&2
            exit 1
        fi
    done
fi

run cargo fmt --all --check
run cargo clippy --all-targets --all-features -- -D warnings
run cargo clippy --all-targets --no-default-features -- -D warnings
run cargo test --all-features
run cargo test --no-default-features
run cargo doc --no-deps --all-features

if (( cargo_only )); then
    printf '\nSkipped cargo-audit / cargo-deny (--cargo-only).\n' >&2
    exit 0
fi

# RUSTSEC-2026-0543: informational "unmaintained" notice for chrono, no fix.
run cargo audit --ignore RUSTSEC-2026-0543
run cargo deny check

printf '\nAll CI gates passed locally.\n'
