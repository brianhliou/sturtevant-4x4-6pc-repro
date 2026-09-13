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

Update 2026-08-21: the reproduction now also implements a candidate rule
variant allowing jump chains to transit empty cells outside the board
(`--outside-jumps`). Under the readings implemented here it does not close
the gap; see "Outside-Jump Transit Variant" below.

## Quick Run

Requirements:

- Rust toolchain with Cargo.

Run the full check:

```bash
bash run_repro.sh
```

On my machine this takes about two minutes. The slowest steps are the two
independent forward-graph verifier runs for `4x4 / 6pc` (strict and
`--outside-jumps`).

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

## Outside-Jump Transit Variant (2026-08-21)

Some Chinese Checkers implementations allow a jump chain to pass through the
empty goal areas of absent players: the jumping piece may temporarily land
outside the regular board area, as long as it finishes on the regular board.
That is a plausible source of rule divergence between independent
implementations, so it is implemented here as a variant to test.

Implemented on both `solve_v0` and `solve_forward_graph`, in two modes:

- `--outside-jumps`: jump chains may land on empty cells inside the four
  unused goal-area triangles of the generalized star (the literal
  "empty goal area" reading) and continue jumping from there; only on-board
  cells are legal final landings. `--outside-goal-side <g>` overrides the
  triangle side (default: the smallest triangle holding the piece count,
  side 3 for 6 pieces).
- `--outside-jumps-anywhere`: transit may use any empty cell hex-adjacent to
  the board, a strict superset of the goal-area reading.

Since every jumped-over piece is on-board, every reachable off-board transit
cell is exactly one hex step outside the board, so the depth-1 adjacency ring
covers the option regardless of how deep the off-board goal areas are. On the
4x4 board the two modes are provably move-equivalent: each ring cell outside
the star touches the board at exactly one cell, so a chain entering it can
only bounce straight back. A unit test checks this on sampled states, and
both modes solve to identical rows.

Result (fixed-point audited; independently confirmed by the forward-graph
verifier, 26,032,980 forward edges):

```text
4x4 / 6pc + Def 3 + outside jumps:
P1/P2/DRAW/ILLEGAL: 1,431,719 / 1,431,719 / 94,502 / 405,420
start:              P2 win (side to move loses)
```

This moves the draw count only slightly (85,622 -> 94,502), far from the
published 547,058, and flips the start value away from the published P1 win.

Known-answer controls with the option enabled:

- `7x7 / 1pc`: published row still passes under every mode.
- `7x7 / 2pc`: published row still passes under every mode. The option is
  genuinely active there (under anywhere transit, 11,678 extra forward edges
  and 3,218 of 2,542,512 state values flip WIN/LOSS), but the flips cancel in
  aggregate and the published row is unchanged.
- `7x7 / 3pc`: this row discriminates. P1 wins by variant:

```text
strict (option off):   279,297,470   = published row, exact
goal areas, side 2:    279,297,842   (+372)
goal areas, side 3:    279,301,753   (+4,283)
anywhere (full ring):  279,292,046   (-5,424)
```

So under every reading of the option implemented here, the published
`7x7 / 3pc` row is reproduced only with the option off, and enabling the
option does not reproduce the `4x4 / 6pc` row either. An implementation whose
transit geometry differs from all three readings above could of course behave
differently; the per-state tables below are provided to make any such
comparison exact.

Run:

```bash
cargo run --release --bin solve_v0 -- \
  --board-size 4 --pieces 6 --include-def3 --outside-jumps --audit

cargo run --release --bin solve_forward_graph -- --outside-jumps
```

## Convention Sweep

To bound the space of interpretation differences, all 160 combinations of the
implemented conventions were solved on `4x4 / 6pc + Def 3`: five transit
geometries (off, goal areas with triangle side 1/2/3, anywhere) crossed with
{lock-own-goal, no-return-to-start, allow-null-hop, count-illegal-children,
count-def3-children}. Results: `outputs/convention-sweep.csv`; regenerate
with `bash run_convention_sweep.sh` (~15 minutes).

No combination reproduces the published row. Only four combinations keep the
published P1-win start value (all with transit off), and among those the
maximum draw count is the strict baseline's 85,622 — every variant that
raises draws above baseline also loses the P1-win start, while the published
row has 547,058 draws with a P1-win start.

## Pipeline-Hypothesis Probe

The mismatch signature (equal P1/P2 wins, start value preserved, illegal
count unchanged, wins converted to draws) is also what certain solving
pipeline conventions would produce, so two were checked directly against the
local table (`cargo run --release --bin probe_pipeline_hypotheses`):

- Depth truncation: no retrograde-depth cutoff yields the published decisive
  count 2,410,882 (closest is depth 11, off by 26,012; the full solve
  converges at depth 38).
- Reachable-only counting: 2,937,780 of 3,363,360 states are reachable from
  the start; reachable decisive is 2,852,158, not 2,410,882. (All 85,622
  local draws are reachable, and the reachable set is exactly
  P1/P2-symmetric.)

Neither, nor their combination, matches the published row.

## Per-State Value Tables

The full solved table for the mismatched row is enumerable and shipped, so an
exact state-level diff is possible against any other implementation:

- `outputs/4x4-6pc-values-strict-def3.csv.gz` — strict rules
- `outputs/4x4-6pc-values-outside-jumps.csv.gz` — outside-jump option enabled

One line per state, all 3,363,360, keyed by the position itself so no ranking
code is needed to join on it:

```text
rank,turn(0 = P1 to move),p1_mask_hex,p2_mask_hex,value
0,0,003f,0fc0,L
```

Bit `i` of a mask is cell `i` in the board diagram above; the value is W/L/D
from the side to move's perspective, I = illegal. Regenerate with
`solve_v0 ... --dump-csv <path>`, or dump the raw rank-ordered byte table with
`--dump-values` and compare two tables state-by-state with the `diff_values`
binary (it buckets divergences by class and renders the first divergent
boards).

## Saved Outputs

Selected saved outputs are in `outputs/`:

- `7x7-2pc-control.txt`
- `7x7-3pc-control.txt`
- `4x4-6pc-illegal-count.txt`
- `4x4-6pc-solve-v0.txt`
- `4x4-6pc-forward-graph.txt`
- `4x4-6pc-outside-jumps-solve-v0.txt`
- `4x4-6pc-outside-jumps-forward-graph.txt`
- `convention-sweep.csv`
- `def3-oracle-probe.txt`
- `movegen-path-probe.txt`

## What Would Help

The most useful comparison points, in order:

1. The `4x4 / 6pc` and `7x7 / 3pc` rows from the original solver with the
   outside-jump option toggled on and off — whichever of the rows above they
   land on localizes the difference immediately.
2. Any per-state dump of the original `4x4 / 6pc` solve, in any format keyed
   by position; the tables and `diff_values` here turn that into an exact
   divergence census.
3. The original source code, run output, or implementation notes for the
   `4x4 / 6-piece` row, especially around terminal-state handling, Def 3, and
   illegal-state propagation.

## License

MIT.
