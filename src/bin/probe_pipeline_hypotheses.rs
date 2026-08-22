//! Test two pipeline-convention hypotheses for the published 4x4 / 6pc row:
//! (1) depth truncation: a solve stopped after D retrograde layers labels
//!     slower wins as draws;
//! (2) reachable-only counting: decisive labels only for states reachable
//!     from the start, everything else reported as a draw.
//! Both mechanisms preserve the published signature (equal P1/P2 wins,
//! start still a P1 win, illegal count unchanged, draws inflated).

use cc_1v1_v0::{forward_reachable, solve_with_rules, RuleSet, LOSS, WIN};

const PUBLISHED_DECISIVE: usize = 2 * 1_205_441;
const PUBLISHED_DRAWS: usize = 547_058;

fn main() {
    let rules = RuleSet::WITH_DEF3;
    let result = solve_with_rules(4, 6, rules).expect("solve failed");
    let placements = result.values.len() / 2;
    let p1_wins = |rank: usize, value: u8| {
        let turn = rank / placements;
        (turn == 0 && value == WIN) || (turn == 1 && value == LOSS)
    };

    println!("Pipeline-hypothesis probe: 4x4 / 6pc + Def 3 (strict movement)");
    println!("{}", "=".repeat(72));
    println!(
        "local row: P1 {} / P2 {} / D {} / I {}",
        result.player1_wins, result.player2_wins, result.draws, result.illegal
    );
    println!(
        "published: P1 1205441 / P2 1205441 / D {PUBLISHED_DRAWS} / I 405420  (decisive {PUBLISHED_DECISIVE})"
    );

    // --- Hypothesis 1: depth truncation ---
    let max_depth = result
        .depths
        .iter()
        .filter(|&&d| d != u16::MAX)
        .max()
        .copied()
        .unwrap_or(0) as usize;
    let mut per_depth = vec![0usize; max_depth + 1];
    for (rank, &d) in result.depths.iter().enumerate() {
        if d != u16::MAX {
            debug_assert!(result.values[rank] == WIN || result.values[rank] == LOSS);
            per_depth[d as usize] += 1;
        }
    }
    println!();
    println!("H1: depth truncation (cumulative decisive states by retrograde depth)");
    println!("max retrograde depth: {max_depth}");
    let mut cumulative = 0usize;
    let mut h1_hit = None;
    let mut closest: (usize, usize) = (0, usize::MAX);
    for (d, &n) in per_depth.iter().enumerate() {
        cumulative += n;
        let gap = cumulative.abs_diff(PUBLISHED_DECISIVE);
        if gap < closest.1 {
            closest = (d, gap);
        }
        if cumulative == PUBLISHED_DECISIVE {
            h1_hit = Some(d);
        }
    }
    match h1_hit {
        Some(d) => {
            // Verify the full published row under truncation at depth d.
            let mut p1 = 0usize;
            let mut p2 = 0usize;
            for (rank, &depth) in result.depths.iter().enumerate() {
                if depth != u16::MAX && (depth as usize) <= d {
                    if p1_wins(rank, result.values[rank]) {
                        p1 += 1;
                    } else {
                        p2 += 1;
                    }
                }
            }
            let start_depth = result.depths[result
                .values
                .iter()
                .position(|_| false)
                .unwrap_or(0)];
            let _ = start_depth;
            println!("*** EXACT HIT at depth {d}: truncated split P1 {p1} / P2 {p2} ***");
        }
        None => {
            let mut cum = 0usize;
            println!("no exact cumulative hit; closest at depth {} (off by {})", closest.0, closest.1);
            println!("cumulative around the closest depth:");
            for (d, &n) in per_depth.iter().enumerate() {
                cum += n;
                if d + 3 >= closest.0 && d <= closest.0 + 3 {
                    println!("  depth <= {d:>3}: {cum:>9} decisive  (target {PUBLISHED_DECISIVE})");
                }
            }
        }
    }

    // --- Hypothesis 2: reachable-only counting ---
    let reachable = forward_reachable(4, 6, rules).expect("reachability failed");
    let total_reachable = reachable.iter().filter(|&&r| r).count();
    let mut reach_p1 = 0usize;
    let mut reach_p2 = 0usize;
    let mut reach_draws = 0usize;
    let mut reach_decisive = 0usize;
    for (rank, &value) in result.values.iter().enumerate() {
        if !reachable[rank] {
            continue;
        }
        match value {
            WIN | LOSS => {
                reach_decisive += 1;
                if p1_wins(rank, value) {
                    reach_p1 += 1;
                } else {
                    reach_p2 += 1;
                }
            }
            _ => reach_draws += 1,
        }
    }
    let legal_total = result.values.len() - result.illegal;
    println!();
    println!("H2: reachable-only counting (forward BFS from the start)");
    println!("reachable states:            {total_reachable}");
    println!("reachable decisive:          {reach_decisive}  (target {PUBLISHED_DECISIVE})");
    println!("reachable P1/P2/D:           {reach_p1} / {reach_p2} / {reach_draws}");
    println!(
        "draws if unreachable => draw: {}  (target {PUBLISHED_DRAWS})",
        legal_total - reach_decisive
    );
    if reach_decisive == PUBLISHED_DECISIVE {
        println!("*** EXACT HIT: reachable decisive equals the published decisive count ***");
    }

    // --- Combined: truncation within the reachable set ---
    let mut cum = 0usize;
    let mut per_depth_reach = vec![0usize; max_depth + 1];
    for (rank, &d) in result.depths.iter().enumerate() {
        if d != u16::MAX && reachable[rank] {
            per_depth_reach[d as usize] += 1;
        }
    }
    let mut h3_hit = None;
    let mut closest3: (usize, usize) = (0, usize::MAX);
    for (d, &n) in per_depth_reach.iter().enumerate() {
        cum += n;
        let gap = cum.abs_diff(PUBLISHED_DECISIVE);
        if gap < closest3.1 {
            closest3 = (d, gap);
        }
        if cum == PUBLISHED_DECISIVE {
            h3_hit = Some(d);
        }
    }
    println!();
    println!("H1 x H2: truncation within the reachable set");
    match h3_hit {
        Some(d) => println!("*** EXACT HIT at depth {d} within reachable set ***"),
        None => println!(
            "no exact hit; closest at depth {} (off by {})",
            closest3.0, closest3.1
        ),
    }
}
