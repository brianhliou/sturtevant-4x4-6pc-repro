#!/usr/bin/env bash
set -euo pipefail

echo "== Rust unit tests =="
cargo test

echo
echo "== Known-answer control: 7x7 / 2pc =="
cargo run --release --bin solve_v0 -- \
  --board-size 7 \
  --pieces 2 \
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

echo
echo "== Outside-jump transit variant: 4x4 / 6pc + Def 3 =="
cargo run --release --bin solve_v0 -- \
  --board-size 4 \
  --pieces 6 \
  --include-def3 \
  --outside-jumps \
  --audit

echo
echo "== Outside-jump transit variant, independent verifier =="
cargo run --release --bin solve_forward_graph -- --outside-jumps
