#!/usr/bin/env bash
# Enforce the per-module coverage targets locked in AGENTS.md §11 / §15#9
# (ADR-0005). Run after `cargo llvm-cov --no-report --all-features`.
set -euo pipefail

cd "$(dirname "$0")/.."

# `report` exports coverage collected by the earlier
# `cargo llvm-cov --no-report --all-features` step. There is no `export`
# subcommand in cargo-llvm-cov.
cargo llvm-cov report --lcov --output-path target/coverage.lcov

awk -F: '
  /^SF:/ {
    file = $2
    sub(/^.*src\//, "", file)
    split(file, parts, "/")
    dir = parts[1]
    # src/wire.rs -> "wire"; src/model/task.rs -> "model".
    sub(/\.rs$/, "", dir)
  }
  /^LF:/ { lines[dir] += $2 }
  /^LH:/ { hit[dir] += $2 }
  END {
    n = split("model 80 wire 80 error 70 etag 90 transport 60 client 60 client_builder 70 reqwest_transport 20", target, " ")
    failed = 0
    for (i = 1; i <= n; i += 2) {
      d = target[i]; min = target[i + 1]
      if (lines[d] == 0) {
        printf "coverage: no data for %s\n", d
        failed = 1
        continue
      }
      pct = 100 * hit[d] / lines[d]
      printf "coverage %-18s %.1f%% (min %d%%)\n", d, pct, min
      if (pct + 0.0001 < min) failed = 1
    }
    exit failed
  }
' target/coverage.lcov
