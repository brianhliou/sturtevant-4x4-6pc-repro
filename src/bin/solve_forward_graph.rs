use std::collections::VecDeque;
use std::time::Instant;

use cc_1v1_v0::{
    apply_move, goal_triangle_side, legal_moves_with_rules, value_name, GoalModel, OutsideTransit,
    Ranker, RhombusBoard, DRAW, ILLEGAL, LOSS, UNKNOWN, WIN,
};

fn main() {
    let args: Vec<String> = std::env::args().collect();
    let dump_values = args
        .windows(2)
        .find(|window| window[0] == "--dump-values")
        .map(|window| window[1].clone());
    let anywhere = args.iter().any(|arg| arg == "--outside-jumps-anywhere");
    let outside_jumps = anywhere || args.iter().any(|arg| arg == "--outside-jumps");
    let board_size = 4;
    let pieces = 6;
    let board = RhombusBoard { size: board_size };
    let ranker = Ranker {
        board_size,
        pieces_per_player: pieces,
    };
    let goals = GoalModel::new(board_size, pieces);
    let transit = if !outside_jumps {
        OutsideTransit::Off
    } else if anywhere {
        OutsideTransit::Anywhere
    } else {
        OutsideTransit::GoalAreas {
            goal_side: goal_triangle_side(pieces),
        }
    };
    let states = usize::try_from(ranker.states()).expect("state count fits usize");
    let placements = usize::try_from(ranker.placements()).expect("placement count fits usize");

    let started = Instant::now();
    let mut values = vec![UNKNOWN; states];
    let mut remaining_children = vec![0u8; states];
    let mut reverse_degrees = vec![0u32; states];
    let mut queue = VecDeque::new();
    let mut forward_edges = 0usize;
    let mut max_queue = 0usize;

    let pass1_started = Instant::now();
    for rank in 0..states {
        let state = ranker.unrank(rank as u128).expect("unrank failed");
        if illegal(&state, &goals) {
            values[rank] = ILLEGAL;
            continue;
        }
        if terminal_loss(&state, &goals) {
            values[rank] = LOSS;
            queue.push_back(rank as u32);
            max_queue = max_queue.max(queue.len());
            continue;
        }

        let mut child_count = 0usize;
        for child in legal_forward_children(board, ranker, &goals, &state, transit) {
            child_count += 1;
            forward_edges += 1;
            reverse_degrees[child] += 1;
        }
        remaining_children[rank] =
            u8::try_from(child_count).expect("child count fits u8 for 4x4 / 6pc");
    }
    let pass1_seconds = pass1_started.elapsed().as_secs_f64();

    let build_started = Instant::now();
    let mut offsets = vec![0usize; states + 1];
    for rank in 0..states {
        offsets[rank + 1] = offsets[rank] + reverse_degrees[rank] as usize;
    }
    let mut fill = offsets[..states].to_vec();
    let mut reverse_edges = vec![0u32; forward_edges];
    for rank in 0..states {
        if values[rank] == ILLEGAL || values[rank] == LOSS {
            continue;
        }
        let state = ranker.unrank(rank as u128).expect("unrank failed");
        for child in legal_forward_children(board, ranker, &goals, &state, transit) {
            let idx = fill[child];
            reverse_edges[idx] = rank as u32;
            fill[child] += 1;
        }
    }
    let build_seconds = build_started.elapsed().as_secs_f64();

    let retro_started = Instant::now();
    let mut queue_pops = 0usize;
    while let Some(rank) = queue.pop_front() {
        let rank = rank as usize;
        let value = values[rank];
        for idx in offsets[rank]..offsets[rank + 1] {
            let pred = reverse_edges[idx] as usize;
            if values[pred] != UNKNOWN {
                continue;
            }
            if value == LOSS {
                values[pred] = WIN;
                queue.push_back(pred as u32);
                max_queue = max_queue.max(queue.len());
            } else if value == WIN {
                remaining_children[pred] -= 1;
                if remaining_children[pred] == 0 {
                    values[pred] = LOSS;
                    queue.push_back(pred as u32);
                    max_queue = max_queue.max(queue.len());
                }
            }
        }
        queue_pops += 1;
    }
    let retro_seconds = retro_started.elapsed().as_secs_f64();

    let finalize_started = Instant::now();
    for value in &mut values {
        if *value == UNKNOWN {
            *value = DRAW;
        }
    }

    let mut side_to_move_wins = 0usize;
    let mut side_to_move_losses = 0usize;
    let mut player1_wins = 0usize;
    let mut player2_wins = 0usize;
    let mut draws = 0usize;
    let mut illegal_count = 0usize;
    for (rank, &value) in values.iter().enumerate() {
        match value {
            WIN => side_to_move_wins += 1,
            LOSS => side_to_move_losses += 1,
            DRAW => draws += 1,
            ILLEGAL => illegal_count += 1,
            _ => {}
        }
        if value == WIN || value == LOSS {
            let turn = if rank < placements { 0 } else { 1 };
            if (turn == 0 && value == WIN) || (turn == 1 && value == LOSS) {
                player1_wins += 1;
            } else {
                player2_wins += 1;
            }
        }
    }
    let start_rank = usize::try_from(ranker.rank(&goals.start).expect("rank start"))
        .expect("start rank fits usize");
    let finalize_seconds = finalize_started.elapsed().as_secs_f64();
    let wall_seconds = started.elapsed().as_secs_f64();

    println!("Independent forward-graph verifier");
    println!("{}", "=".repeat(72));
    println!("instance:                     {board_size}x{board_size} / {pieces}pc");
    println!("outside jump transit:         {transit:?}");
    println!(
        "states:                       {}",
        format_number(states as u128)
    );
    println!(
        "P1_WIN/P2_WIN/DRAW/ILLEGAL:   {} / {} / {} / {}",
        format_number(player1_wins as u128),
        format_number(player2_wins as u128),
        format_number(draws as u128),
        format_number(illegal_count as u128)
    );
    println!(
        "side-to-move WIN/LOSS:        {} / {}",
        format_number(side_to_move_wins as u128),
        format_number(side_to_move_losses as u128)
    );
    println!(
        "start value:                  {}",
        value_name(values[start_rank])
    );
    println!(
        "forward edges:                {}",
        format_number(forward_edges as u128)
    );
    println!(
        "queue pops:                   {}",
        format_number(queue_pops as u128)
    );
    println!(
        "max queue states:             {}",
        format_number(max_queue as u128)
    );
    println!("pass1 seconds:                {pass1_seconds:.3}");
    println!("build reverse seconds:        {build_seconds:.3}");
    println!("retrograde seconds:           {retro_seconds:.3}");
    println!("finalize seconds:             {finalize_seconds:.3}");
    println!("wall seconds:                 {wall_seconds:.3}");
    println!("published row target:         1,205,441 / 1,205,441 / 547,058 / 405,420; WIN");
    let (expected, expected_label) = if outside_jumps {
        ((1_205_441, 1_205_441, 547_058, 405_420), "matches published row:")
    } else {
        (
            (1_436_159, 1_436_159, 85_622, 405_420),
            "matches local solve_v0:",
        )
    };
    println!(
        "{expected_label}        {}",
        if player1_wins == expected.0
            && player2_wins == expected.1
            && draws == expected.2
            && illegal_count == expected.3
            && values[start_rank] == WIN
        {
            "yes"
        } else {
            "no"
        }
    );
    if let Some(path) = dump_values {
        std::fs::write(&path, &values).expect("failed to write values dump");
        println!("values dumped:                {path}");
    }
}

fn legal_forward_children(
    board: RhombusBoard,
    ranker: Ranker,
    goals: &GoalModel,
    state: &cc_1v1_v0::State,
    transit: OutsideTransit,
) -> Vec<usize> {
    let mut out = Vec::new();
    for mv in legal_moves_with_rules(board, state, transit).expect("legal moves failed") {
        let child = apply_move(state, mv).expect("apply move failed");
        if !illegal(&child, goals) {
            out.push(usize::try_from(ranker.rank(&child).expect("rank failed")).unwrap());
        }
    }
    out.sort_unstable();
    out.dedup();
    out
}

fn terminal_loss(state: &cc_1v1_v0::State, goals: &GoalModel) -> bool {
    if illegal(state, goals) {
        return false;
    }
    won(state, goals, 1 - state.turn)
}

fn illegal(state: &cc_1v1_v0::State, goals: &GoalModel) -> bool {
    illegal_def2(state, goals) || illegal_def3_six_piece(state, goals)
}

fn illegal_def2(state: &cc_1v1_v0::State, goals: &GoalModel) -> bool {
    won(state, goals, state.turn)
}

fn illegal_def3_six_piece(state: &cc_1v1_v0::State, goals: &GoalModel) -> bool {
    goal_tip_blocked_by_opponent(state, goals, 0) || goal_tip_blocked_by_opponent(state, goals, 1)
}

fn goal_tip_blocked_by_opponent(state: &cc_1v1_v0::State, goals: &GoalModel, player: u8) -> bool {
    let (tip, edge_cells, opponent) = if player == 0 {
        (15usize, [14usize, 13, 11, 7], 1)
    } else {
        (0usize, [1usize, 2, 4, 8], 0)
    };
    let opponent_pieces = if opponent == 0 { &state.a } else { &state.b };
    !occupied(state, tip)
        && edge_cells
            .iter()
            .all(|cell| opponent_pieces.binary_search(cell).is_ok())
        && goals.pieces_per_player == 6
}

fn won(state: &cc_1v1_v0::State, goals: &GoalModel, player: u8) -> bool {
    let goal = if player == 0 {
        &goals.a_goal
    } else {
        &goals.b_goal
    };
    let pieces = if player == 0 { &state.a } else { &state.b };
    goal.iter().all(|cell| occupied(state, *cell))
        && goal.iter().any(|cell| pieces.binary_search(cell).is_ok())
}

fn occupied(state: &cc_1v1_v0::State, cell: usize) -> bool {
    state.a.binary_search(&cell).is_ok() || state.b.binary_search(&cell).is_ok()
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
