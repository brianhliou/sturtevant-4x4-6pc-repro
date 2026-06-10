//! Isolated Rust v0 for Sturtevant-style 1v1 Chinese Checkers.
//!
//! This crate intentionally starts with the rank/count foundation. It should
//! reproduce the Python v0 rows before any external-memory work begins, and it
//! must not depend on the existing 3-player solver crate.

use std::collections::VecDeque;
use std::time::Instant;

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct State {
    pub turn: u8,
    pub a: Vec<usize>,
    pub b: Vec<usize>,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Ranker {
    pub board_size: usize,
    pub pieces_per_player: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct Move {
    pub player: u8,
    pub src: usize,
    pub dst: usize,
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RhombusBoard {
    pub size: usize,
}

const DIRS: [(isize, isize); 6] = [(1, 0), (-1, 0), (0, 1), (0, -1), (1, -1), (-1, 1)];

pub const UNKNOWN: u8 = 0;
pub const WIN: u8 = 1;
pub const LOSS: u8 = 2;
pub const DRAW: u8 = 3;
pub const ILLEGAL: u8 = 4;

impl Ranker {
    pub fn cells(self) -> usize {
        self.board_size * self.board_size
    }

    pub fn placements(self) -> u128 {
        let n = self.cells();
        let k = self.pieces_per_player;
        comb(n, k) * comb(n - k, k)
    }

    pub fn states(self) -> u128 {
        2 * self.placements()
    }

    pub fn rank(self, state: &State) -> Result<u128, String> {
        let n = self.cells();
        let k = self.pieces_per_player;
        if state.turn > 1 {
            return Err("turn must be 0 or 1".to_string());
        }
        check_combo(&state.a, n, k)?;
        check_combo(&state.b, n, k)?;

        let rank_a = rank_comb(&state.a, n, k)?;
        let b_as_remaining = remaining_indices(&state.b, &state.a, n)?;
        let rank_b = rank_comb(&b_as_remaining, n - k, k)?;
        let placement = rank_a * comb(n - k, k) + rank_b;
        Ok(u128::from(state.turn) * self.placements() + placement)
    }

    pub fn unrank(self, rank: u128) -> Result<State, String> {
        if rank >= self.states() {
            return Err(format!("rank {rank} outside 0..{}", self.states() - 1));
        }

        let n = self.cells();
        let k = self.pieces_per_player;
        let placements = self.placements();
        let turn = (rank / placements) as u8;
        let placement = rank % placements;
        let choose_b = comb(n - k, k);
        let rank_a = placement / choose_b;
        let rank_b = placement % choose_b;

        let a = unrank_comb(rank_a, n, k)?;
        let remaining = remaining_cells(&a, n);
        let b_indices = unrank_comb(rank_b, n - k, k)?;
        let b = b_indices.into_iter().map(|idx| remaining[idx]).collect();
        Ok(State { turn, a, b })
    }
}

impl RhombusBoard {
    pub fn cells(self) -> usize {
        self.size * self.size
    }

    pub fn coord(self, cell: usize) -> Result<(usize, usize), String> {
        if cell >= self.cells() {
            return Err(format!("cell {cell} outside board"));
        }
        Ok((cell / self.size, cell % self.size))
    }

    pub fn cell(self, q: isize, r: isize) -> Option<usize> {
        if q >= 0 && r >= 0 && q < self.size as isize && r < self.size as isize {
            Some(q as usize * self.size + r as usize)
        } else {
            None
        }
    }

    pub fn steps(self, cell: usize) -> Result<Vec<usize>, String> {
        let (q, r) = self.coord(cell)?;
        let mut out = Vec::with_capacity(6);
        for (dq, dr) in DIRS {
            if let Some(next) = self.cell(q as isize + dq, r as isize + dr) {
                out.push(next);
            }
        }
        Ok(out)
    }

    pub fn hops(self, cell: usize) -> Result<Vec<(usize, usize)>, String> {
        let (q, r) = self.coord(cell)?;
        let mut out = Vec::with_capacity(6);
        for (dq, dr) in DIRS {
            let over = self.cell(q as isize + dq, r as isize + dr);
            let land = self.cell(q as isize + 2 * dq, r as isize + 2 * dr);
            if let (Some(over), Some(land)) = (over, land) {
                out.push((over, land));
            }
        }
        Ok(out)
    }
}

pub fn legal_moves(board: RhombusBoard, state: &State) -> Result<Vec<Move>, String> {
    let pieces = if state.turn == 0 { &state.a } else { &state.b };
    let occ = occupied(board, state);
    let mut out = Vec::new();
    for &src in pieces {
        for dst in targets_for_piece(board, src, &occ)? {
            out.push(Move {
                player: state.turn,
                src,
                dst,
            });
        }
    }
    Ok(out)
}

pub fn successors(board: RhombusBoard, state: &State) -> Result<Vec<State>, String> {
    let moves = legal_moves(board, state)?;
    moves.into_iter().map(|mv| apply_move(state, mv)).collect()
}

pub fn apply_move(state: &State, mv: Move) -> Result<State, String> {
    if mv.player != state.turn {
        return Err("move player does not match state turn".to_string());
    }

    let mut next = state.clone();
    next.turn = 1 - state.turn;
    let pieces = if state.turn == 0 {
        &mut next.a
    } else {
        &mut next.b
    };
    let idx = pieces
        .iter()
        .position(|&cell| cell == mv.src)
        .ok_or_else(|| "source is not occupied by player".to_string())?;
    pieces[idx] = mv.dst;
    pieces.sort_unstable();
    Ok(next)
}

pub fn targets_for_piece(
    board: RhombusBoard,
    src: usize,
    occ: &[bool],
) -> Result<Vec<usize>, String> {
    let mut targets = Vec::new();
    for dst in board.steps(src)? {
        if !occ[dst] {
            targets.push(dst);
        }
    }
    targets.extend(hop_endpoints(board, src, occ)?);
    targets.sort_unstable();
    targets.dedup();
    Ok(targets)
}

pub fn hop_endpoints(board: RhombusBoard, src: usize, occ: &[bool]) -> Result<Vec<usize>, String> {
    let mut occ_without_src = occ.to_vec();
    occ_without_src[src] = false;
    let mut seen = vec![false; board.cells()];
    let mut stack = vec![src];
    while let Some(cur) = stack.pop() {
        for (over, land) in board.hops(cur)? {
            if occ_without_src[over] && !occ_without_src[land] && land != src && !seen[land] {
                seen[land] = true;
                stack.push(land);
            }
        }
    }
    Ok(seen
        .iter()
        .enumerate()
        .filter_map(|(cell, &is_seen)| is_seen.then_some(cell))
        .collect())
}

pub fn occupied(board: RhombusBoard, state: &State) -> Vec<bool> {
    let mut out = vec![false; board.cells()];
    for &cell in state.a.iter().chain(state.b.iter()) {
        out[cell] = true;
    }
    out
}

pub fn positions(board_size: usize, pieces_per_player: usize) -> u128 {
    let cells = board_size * board_size;
    let k = pieces_per_player;
    2 * comb(cells, k) * comb(cells - k, k)
}

pub fn comb(n: usize, k: usize) -> u128 {
    if k > n {
        return 0;
    }
    let k = k.min(n - k);
    let mut out = 1u128;
    for i in 1..=k {
        out = out * (n - k + i) as u128 / i as u128;
    }
    out
}

pub fn rank_comb(combo: &[usize], n: usize, k: usize) -> Result<u128, String> {
    check_combo(combo, n, k)?;
    let mut rank = 0u128;
    for (idx, &cell) in combo.iter().enumerate() {
        rank += comb(cell, idx + 1);
    }
    Ok(rank)
}

pub fn unrank_comb(mut rank: u128, n: usize, k: usize) -> Result<Vec<usize>, String> {
    let total = comb(n, k);
    if rank >= total {
        return Err(format!("rank {rank} outside 0..{}", total - 1));
    }

    let mut out = Vec::with_capacity(k);
    let mut x = n - 1;
    for i in (1..=k).rev() {
        while comb(x, i) > rank {
            x -= 1;
        }
        out.push(x);
        rank -= comb(x, i);
        x = x.saturating_sub(1);
    }
    out.reverse();
    Ok(out)
}

pub fn remaining_indices(
    combo: &[usize],
    removed: &[usize],
    n: usize,
) -> Result<Vec<usize>, String> {
    check_combo(removed, n, removed.len())?;
    let mut out = Vec::with_capacity(combo.len());
    let mut removed_before = 0usize;
    for &cell in combo {
        while removed_before < removed.len() && removed[removed_before] < cell {
            removed_before += 1;
        }
        if removed_before < removed.len() && removed[removed_before] == cell {
            return Err("players cannot occupy the same cell".to_string());
        }
        out.push(cell - removed_before);
    }
    Ok(out)
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct GoalModel {
    pub board_size: usize,
    pub pieces_per_player: usize,
    pub a_goal: Vec<usize>,
    pub b_goal: Vec<usize>,
    pub start: State,
}

impl GoalModel {
    pub fn new(board_size: usize, pieces_per_player: usize) -> Self {
        let a_goal = corner_prefix(board_size, pieces_per_player, Corner::BottomRight);
        let b_goal = corner_prefix(board_size, pieces_per_player, Corner::TopLeft);
        let start = State {
            turn: 0,
            a: b_goal.clone(),
            b: a_goal.clone(),
        };
        Self {
            board_size,
            pieces_per_player,
            a_goal,
            b_goal,
            start,
        }
    }
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
enum Corner {
    TopLeft,
    BottomRight,
}

fn corner_prefix(board_size: usize, pieces_per_player: usize, corner: Corner) -> Vec<usize> {
    let mut keyed = Vec::with_capacity(board_size * board_size);
    for cell in 0..board_size * board_size {
        let q = cell / board_size;
        let r = cell % board_size;
        let key = match corner {
            Corner::TopLeft => (q + r, q, r),
            Corner::BottomRight => (
                2 * (board_size - 1) - (q + r),
                board_size - 1 - q,
                board_size - 1 - r,
            ),
        };
        keyed.push((key, cell));
    }
    keyed.sort_unstable_by_key(|&(key, _)| key);
    let mut out: Vec<usize> = keyed
        .into_iter()
        .take(pieces_per_player)
        .map(|(_, cell)| cell)
        .collect();
    out.sort_unstable();
    out
}

pub fn player_won(state: &State, goals: &GoalModel, player: u8) -> bool {
    let pieces = if player == 0 { &state.a } else { &state.b };
    let goal = if player == 0 {
        &goals.a_goal
    } else {
        &goals.b_goal
    };
    goal.iter()
        .all(|cell| state.a.binary_search(cell).is_ok() || state.b.binary_search(cell).is_ok())
        && goal.iter().any(|cell| pieces.binary_search(cell).is_ok())
}

pub fn illegal_def2(state: &State, goals: &GoalModel) -> bool {
    player_won(state, goals, state.turn)
}

pub fn terminal_loss_for_side_to_move(state: &State, goals: &GoalModel) -> bool {
    if illegal_def2(state, goals) {
        return false;
    }
    player_won(state, goals, 1 - state.turn)
}

pub fn legal_children(
    board: RhombusBoard,
    ranker: Ranker,
    goals: &GoalModel,
    state: &State,
) -> Result<Vec<usize>, String> {
    let mut out = Vec::new();
    for child in successors(board, state)? {
        if !illegal_def2(&child, goals) {
            out.push(ranker.rank(&child)? as usize);
        }
    }
    Ok(out)
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub struct RuleSet {
    pub include_def3: bool,
    pub lock_own_goal: bool,
    pub no_return_to_start: bool,
    pub freeze_goal_triangles: bool,
    pub allow_null_hop: bool,
    pub def3_excluded_b_non_tip: Option<u8>,
    pub count_illegal_children: bool,
    pub count_def3_children: bool,
}

impl RuleSet {
    pub const DEF2_ONLY: Self = Self {
        include_def3: false,
        lock_own_goal: false,
        no_return_to_start: false,
        freeze_goal_triangles: false,
        allow_null_hop: false,
        def3_excluded_b_non_tip: None,
        count_illegal_children: false,
        count_def3_children: false,
    };
    pub const WITH_DEF3: Self = Self {
        include_def3: true,
        lock_own_goal: false,
        no_return_to_start: false,
        freeze_goal_triangles: false,
        allow_null_hop: false,
        def3_excluded_b_non_tip: None,
        count_illegal_children: false,
        count_def3_children: false,
    };
}

pub fn legal_predecessors(
    board: RhombusBoard,
    ranker: Ranker,
    goals: &GoalModel,
    state: &State,
) -> Result<Vec<usize>, String> {
    let prev = 1 - state.turn;
    let reverse_state = State {
        turn: prev,
        a: state.a.clone(),
        b: state.b.clone(),
    };
    let mut out = Vec::new();
    for mv in legal_moves(board, &reverse_state)? {
        let before_board = apply_move(&reverse_state, mv)?;
        let pred = State {
            turn: prev,
            a: before_board.a,
            b: before_board.b,
        };
        if illegal_def2(&pred, goals) || terminal_loss_for_side_to_move(&pred, goals) {
            continue;
        }
        out.push(ranker.rank(&pred)? as usize);
    }
    Ok(out)
}

const MAX_FAST_CELLS: usize = 49;
const MAX_FAST_PIECES: usize = 6;
const MAX_FAST_DEGREE: usize = 6;

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
struct FastState {
    turn: u8,
    a: [u8; MAX_FAST_PIECES],
    b: [u8; MAX_FAST_PIECES],
}

#[derive(Clone, Debug)]
struct FastContext {
    board_size: usize,
    k: usize,
    cells: usize,
    choose: [[u128; MAX_FAST_PIECES + 1]; MAX_FAST_CELLS + 1],
    placements: u128,
    states: usize,
    choose_b: u128,
    step_len: [u8; MAX_FAST_CELLS],
    steps: [[u8; MAX_FAST_DEGREE]; MAX_FAST_CELLS],
    hop_len: [u8; MAX_FAST_CELLS],
    hop_over: [[u8; MAX_FAST_DEGREE]; MAX_FAST_CELLS],
    hop_land: [[u8; MAX_FAST_DEGREE]; MAX_FAST_CELLS],
    a_goal: [u8; MAX_FAST_PIECES],
    b_goal: [u8; MAX_FAST_PIECES],
    a_goal_mask: u64,
    b_goal_mask: u64,
    start: FastState,
}

impl FastContext {
    fn new(board_size: usize, k: usize) -> Result<Self, String> {
        let cells = board_size * board_size;
        if cells > MAX_FAST_CELLS {
            return Err(format!(
                "fast solver supports at most {MAX_FAST_CELLS} cells"
            ));
        }
        if k > MAX_FAST_PIECES {
            return Err(format!(
                "fast solver supports at most {MAX_FAST_PIECES} pieces"
            ));
        }

        let choose = build_choose_table(cells);
        let placements = choose[cells][k] * choose[cells - k][k];
        let states_u128 = 2 * placements;
        let states = usize::try_from(states_u128).map_err(|_| "state count exceeds usize")?;
        if states > u32::MAX as usize {
            return Err("in-memory fast solver currently requires u32 queue ranks".to_string());
        }
        let choose_b = choose[cells - k][k];

        let mut ctx = Self {
            board_size,
            k,
            cells,
            choose,
            placements,
            states,
            choose_b,
            step_len: [0; MAX_FAST_CELLS],
            steps: [[0; MAX_FAST_DEGREE]; MAX_FAST_CELLS],
            hop_len: [0; MAX_FAST_CELLS],
            hop_over: [[0; MAX_FAST_DEGREE]; MAX_FAST_CELLS],
            hop_land: [[0; MAX_FAST_DEGREE]; MAX_FAST_CELLS],
            a_goal: [0; MAX_FAST_PIECES],
            b_goal: [0; MAX_FAST_PIECES],
            a_goal_mask: 0,
            b_goal_mask: 0,
            start: FastState {
                turn: 0,
                a: [0; MAX_FAST_PIECES],
                b: [0; MAX_FAST_PIECES],
            },
        };
        ctx.build_board_tables();
        ctx.build_goals();
        Ok(ctx)
    }

    fn c(&self, n: usize, k: usize) -> u128 {
        self.choose[n][k]
    }

    fn build_board_tables(&mut self) {
        for cell in 0..self.cells {
            let q = cell / self.board_size;
            let r = cell % self.board_size;
            for (dq, dr) in DIRS {
                if let Some(next) = self.cell(q as isize + dq, r as isize + dr) {
                    let idx = self.step_len[cell] as usize;
                    self.steps[cell][idx] = next as u8;
                    self.step_len[cell] += 1;
                }
                let over = self.cell(q as isize + dq, r as isize + dr);
                let land = self.cell(q as isize + 2 * dq, r as isize + 2 * dr);
                if let (Some(over), Some(land)) = (over, land) {
                    let idx = self.hop_len[cell] as usize;
                    self.hop_over[cell][idx] = over as u8;
                    self.hop_land[cell][idx] = land as u8;
                    self.hop_len[cell] += 1;
                }
            }
        }
    }

    fn build_goals(&mut self) {
        let a_goal = corner_prefix(self.board_size, self.k, Corner::BottomRight);
        let b_goal = corner_prefix(self.board_size, self.k, Corner::TopLeft);
        for i in 0..self.k {
            self.a_goal[i] = a_goal[i] as u8;
            self.b_goal[i] = b_goal[i] as u8;
            self.a_goal_mask |= bit(self.a_goal[i]);
            self.b_goal_mask |= bit(self.b_goal[i]);
        }
        self.start = FastState {
            turn: 0,
            a: self.b_goal,
            b: self.a_goal,
        };
    }

    fn cell(&self, q: isize, r: isize) -> Option<usize> {
        if q >= 0 && r >= 0 && q < self.board_size as isize && r < self.board_size as isize {
            Some(q as usize * self.board_size + r as usize)
        } else {
            None
        }
    }

    fn unrank(&self, rank: usize) -> FastState {
        let rank = rank as u128;
        let turn = (rank / self.placements) as u8;
        let placement = rank % self.placements;
        let rank_a = placement / self.choose_b;
        let rank_b = placement % self.choose_b;

        let mut a = [0u8; MAX_FAST_PIECES];
        let mut b_indices = [0u8; MAX_FAST_PIECES];
        self.unrank_comb_into(rank_a, self.cells, self.k, &mut a);
        self.unrank_comb_into(rank_b, self.cells - self.k, self.k, &mut b_indices);

        let mut b = [0u8; MAX_FAST_PIECES];
        let mut remaining_idx = 0usize;
        let mut a_idx = 0usize;
        let mut b_idx = 0usize;
        for cell in 0..self.cells {
            if a_idx < self.k && a[a_idx] as usize == cell {
                a_idx += 1;
                continue;
            }
            if b_idx < self.k && b_indices[b_idx] as usize == remaining_idx {
                b[b_idx] = cell as u8;
                b_idx += 1;
            }
            remaining_idx += 1;
        }

        FastState { turn, a, b }
    }

    fn rank(&self, state: &FastState) -> usize {
        let rank_a = self.rank_comb(&state.a);
        let mut b_remaining = [0u8; MAX_FAST_PIECES];
        let mut removed_before = 0usize;
        for (i, out) in b_remaining.iter_mut().enumerate().take(self.k) {
            let cell = state.b[i] as usize;
            while removed_before < self.k && state.a[removed_before] as usize <= cell {
                debug_assert_ne!(state.a[removed_before] as usize, cell);
                removed_before += 1;
            }
            *out = (cell - removed_before) as u8;
        }
        let rank_b = self.rank_comb(&b_remaining);
        (u128::from(state.turn) * self.placements + rank_a * self.choose_b + rank_b) as usize
    }

    fn rank_comb(&self, combo: &[u8; MAX_FAST_PIECES]) -> u128 {
        let mut rank = 0u128;
        for i in 0..self.k {
            rank += self.c(combo[i] as usize, i + 1);
        }
        rank
    }

    fn unrank_comb_into(
        &self,
        mut rank: u128,
        n: usize,
        k: usize,
        out: &mut [u8; MAX_FAST_PIECES],
    ) {
        let mut tmp = [0u8; MAX_FAST_PIECES];
        let mut x = n - 1;
        for i in (1..=k).rev() {
            while self.c(x, i) > rank {
                x -= 1;
            }
            tmp[i - 1] = x as u8;
            rank -= self.c(x, i);
            x = x.saturating_sub(1);
        }
        out[..k].copy_from_slice(&tmp[..k]);
    }

    fn occupancy(&self, state: &FastState) -> u64 {
        let mut mask = 0u64;
        for i in 0..self.k {
            mask |= bit(state.a[i]);
            mask |= bit(state.b[i]);
        }
        mask
    }

    fn player_mask(&self, state: &FastState, player: u8) -> u64 {
        let pieces = if player == 0 { &state.a } else { &state.b };
        let mut mask = 0u64;
        for &cell in pieces.iter().take(self.k) {
            mask |= bit(cell);
        }
        mask
    }

    fn player_won(&self, state: &FastState, player: u8) -> bool {
        let goal_mask = if player == 0 {
            self.a_goal_mask
        } else {
            self.b_goal_mask
        };
        let occ = self.occupancy(state);
        let own = self.player_mask(state, player);
        goal_mask & !occ == 0 && goal_mask & own != 0
    }

    fn illegal_def2(&self, state: &FastState) -> bool {
        self.player_won(state, state.turn)
    }

    fn illegal(&self, state: &FastState, rules: RuleSet) -> bool {
        self.illegal_def2(state)
            || (rules.include_def3 && self.illegal_def3_six_piece(state, rules))
    }

    fn terminal_loss_for_side_to_move(&self, state: &FastState, rules: RuleSet) -> bool {
        if self.illegal(state, rules) {
            return false;
        }
        self.player_won(state, 1 - state.turn)
    }

    fn child_counts_for_retrograde(&self, child: &FastState, rules: RuleSet) -> bool {
        if !self.illegal(child, rules) || rules.count_illegal_children {
            return true;
        }
        rules.count_def3_children
            && rules.include_def3
            && !self.illegal_def2(child)
            && self.illegal_def3_six_piece(child, rules)
    }

    fn move_allowed_by_rules(&self, state: &FastState, src: u8, dst: u8, rules: RuleSet) -> bool {
        let src_bit = bit(src);
        let dst_bit = bit(dst);
        let own_goal = if state.turn == 0 {
            self.a_goal_mask
        } else {
            self.b_goal_mask
        };
        let own_start = if state.turn == 0 {
            self.b_goal_mask
        } else {
            self.a_goal_mask
        };

        if rules.lock_own_goal && src_bit & own_goal != 0 && dst_bit & own_goal == 0 {
            return false;
        }
        if rules.no_return_to_start && src_bit & own_start == 0 && dst_bit & own_start != 0 {
            return false;
        }
        if rules.freeze_goal_triangles {
            let src_goal = if src_bit & self.a_goal_mask != 0 {
                self.a_goal_mask
            } else if src_bit & self.b_goal_mask != 0 {
                self.b_goal_mask
            } else {
                0
            };
            if src_goal != 0 && dst_bit & src_goal == 0 {
                return false;
            }
        }

        true
    }

    fn illegal_def3_six_piece(&self, state: &FastState, rules: RuleSet) -> bool {
        if self.k != 6 || self.board_size < 3 {
            return false;
        }
        self.goal_tip_blocked_by_opponent(state, 0, rules)
            || self.goal_tip_blocked_by_opponent(state, 1, rules)
    }

    fn goal_tip_blocked_by_opponent(&self, state: &FastState, player: u8, rules: RuleSet) -> bool {
        let m = self.board_size;
        let (tip, opponent, edge_mask) = if let Some(excluded_b) = rules.def3_excluded_b_non_tip {
            let tip = if player == 0 {
                ((m - 1) * m + (m - 1)) as u8
            } else {
                0
            };
            let excluded = if player == 0 {
                let q = excluded_b as usize / m;
                let r = excluded_b as usize % m;
                ((m - 1 - q) * m + (m - 1 - r)) as u8
            } else {
                excluded_b
            };
            let goal = if player == 0 {
                &self.a_goal
            } else {
                &self.b_goal
            };
            let mut edge_mask = 0u64;
            for &cell in goal.iter().take(self.k) {
                if cell != tip && cell != excluded {
                    edge_mask |= bit(cell);
                }
            }
            (tip, 1 - player, edge_mask)
        } else if player == 0 {
            let edge_cells = [
                ((m - 1) * m + (m - 2)) as u8,
                ((m - 1) * m + (m - 3)) as u8,
                ((m - 2) * m + (m - 1)) as u8,
                ((m - 3) * m + (m - 1)) as u8,
            ];
            let mut edge_mask = 0u64;
            for cell in edge_cells {
                edge_mask |= bit(cell);
            }
            (((m - 1) * m + (m - 1)) as u8, 1, edge_mask)
        } else {
            let edge_cells = [1, 2, m as u8, (2 * m) as u8];
            let mut edge_mask = 0u64;
            for cell in edge_cells {
                edge_mask |= bit(cell);
            }
            (0, 0, edge_mask)
        };
        let occ = self.occupancy(state);
        let opponent_mask = self.player_mask(state, opponent);
        occ & bit(tip) == 0 && opponent_mask & edge_mask == edge_mask
    }

    fn moved_state(&self, state: &FastState, src: u8, dst: u8) -> FastState {
        let mut next = *state;
        next.turn = 1 - state.turn;
        let pieces = if state.turn == 0 {
            &mut next.a
        } else {
            &mut next.b
        };
        for cell in pieces.iter_mut().take(self.k) {
            if *cell == src {
                *cell = dst;
                break;
            }
        }
        sort_prefix(pieces, self.k);
        next
    }

    fn for_each_target<F: FnMut(u8)>(&self, src: u8, occ: u64, allow_null_hop: bool, mut visit: F) {
        let mut yielded = 0u64;
        for i in 0..self.step_len[src as usize] as usize {
            let dst = self.steps[src as usize][i];
            let dst_bit = bit(dst);
            if occ & dst_bit == 0 && yielded & dst_bit == 0 {
                yielded |= dst_bit;
                visit(dst);
            }
        }

        let occ_without_src = occ & !bit(src);
        let mut seen = 0u64;
        let mut stack = [0u8; MAX_FAST_CELLS];
        let mut stack_len = 1usize;
        stack[0] = src;
        while stack_len > 0 {
            stack_len -= 1;
            let cur = stack[stack_len];
            for i in 0..self.hop_len[cur as usize] as usize {
                let over = self.hop_over[cur as usize][i];
                let land = self.hop_land[cur as usize][i];
                let land_bit = bit(land);
                if occ_without_src & bit(over) != 0
                    && occ_without_src & land_bit == 0
                    && (allow_null_hop || land != src)
                    && seen & land_bit == 0
                {
                    seen |= land_bit;
                    if yielded & land_bit == 0 {
                        yielded |= land_bit;
                        visit(land);
                    }
                    stack[stack_len] = land;
                    stack_len += 1;
                }
            }
        }
    }

    fn legal_child_count_with_rules(&self, state: &FastState, rules: RuleSet) -> usize {
        let pieces = if state.turn == 0 { &state.a } else { &state.b };
        let occ = self.occupancy(state);
        let mut count = 0usize;
        for &src in pieces.iter().take(self.k) {
            self.for_each_target(src, occ, rules.allow_null_hop, |dst| {
                if !self.move_allowed_by_rules(state, src, dst, rules) {
                    return;
                }
                let child = self.moved_state(state, src, dst);
                if self.child_counts_for_retrograde(&child, rules) {
                    count += 1;
                }
            });
        }
        count
    }

    fn for_each_legal_child_rank_with_rules<F: FnMut(usize)>(
        &self,
        state: &FastState,
        rules: RuleSet,
        mut visit: F,
    ) {
        let pieces = if state.turn == 0 { &state.a } else { &state.b };
        let occ = self.occupancy(state);
        for &src in pieces.iter().take(self.k) {
            self.for_each_target(src, occ, rules.allow_null_hop, |dst| {
                if !self.move_allowed_by_rules(state, src, dst, rules) {
                    return;
                }
                let child = self.moved_state(state, src, dst);
                if self.child_counts_for_retrograde(&child, rules) {
                    visit(self.rank(&child));
                }
            });
        }
    }

    fn for_each_legal_predecessor_rank_with_rules<F: FnMut(usize)>(
        &self,
        state: &FastState,
        rules: RuleSet,
        mut visit: F,
    ) {
        let prev = 1 - state.turn;
        let mut reverse_state = *state;
        reverse_state.turn = prev;
        let pieces = if prev == 0 {
            &reverse_state.a
        } else {
            &reverse_state.b
        };
        let occ = self.occupancy(&reverse_state);
        for &src in pieces.iter().take(self.k) {
            self.for_each_target(src, occ, rules.allow_null_hop, |dst| {
                let before_board = self.moved_state(&reverse_state, src, dst);
                let mut pred = before_board;
                pred.turn = prev;
                if !self.move_allowed_by_rules(&pred, dst, src, rules) {
                    return;
                }
                if self.illegal(&pred, rules) || self.terminal_loss_for_side_to_move(&pred, rules) {
                    return;
                }
                visit(self.rank(&pred));
            });
        }
    }
}

#[derive(Clone, Debug, Eq, PartialEq)]
pub struct IllegalCountResult {
    pub states: usize,
    pub def2: usize,
    pub def3_only: usize,
    pub total: usize,
}

pub fn count_illegal_states(
    board_size: usize,
    pieces_per_player: usize,
    include_def3: bool,
) -> Result<IllegalCountResult, String> {
    let ctx = FastContext::new(board_size, pieces_per_player)?;
    let mut def2 = 0usize;
    let mut def3_only = 0usize;
    let mut total = 0usize;
    for rank in 0..ctx.states {
        let state = ctx.unrank(rank);
        let d2 = ctx.illegal_def2(&state);
        let d3 = include_def3 && ctx.illegal_def3_six_piece(&state, RuleSet::WITH_DEF3);
        if d2 {
            def2 += 1;
        }
        if d3 && !d2 {
            def3_only += 1;
        }
        if d2 || d3 {
            total += 1;
        }
    }
    Ok(IllegalCountResult {
        states: ctx.states,
        def2,
        def3_only,
        total,
    })
}

fn build_choose_table(cells: usize) -> [[u128; MAX_FAST_PIECES + 1]; MAX_FAST_CELLS + 1] {
    let mut choose = [[0u128; MAX_FAST_PIECES + 1]; MAX_FAST_CELLS + 1];
    for n in 0..=cells {
        choose[n][0] = 1;
        for k in 1..=MAX_FAST_PIECES.min(n) {
            if k == n {
                choose[n][k] = 1;
            } else {
                choose[n][k] = choose[n - 1][k - 1] + choose[n - 1][k];
            }
        }
    }
    choose
}

fn bit(cell: u8) -> u64 {
    1u64 << cell
}

fn sort_prefix(cells: &mut [u8; MAX_FAST_PIECES], k: usize) {
    for i in 1..k {
        let value = cells[i];
        let mut j = i;
        while j > 0 && cells[j - 1] > value {
            cells[j] = cells[j - 1];
            j -= 1;
        }
        cells[j] = value;
    }
}

#[derive(Clone, Debug, PartialEq)]
pub struct SolveResult {
    pub values: Vec<u8>,
    pub side_to_move_wins: usize,
    pub side_to_move_losses: usize,
    pub player1_wins: usize,
    pub player2_wins: usize,
    pub draws: usize,
    pub illegal: usize,
    pub start_value: u8,
    pub successors_generated_total: usize,
    pub predecessors_generated_total: usize,
    pub queue_pops: usize,
    pub max_queue_states: usize,
    pub initial_scan_seconds: f64,
    pub retrograde_seconds: f64,
    pub finalize_seconds: f64,
    pub wall_seconds: f64,
}

pub fn solve(board_size: usize, pieces_per_player: usize) -> Result<SolveResult, String> {
    solve_with_rules_and_progress(board_size, pieces_per_player, RuleSet::DEF2_ONLY, 0, |_| {})
}

pub fn solve_with_rules(
    board_size: usize,
    pieces_per_player: usize,
    rules: RuleSet,
) -> Result<SolveResult, String> {
    solve_with_rules_and_progress(board_size, pieces_per_player, rules, 0, |_| {})
}

#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum SolvePhase {
    InitialScan,
    Retrograde,
}

impl SolvePhase {
    pub fn as_str(self) -> &'static str {
        match self {
            SolvePhase::InitialScan => "initial_scan",
            SolvePhase::Retrograde => "retrograde_queue",
        }
    }
}

#[derive(Clone, Copy, Debug)]
pub struct SolveProgress {
    pub phase: SolvePhase,
    pub current: usize,
    pub total: usize,
    pub queue_len: usize,
    pub max_queue_states: usize,
    pub elapsed_seconds: f64,
}

pub fn solve_with_progress<F>(
    board_size: usize,
    pieces_per_player: usize,
    progress_interval: usize,
    mut progress: F,
) -> Result<SolveResult, String>
where
    F: FnMut(SolveProgress),
{
    solve_with_rules_and_progress(
        board_size,
        pieces_per_player,
        RuleSet::DEF2_ONLY,
        progress_interval,
        |event| progress(event),
    )
}

pub fn solve_with_rules_and_progress<F>(
    board_size: usize,
    pieces_per_player: usize,
    rules: RuleSet,
    progress_interval: usize,
    mut progress: F,
) -> Result<SolveResult, String>
where
    F: FnMut(SolveProgress),
{
    let started = Instant::now();
    let ctx = FastContext::new(board_size, pieces_per_player)?;
    let states = ctx.states;

    let mut values = vec![UNKNOWN; states];
    let mut remaining_children = vec![0u8; states];
    let mut queue: VecDeque<u32> = VecDeque::new();
    let mut successors_generated_total = 0usize;
    let mut predecessors_generated_total = 0usize;
    let mut max_queue_states = 0usize;

    let initial_started = Instant::now();
    for rank in 0..states {
        let state = ctx.unrank(rank);
        if ctx.illegal(&state, rules) {
            values[rank] = ILLEGAL;
        } else if ctx.terminal_loss_for_side_to_move(&state, rules) {
            values[rank] = LOSS;
            queue.push_back(rank as u32);
            max_queue_states = max_queue_states.max(queue.len());
        } else {
            let child_count = ctx.legal_child_count_with_rules(&state, rules);
            successors_generated_total += child_count;
            remaining_children[rank] =
                u8::try_from(child_count).map_err(|_| "too many children for u8 counter")?;
        }
        if progress_interval > 0 && rank > 0 && rank % progress_interval == 0 {
            progress(SolveProgress {
                phase: SolvePhase::InitialScan,
                current: rank,
                total: states,
                queue_len: queue.len(),
                max_queue_states,
                elapsed_seconds: started.elapsed().as_secs_f64(),
            });
        }
    }
    progress(SolveProgress {
        phase: SolvePhase::InitialScan,
        current: states,
        total: states,
        queue_len: queue.len(),
        max_queue_states,
        elapsed_seconds: started.elapsed().as_secs_f64(),
    });
    let initial_scan_seconds = initial_started.elapsed().as_secs_f64();

    let retrograde_started = Instant::now();
    let mut queue_pops = 0usize;
    while let Some(rank) = queue.pop_front() {
        let rank = rank as usize;
        let value = values[rank];
        let state = ctx.unrank(rank);
        ctx.for_each_legal_predecessor_rank_with_rules(&state, rules, |pred| {
            predecessors_generated_total += 1;
            if values[pred] != UNKNOWN {
                return;
            }
            if value == LOSS {
                values[pred] = WIN;
                queue.push_back(pred as u32);
                max_queue_states = max_queue_states.max(queue.len());
            } else if value == WIN {
                remaining_children[pred] -= 1;
                if remaining_children[pred] == 0 {
                    values[pred] = LOSS;
                    queue.push_back(pred as u32);
                    max_queue_states = max_queue_states.max(queue.len());
                }
            }
        });
        queue_pops += 1;
        if progress_interval > 0 && queue_pops % progress_interval == 0 {
            progress(SolveProgress {
                phase: SolvePhase::Retrograde,
                current: queue_pops,
                total: 0,
                queue_len: queue.len(),
                max_queue_states,
                elapsed_seconds: started.elapsed().as_secs_f64(),
            });
        }
    }
    progress(SolveProgress {
        phase: SolvePhase::Retrograde,
        current: queue_pops,
        total: 0,
        queue_len: queue.len(),
        max_queue_states,
        elapsed_seconds: started.elapsed().as_secs_f64(),
    });
    let retrograde_seconds = retrograde_started.elapsed().as_secs_f64();

    let finalize_started = Instant::now();
    for value in &mut values {
        if *value == UNKNOWN {
            *value = DRAW;
        }
    }

    let placement_count = ctx.placements as usize;
    let mut side_to_move_wins = 0usize;
    let mut side_to_move_losses = 0usize;
    let mut draws = 0usize;
    let mut illegal = 0usize;
    let mut player1_wins = 0usize;
    let mut player2_wins = 0usize;
    for (rank, &value) in values.iter().enumerate() {
        match value {
            WIN => side_to_move_wins += 1,
            LOSS => side_to_move_losses += 1,
            DRAW => draws += 1,
            ILLEGAL => illegal += 1,
            _ => {}
        }
        if value == WIN || value == LOSS {
            let turn = if rank < placement_count { 0 } else { 1 };
            if (turn == 0 && value == WIN) || (turn == 1 && value == LOSS) {
                player1_wins += 1;
            } else {
                player2_wins += 1;
            }
        }
    }
    let start_rank = ctx.rank(&ctx.start);
    let finalize_seconds = finalize_started.elapsed().as_secs_f64();
    Ok(SolveResult {
        start_value: values[start_rank],
        values,
        side_to_move_wins,
        side_to_move_losses,
        player1_wins,
        player2_wins,
        draws,
        illegal,
        successors_generated_total,
        predecessors_generated_total,
        queue_pops,
        max_queue_states,
        initial_scan_seconds,
        retrograde_seconds,
        finalize_seconds,
        wall_seconds: started.elapsed().as_secs_f64(),
    })
}

pub fn audit_solution(
    board_size: usize,
    pieces_per_player: usize,
    values: &[u8],
    max_violations: usize,
) -> Result<Vec<String>, String> {
    audit_solution_with_rules(
        board_size,
        pieces_per_player,
        RuleSet::DEF2_ONLY,
        values,
        max_violations,
    )
}

pub fn audit_solution_with_rules(
    board_size: usize,
    pieces_per_player: usize,
    rules: RuleSet,
    values: &[u8],
    max_violations: usize,
) -> Result<Vec<String>, String> {
    let ctx = FastContext::new(board_size, pieces_per_player)?;
    let mut violations = Vec::new();

    for (rank, &value) in values.iter().enumerate() {
        let state = ctx.unrank(rank);
        if value == ILLEGAL {
            if !ctx.illegal(&state, rules) {
                violations.push(format!(
                    "rank {rank}: marked ILLEGAL but no enabled illegal rule applies"
                ));
            }
        } else if ctx.illegal(&state, rules) {
            violations.push(format!(
                "rank {rank}: illegal state is marked {}",
                value_name(value)
            ));
        } else if ctx.terminal_loss_for_side_to_move(&state, rules) {
            if value != LOSS {
                violations.push(format!(
                    "rank {rank}: terminal opponent-win state is marked {}",
                    value_name(value)
                ));
            }
        } else {
            let mut has_loss_child = false;
            let mut all_children_win = true;
            let mut has_non_win_child = false;
            ctx.for_each_legal_child_rank_with_rules(&state, rules, |child| {
                let child_value = values[child];
                if child_value == LOSS {
                    has_loss_child = true;
                }
                if child_value != WIN {
                    all_children_win = false;
                    has_non_win_child = true;
                }
            });
            if value == WIN && !has_loss_child {
                violations.push(format!("rank {rank}: WIN has no child LOSS"));
            } else if value == LOSS && has_non_win_child {
                violations.push(format!("rank {rank}: LOSS has a non-WIN child"));
            } else if value == DRAW && (has_loss_child || all_children_win) {
                violations.push(format!("rank {rank}: DRAW violates retrograde fixed point"));
            }
        }

        if violations.len() >= max_violations {
            break;
        }
    }

    Ok(violations)
}

pub fn value_name(value: u8) -> &'static str {
    match value {
        UNKNOWN => "UNKNOWN",
        WIN => "WIN",
        LOSS => "LOSS",
        DRAW => "DRAW",
        ILLEGAL => "ILLEGAL",
        _ => "INVALID",
    }
}

fn remaining_cells(removed: &[usize], n: usize) -> Vec<usize> {
    let mut out = Vec::with_capacity(n - removed.len());
    let mut idx = 0usize;
    for cell in 0..n {
        if idx < removed.len() && removed[idx] == cell {
            idx += 1;
        } else {
            out.push(cell);
        }
    }
    out
}

fn check_combo(combo: &[usize], n: usize, k: usize) -> Result<(), String> {
    if combo.len() != k {
        return Err(format!("expected {k} cells, got {}", combo.len()));
    }
    let mut prev = None;
    for &cell in combo {
        if cell >= n {
            return Err(format!("cell {cell} outside 0..{}", n - 1));
        }
        if let Some(prev) = prev {
            if cell <= prev {
                return Err("combination must be sorted ascending without duplicates".to_string());
            }
        }
        prev = Some(cell);
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    const TABLE1_POSITIONS: &[(usize, usize, u128)] = &[
        (7, 1, 4_704),
        (7, 2, 2_542_512),
        (7, 3, 559_352_640),
        (7, 4, 63_136_929_240),
        (4, 6, 3_363_360),
        (5, 6, 9_610_154_400),
        (6, 6, 2_313_100_389_600),
        (7, 6, 170_503_381_976_928),
    ];

    #[test]
    fn reproduces_sturtevant_table1_positions() {
        for &(board_size, pieces, expected) in TABLE1_POSITIONS {
            assert_eq!(positions(board_size, pieces), expected);
        }
    }

    #[test]
    fn combination_rank_round_trips_exhaustively() {
        let n = 9;
        let k = 2;
        let total = comb(n, k);
        for rank in 0..total {
            let combo = unrank_comb(rank, n, k).unwrap();
            assert_eq!(rank_comb(&combo, n, k).unwrap(), rank);
        }
    }

    #[test]
    fn artificial_ranker_round_trips_exhaustively() {
        let ranker = Ranker {
            board_size: 3,
            pieces_per_player: 2,
        };
        for rank in 0..ranker.states() {
            let state = ranker.unrank(rank).unwrap();
            assert_eq!(ranker.rank(&state).unwrap(), rank);
        }
    }

    #[test]
    fn published_rows_round_trip_deterministic_samples() {
        for &(board_size, pieces, _) in TABLE1_POSITIONS {
            let ranker = Ranker {
                board_size,
                pieces_per_player: pieces,
            };
            let states = ranker.states();
            let samples = [0, 1, states / 3, states / 2, states - 2, states - 1];
            for rank in samples {
                let state = ranker.unrank(rank).unwrap();
                assert_eq!(ranker.rank(&state).unwrap(), rank);
            }
        }
    }

    #[test]
    fn rhombus_geometry_matches_expected_neighbors() {
        let board = RhombusBoard { size: 3 };
        let mut steps = board.steps(4).unwrap();
        steps.sort_unstable();
        assert_eq!(steps, vec![1, 2, 3, 5, 6, 7]);

        let mut hops = board.hops(0).unwrap();
        hops.sort_unstable();
        assert_eq!(hops, vec![(1, 2), (3, 6)]);
    }

    #[test]
    fn chained_hop_endpoints_exclude_null_return() {
        let board = RhombusBoard { size: 3 };
        let state = State {
            turn: 0,
            a: vec![0],
            b: vec![1, 3],
        };
        let mut endpoints = hop_endpoints(board, 0, &occupied(board, &state)).unwrap();
        endpoints.sort_unstable();
        assert_eq!(endpoints, vec![2, 6]);
    }

    #[test]
    fn successors_rank_cleanly() {
        let board = RhombusBoard { size: 3 };
        let ranker = Ranker {
            board_size: 3,
            pieces_per_player: 2,
        };
        let state = State {
            turn: 0,
            a: vec![0, 1],
            b: vec![3, 4],
        };
        for child in successors(board, &state).unwrap() {
            let rank = ranker.rank(&child).unwrap();
            assert_eq!(ranker.unrank(rank).unwrap(), child);
        }
    }

    #[test]
    fn artificial_move_edges_have_legal_reverse_moves() {
        let board = RhombusBoard { size: 3 };
        let ranker = Ranker {
            board_size: 3,
            pieces_per_player: 2,
        };
        for rank in 0..ranker.states() {
            let state = ranker.unrank(rank).unwrap();
            for child in successors(board, &state).unwrap() {
                let reverse_state = State {
                    turn: state.turn,
                    a: child.a.clone(),
                    b: child.b.clone(),
                };
                let reverse_children = successors(board, &reverse_state).unwrap();
                assert!(
                    reverse_children
                        .iter()
                        .any(|rev| rev.a == state.a && rev.b == state.b),
                    "missing reverse move for rank {rank}"
                );
            }
        }
    }

    #[test]
    fn solver_reproduces_7x7_1pc() {
        let result = solve(7, 1).unwrap();
        assert_eq!(result.player1_wins, 2_304);
        assert_eq!(result.player2_wins, 2_304);
        assert_eq!(result.draws, 0);
        assert_eq!(result.illegal, 96);
        assert_eq!(result.start_value, WIN);
        assert_eq!(result.successors_generated_total, 22_280);
        assert_eq!(result.predecessors_generated_total, 22_280);
    }

    #[test]
    fn audit_accepts_7x7_1pc() {
        let result = solve(7, 1).unwrap();
        let violations = audit_solution(7, 1, &result.values, 10).unwrap();
        assert!(violations.is_empty(), "{violations:?}");
    }
}
