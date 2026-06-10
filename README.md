# 4x4 / 6-piece Chinese Checkers Table 1 Reproduction

This repository contains a minimal Rust reproduction for one row of Table 1 in:

Nathan R. Sturtevant, "On Strongly Solving Chinese Checkers", ACG 2019.

It is scoped to the `4x4 / 6-piece` row and the nearby known-answer checks used
to validate the implementation. The goal is to make the discrepancy precise and
easy to inspect.

## Summary

I reproduce:

- all Table 1 position-count denominators,
- the `7x7 / 1-piece`, `7x7 / 2-piece`, and `7x7 / 3-piece` W/D/illegal rows,
- the `4x4 / 6-piece` position count,
- the `4x4 / 6-piece` illegal count.

Under the rule interpretation documented below, I do not reproduce the
`4x4 / 6-piece` W/D split.

```text
Paper Table 1, 4x4 / 6pc:
P1/P2/DRAW/ILLEGAL: 1,205,441 / 1,205,441 / 547,058 / 405,420
start:              P1 Win

This reproduction:
P1/P2/DRAW/ILLEGAL: 1,436,159 / 1,436,159 / 85,622 / 405,420
start:              P1 Win
```

The illegal count matches exactly, but the local solve has many fewer draws.

## Quick Run

Requirements:

- Rust toolchain with Cargo.

Run the full check:

```bash
bash run_repro.sh
```

On my machine this takes under a minute. The slowest step is the independent
forward-graph verifier for `4x4 / 6pc`.

## Extended Known-Answer Run

The default script keeps the reproduction quick. The same code also reproduces
the published `7x7 / 3-piece` row, but that run is substantially slower. To run
the full known-answer ladder plus the `4x4 / 6pc` mismatch check:

```bash
bash run_extended_repro.sh
```

This runs:

- `7x7 / 1pc` with published-row assertion and fixed-point audit,
- `7x7 / 2pc` with published-row assertion and fixed-point audit,
- `7x7 / 3pc` with published-row assertion and fixed-point audit,
- the default `4x4 / 6pc` mismatch checks.

The saved `7x7 / 3pc` output in `outputs/7x7-3pc-control.txt` took about 15
minutes including audit on my machine.

## Individual Commands

Fast known-answer control:

```bash
cargo run --release --bin solve_v0 -- \
  --board-size 7 \
  --pieces 2 \
  --expect-published \
  --audit
```

Longer known-answer control:

```bash
cargo run --release --bin solve_v0 -- \
  --board-size 7 \
  --pieces 3 \
  --expect-published \
  --audit
```

Illegal-count gate:

```bash
cargo run --release --bin illegal_counts -- \
  --board-size 4 \
  --pieces 6 \
  --include-def3
```

Fast solver:

```bash
cargo run --release --bin solve_v0 -- \
  --board-size 4 \
  --pieces 6 \
  --include-def3 \
  --audit
```

Independent verifier:

```bash
cargo run --release --bin solve_forward_graph
```

The independent verifier builds explicit reverse adjacency from forward legal
moves, avoiding the fast predecessor generator used by `solve_v0`. It gives the
same local row:

```text
P1/P2/DRAW/ILLEGAL: 1,436,159 / 1,436,159 / 85,622 / 405,420
forward edges:      25,490,724
```

## Rule Interpretation Used

Position count:

```text
positions(m, k) = 2 * C(m^2, k) * C(m^2 - k, k)
```

For `4x4 / 6pc`, this is:

```text
2 * C(16, 6) * C(10, 6) = 3,363,360
```

`4x4 / 6pc` board indexing:

```text
        0   1   2   3
      4   5   6   7
    8   9  10  11
  12  13  14  15
```

Goals:

```text
P1 goal: 7, 10, 11, 13, 14, 15
P2 goal: 0, 1, 2, 4, 5, 8
```

The six-piece Def 3 shortcut used here:

```text
P1 goal blocked if:
  tip 15 is empty
  cells 14, 13, 11, 7 are occupied by P2

P2 goal blocked if:
  tip 0 is empty
  cells 1, 2, 4, 8 are occupied by P1
```

Illegal states are removed from the legal move graph. Moves leading to illegal
states are not counted as legal children.

## Saved Outputs

Selected saved outputs are in `outputs/`:

- `7x7-2pc-control.txt`
- `7x7-3pc-control.txt`
- `4x4-6pc-illegal-count.txt`
- `4x4-6pc-solve-v0.txt`
- `4x4-6pc-forward-graph.txt`
- `def3-oracle-probe.txt`
- `movegen-path-probe.txt`

## What Would Help

The most useful comparison point would be the original source code, run output,
or implementation notes for the `4x4 / 6-piece` Table 1 row, especially around
terminal-state handling, Def 3, and illegal-state propagation.
