use std::env;
use std::time::Instant;

use cc_1v1_v0::count_illegal_states;

fn main() {
    let args: Vec<String> = env::args().collect();
    let board_size = option_usize(&args, "--board-size").unwrap_or(4);
    let pieces = option_usize(&args, "--pieces").unwrap_or(6);
    let include_def3 = args.iter().any(|arg| arg == "--include-def3");

    let started = Instant::now();
    let result =
        count_illegal_states(board_size, pieces, include_def3).expect("illegal count failed");
    let wall_seconds = started.elapsed().as_secs_f64();

    println!("Rust v0 Sturtevant illegal-count run");
    println!("{}", "=".repeat(72));
    println!("instance:             {board_size}x{board_size} / {pieces}pc");
    println!(
        "states:               {}",
        format_number(result.states as u128)
    );
    println!(
        "Def 2:                {}",
        format_number(result.def2 as u128)
    );
    println!(
        "Def 3 only:           {}",
        format_number(result.def3_only as u128)
    );
    println!(
        "total illegal:        {}",
        format_number(result.total as u128)
    );
    println!(
        "Def 3 included:       {}",
        if include_def3 { "yes" } else { "no" }
    );
    println!("wall seconds:         {wall_seconds:.3}");
}

fn option_usize(args: &[String], flag: &str) -> Option<usize> {
    args.windows(2)
        .find(|window| window[0] == flag)
        .map(|window| window[1].parse().expect("invalid integer argument"))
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
