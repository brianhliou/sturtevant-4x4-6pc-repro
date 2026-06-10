#!/usr/bin/env bash
set -euo pipefail

echo "== Rust unit tests =="
cargo test

echo
echo "== Published rows: 7x7 / 1pc =="
cargo run --release --bin solve_v0 -- \
  --board-size 7 \
  --pieces 1 \
  --expect-published \
  --audit

echo
echo "== Published rows: 7x7 / 2pc =="
cargo run --release --bin solve_v0 -- \
  --board-size 7 \
  --pieces 2 \
  --expect-published \
  --audit

echo
echo "== Published rows: 7x7 / 3pc =="
cargo run --release --bin solve_v0 -- \
  --board-size 7 \
  --pieces 3 \
  --expect-published \
  --audit

echo
echo "== Illegal-count gate: 4x4 / 6pc + Def 3 =="
cargo run --release --bin illegal_counts -- \
  --board-size 4 \
  --pieces 6 \
  --include-def3

echo
echo "== Fast solver: 4x4 / 6pc + Def 3 =="
cargo run --release --bin solve_v0 -- \
  --board-size 4 \
  --pieces 6 \
  --include-def3 \
  --audit

echo
echo "== Independent forward-graph verifier: 4x4 / 6pc + Def 3 =="
cargo run --release --bin solve_forward_graph
