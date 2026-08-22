use std::env;
use std::time::Instant;

use cc_1v1_v0::{
    audit_solution_with_rules, export_values_csv, solve_with_rules_and_progress, value_name,
    RuleSet, SolveProgress, SolveResult, WIN,
};

fn main() {
    let args: Vec<String> = env::args().collect();
    let board_size = option_usize(&args, "--board-size").unwrap_or(7);
    let pieces = option_usize(&args, "--pieces").unwrap_or(1);
    let progress_interval = option_usize(&args, "--progress-interval").unwrap_or(0);
    let expect_published = args.iter().any(|arg| arg == "--expect-published");
    let audit = args.iter().any(|arg| arg == "--audit");
    let include_def3 = args.iter().any(|arg| arg == "--include-def3");
    let mut rules = if include_def3 {
        RuleSet::WITH_DEF3
    } else {
        RuleSet::DEF2_ONLY
    };
    rules.lock_own_goal = args.iter().any(|arg| arg == "--lock-own-goal");
    rules.no_return_to_start = args.iter().any(|arg| arg == "--no-return-to-start");
    rules.freeze_goal_triangles = args.iter().any(|arg| arg == "--freeze-goal-triangles");
    rules.allow_null_hop = args.iter().any(|arg| arg == "--allow-null-hop");
    rules.def3_excluded_b_non_tip = option_usize(&args, "--def3-exclude-b").map(|cell| {
        u8::try_from(cell).expect("--def3-exclude-b must be a cell index that fits in u8")
    });
    rules.count_illegal_children = args.iter().any(|arg| arg == "--count-illegal-children");
    rules.count_def3_children = args.iter().any(|arg| arg == "--count-def3-children");
    rules.outside_jump_transit = args.iter().any(|arg| arg == "--outside-jumps")
        || args.iter().any(|arg| arg == "--outside-jumps-anywhere");
    rules.outside_transit_anywhere = args.iter().any(|arg| arg == "--outside-jumps-anywhere");
    rules.outside_transit_goal_side = option_usize(&args, "--outside-goal-side").map(|g| {
        u8::try_from(g).expect("--outside-goal-side must fit in u8")
    });
    let dump_values = option_string(&args, "--dump-values");

    let result =
        solve_with_rules_and_progress(board_size, pieces, rules, progress_interval, |event| {
            if progress_interval > 0 {
                print_progress(event);
            }
        })
        .expect("solve failed");
    let wall_seconds = result.wall_seconds;

    if expect_published {
        assert_published(board_size, pieces, include_def3, &result);
    }

    let audit_seconds = if audit {
        let audit_started = Instant::now();
        let violations = audit_solution_with_rules(board_size, pieces, rules, &result.values, 10)
            .expect("audit failed");
        if !violations.is_empty() {
            panic!("audit violations:\n{}", violations.join("\n"));
        }
        Some(audit_started.elapsed().as_secs_f64())
    } else {
        None
    };

    println!("Rust 1v1 solver_v0 timed run");
    println!("{}", "=".repeat(72));
    println!("instance:                     {board_size}x{board_size} / {pieces}pc");
    println!(
        "Def 3 included:               {}",
        if include_def3 { "yes" } else { "no" }
    );
    println!(
        "move variants:                lock_own_goal={} no_return_to_start={} freeze_goal_triangles={} allow_null_hop={} count_illegal_children={} count_def3_children={} outside_jump_transit={}",
        rules.lock_own_goal,
        rules.no_return_to_start,
        rules.freeze_goal_triangles,
        rules.allow_null_hop,
        rules.count_illegal_children,
        rules.count_def3_children,
        rules.outside_jump_transit
    );
    println!(
        "outside transit mode:         {}",
        if !rules.outside_jump_transit {
            "off".to_string()
        } else if rules.outside_transit_anywhere {
            "anywhere (full adjacency ring)".to_string()
        } else {
            format!(
                "goal areas (side {})",
                rules
                    .outside_transit_goal_side
                    .map(usize::from)
                    .unwrap_or_else(|| cc_1v1_v0::goal_triangle_side(pieces))
            )
        }
    );
    println!(
        "Def 3 excluded B non-tip:      {}",
        rules
            .def3_excluded_b_non_tip
            .map(|cell| cell.to_string())
            .unwrap_or_else(|| "default".to_string())
    );
    println!(
        "states:                       {}",
        format_number(result.values.len() as u128)
    );
    println!(
        "P1_WIN/P2_WIN/DRAW/ILLEGAL:   {} / {} / {} / {}",
        format_number(result.player1_wins as u128),
        format_number(result.player2_wins as u128),
        format_number(result.draws as u128),
        format_number(result.illegal as u128)
    );
    println!(
        "side-to-move WIN/LOSS:        {} / {}",
        format_number(result.side_to_move_wins as u128),
        format_number(result.side_to_move_losses as u128)
    );
    println!(
        "start value:                  {}",
        value_name(result.start_value)
    );
    println!(
        "successors generated:         {}",
        format_number(result.successors_generated_total as u128)
    );
    println!(
        "predecessors generated:       {}",
        format_number(result.predecessors_generated_total as u128)
    );
    println!(
        "queue pops:                   {}",
        format_number(result.queue_pops as u128)
    );
    println!(
        "max queue states:             {}",
        format_number(result.max_queue_states as u128)
    );
    println!(
        "initial scan seconds:         {:.3}",
        result.initial_scan_seconds
    );
    println!(
        "retrograde seconds:           {:.3}",
        result.retrograde_seconds
    );
    println!(
        "finalize seconds:             {:.3}",
        result.finalize_seconds
    );
    println!("wall seconds:                 {wall_seconds:.3}");
    println!(
        "states/second:                {}",
        format_number((result.values.len() as f64 / wall_seconds).round() as u128)
    );
    println!(
        "edges/second:                 {}",
        format_number(
            ((result.successors_generated_total + result.predecessors_generated_total) as f64
                / wall_seconds)
                .round() as u128
        )
    );
    println!(
        "published row checked:        {}",
        if expect_published { "yes" } else { "no" }
    );
    println!(
        "fixed-point audit checked:    {}",
        if audit { "yes" } else { "no" }
    );
    if let Some(audit_seconds) = audit_seconds {
        println!("audit seconds:                {audit_seconds:.3}");
    }
    if let Some(path) = dump_values {
        std::fs::write(&path, &result.values).expect("failed to write values dump");
        println!("values dumped:                {path}");
    }
    if let Some(path) = option_string(&args, "--dump-csv") {
        export_values_csv(board_size, pieces, &result.values, &path)
            .expect("failed to write csv dump");
        println!("csv dumped:                   {path}");
    }
    println!(
        "peak rss:                     {}",
        peak_rss_bytes()
            .map(format_bytes)
            .unwrap_or_else(|| "unknown".to_string())
    );
}

fn option_usize(args: &[String], flag: &str) -> Option<usize> {
    args.windows(2)
        .find(|window| window[0] == flag)
        .map(|window| window[1].parse().expect("invalid integer argument"))
}

fn option_string(args: &[String], flag: &str) -> Option<String> {
    args.windows(2)
        .find(|window| window[0] == flag)
        .map(|window| window[1].clone())
}

fn assert_published(board_size: usize, pieces: usize, include_def3: bool, result: &SolveResult) {
    let expected = match (board_size, pieces, include_def3) {
        (7, 1, false) => (2_304, 2_304, 0, 96, WIN),
        (7, 2, false) => (1_265_851, 1_265_851, 0, 10_810, WIN),
        (7, 3, false) => (279_297_470, 279_297_470, 180_860, 576_840, WIN),
        (4, 6, true) => (1_205_441, 1_205_441, 547_058, 405_420, WIN),
        _ => panic!(
            "no published expectation registered for {board_size}x{board_size}/{pieces}pc with Def 3 included={include_def3}"
        ),
    };
    assert_eq!(result.player1_wins, expected.0);
    assert_eq!(result.player2_wins, expected.1);
    assert_eq!(result.draws, expected.2);
    assert_eq!(result.illegal, expected.3);
    assert_eq!(result.start_value, expected.4);
}

fn print_progress(event: SolveProgress) {
    let rss = peak_rss_bytes()
        .map(format_bytes)
        .unwrap_or_else(|| "unknown".to_string());
    if event.total > 0 {
        println!(
            "[{:8.1}s] {}: {}/{}; queue {}; max queue {}; peak rss {}",
            event.elapsed_seconds,
            event.phase.as_str(),
            format_number(event.current as u128),
            format_number(event.total as u128),
            format_number(event.queue_len as u128),
            format_number(event.max_queue_states as u128),
            rss
        );
    } else {
        println!(
            "[{:8.1}s] {}: processed {}; queue {}; max queue {}; peak rss {}",
            event.elapsed_seconds,
            event.phase.as_str(),
            format_number(event.current as u128),
            format_number(event.queue_len as u128),
            format_number(event.max_queue_states as u128),
            rss
        );
    }
}

#[cfg(unix)]
fn peak_rss_bytes() -> Option<u64> {
    let mut usage = std::mem::MaybeUninit::<libc::rusage>::uninit();
    let rc = unsafe { libc::getrusage(libc::RUSAGE_SELF, usage.as_mut_ptr()) };
    if rc != 0 {
        return None;
    }
    let usage = unsafe { usage.assume_init() };
    let value = usage.ru_maxrss as u64;
    #[cfg(target_os = "macos")]
    {
        Some(value)
    }
    #[cfg(not(target_os = "macos"))]
    {
        Some(value * 1024)
    }
}

#[cfg(not(unix))]
fn peak_rss_bytes() -> Option<u64> {
    None
}

fn format_bytes(bytes: u64) -> String {
    const GIB: f64 = 1024.0 * 1024.0 * 1024.0;
    const MIB: f64 = 1024.0 * 1024.0;
    if bytes as f64 >= GIB {
        format!("{:.2} GiB", bytes as f64 / GIB)
    } else {
        format!("{:.1} MiB", bytes as f64 / MIB)
    }
}

fn format_number(n: u128) -> String {
    let s = n.to_string();
    let mut out = String::with_capacity(s.len() + s.len() / 3);
    for (idx, ch) in s.chars().rev().enumerate() {
        if idx > 0 && idx % 3 == 0 {
            out.push(',');
        }
        out.push(ch);
    }
    out.chars().rev().collect()
}
