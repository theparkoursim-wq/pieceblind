//! Finds the best move: alpha-beta search with a transposition table, null move,
//! late move reductions and a quiescence search over a small hand-written evaluation.

use crate::chess::*;

pub const MATE: i32 = 30_000;
const INF: i32 = 32_000;
const MAX_PLY: usize = 96;

/// Middlegame and endgame value of each kind of piece.
const VALUE: [(i32, i32); 7] = [(0, 0), (92, 118), (330, 300), (345, 318), (490, 540), (985, 965), (0, 0)];
/// How much each kind counts towards the middlegame. All pieces together make 24.
const PHASE: [i32; 7] = [0, 0, 1, 1, 2, 4, 0];

/// Worth of a square for a piece, seen from its own side (rank 0 is its back rank).
const fn placed(kind: usize, file: i32, rank: i32) -> (i32, i32) {
    let df = if file < 4 { 3 - file } else { file - 4 };
    let dr = if rank < 4 { 3 - rank } else { rank - 4 };
    let far = if df > dr { df } else { dr };
    match kind {
        1 => {
            let up = [0, 0, 2, 8, 16, 30, 50, 0][rank as usize];
            let middle = if df == 0 { [0, -16, 6, 20, 24, 10, 0, 0][rank as usize] } else if df == 1 { [0, -2, 2, 8, 8, 4, 0, 0][rank as usize] } else { 0 };
            (up + middle, [0, 0, 4, 12, 28, 54, 90, 0][rank as usize])
        }
        2 => (20 - 13 * far - if rank == 0 { 8 } else { 0 }, 14 - 10 * far),
        3 => (12 - 6 * far - if rank == 0 { 8 } else { 0 }, 8 - 4 * far),
        4 => (if rank == 6 { 20 } else if rank == 0 { 6 - 2 * df } else { 0 }, if rank == 6 { 16 } else { 2 * rank }),
        5 => (4 - 2 * far, 14 - 7 * far),
        6 => (if rank == 0 { [-18, -12, 26, 16][df as usize] } else { -24 * rank - 10 }, 24 - 14 * far),
        _ => (0, 0),
    }
}

const fn square_table() -> [[(i32, i32); 64]; 7] {
    let mut t = [[(0, 0); 64]; 7];
    let mut k = 1;
    while k < 7 {
        let mut s = 0;
        while s < 64 {
            let p = placed(k, s as i32 % 8, s as i32 / 8);
            t[k][s] = (VALUE[k].0 + p.0, VALUE[k].1 + p.1);
            s += 1;
        }
        k += 1;
    }
    t
}
static SQUARES: [[(i32, i32); 64]; 7] = square_table();

/// Score in hundredths of a pawn for the side to move, without looking ahead.
pub fn evaluate(p: &Position) -> i32 {
    let (mut mg, mut eg, mut phase) = (0, 0, 0);
    let mut pawns = [[0u8; 8]; 2]; // a bit per rank, for each side and file
    let mut bishops = [0; 2];
    for s in 0..64usize {
        let q = p.board[s];
        if q == 0 {
            continue;
        }
        let kind = (q & 7) as usize;
        let black = q >= BLACK;
        let own = if black { s ^ 56 } else { s };
        let sign = if black { -1 } else { 1 };
        mg += sign * SQUARES[kind][own].0;
        eg += sign * SQUARES[kind][own].1;
        phase += PHASE[kind];
        if kind == PAWN as usize {
            pawns[black as usize][s % 8] |= 1 << (s / 8);
        }
        if kind == BISHOP as usize {
            bishops[black as usize] += 1;
        }
    }
    #[allow(clippy::needless_range_loop)]
    for side in 0..2 {
        let sign = if side == 1 { -1 } else { 1 };
        if bishops[side] > 1 {
            mg += sign * 28;
            eg += sign * 42;
        }
        let file = |who: usize, f: i32| if (0..8).contains(&f) { pawns[who][f as usize] } else { 0 };
        for f in 0..8i32 {
            let mine = file(side, f);
            if mine == 0 {
                continue;
            }
            if mine.count_ones() > 1 {
                mg -= sign * 10;
                eg -= sign * 20;
            }
            if file(side, f - 1) | file(side, f + 1) == 0 {
                mg -= sign * 12;
                eg -= sign * 12;
            }
            let rank = if side == 0 { 7 - mine.leading_zeros() as i32 } else { mine.trailing_zeros() as i32 };
            let ahead: u8 = if side == 0 { (0xFEu32 << rank) as u8 } else { (1u32 << rank) as u8 - 1 };
            if (file(1 - side, f - 1) | file(1 - side, f) | file(1 - side, f + 1)) & ahead == 0 {
                let up = if side == 0 { rank } else { 7 - rank } as usize;
                mg += sign * [0, 0, 4, 8, 18, 34, 60, 0][up];
                eg += sign * [0, 8, 12, 24, 46, 84, 130, 0][up];
            }
        }
    }
    for s in 0..64u8 {
        let q = p.board[s as usize];
        let (kind, side) = (q & 7, (q >= BLACK) as usize);
        let sign = if side == 1 { -1 } else { 1 };
        match kind {
            BISHOP | ROOK | QUEEN => {
                let reach = p.reach(s) as i32;
                let (m, e) = [(5, 5), (3, 5), (1, 3)][(kind - BISHOP) as usize];
                mg += sign * m * (reach - 5);
                eg += sign * e * (reach - 5);
                let f = (s % 8) as usize;
                if kind == ROOK && pawns[side][f] == 0 {
                    mg += sign * if pawns[1 - side][f] == 0 { 26 } else { 12 };
                }
            }
            KING => {
                let (f, r) = ((s % 8) as i32, (s / 8) as i32);
                for df in -1..=1 {
                    let ahead = if side == 0 { [r + 1, r + 2] } else { [r - 1, r - 2] };
                    if (0..8).contains(&(f + df)) {
                        let col = pawns[side][(f + df) as usize];
                        let has = |r: i32| (0..8).contains(&r) && col >> r & 1 == 1;
                        mg += sign * if has(ahead[0]) { 12 } else if has(ahead[1]) { 6 } else { -8 };
                    }
                }
            }
            _ => {}
        }
    }
    let phase = phase.min(24);
    let score = (mg * phase + eg * (24 - phase)) / 24;
    (if p.black_to_move { -score } else { score }) + 10
}

/// What decides when to stop: called now and then with the positions searched so far.
pub type Stop<'a> = &'a mut dyn FnMut(u64) -> bool;

#[derive(Clone, Copy, Default)]
struct Entry {
    key: u64,
    best: Move,
    score: i16,
    depth: i8,
    /// 1 exact, 2 at least, 3 at most.
    bound: u8,
}

#[derive(Clone, Debug, Default)]
pub struct Found {
    /// None when the game is over.
    pub best: Option<Move>,
    /// Hundredths of a pawn for the side to move. Beyond 29000 means a forced mate.
    pub score: i32,
    pub depth: u32,
    pub nodes: u64,
    /// The line both sides are expected to play.
    pub line: Vec<Move>,
}

impl Found {
    /// Moves until mate, negative when being mated.
    pub fn mate_in(&self) -> Option<i32> {
        (self.score.abs() > MATE - 1000).then(|| (MATE - self.score.abs() + 1) / 2 * self.score.signum())
    }
}

pub struct Engine {
    table: Vec<Entry>,
    killers: [[Move; 2]; MAX_PLY],
    history: Box<[[i32; 64]; 16]>,
    /// Positions already seen, in the game and in the line being searched.
    path: Vec<u64>,
    nodes: u64,
    stopped: bool,
}

/// Scores of a forced mate depend on the distance, so they are stored from the node.
fn to_table(score: i32, ply: usize) -> i16 {
    (if score > MATE - 1000 { score + ply as i32 } else if score < 1000 - MATE { score - ply as i32 } else { score }) as i16
}
fn from_table(score: i16, ply: usize) -> i32 {
    let s = score as i32;
    if s > MATE - 1000 { s - ply as i32 } else if s < 1000 - MATE { s + ply as i32 } else { s }
}

impl Engine {
    /// `bits` sets the size of the table: 2^bits entries of 24 bytes.
    pub fn new(bits: u32) -> Self {
        Engine {
            table: vec![Entry::default(); 1 << bits],
            killers: [[Move::default(); 2]; MAX_PLY],
            history: Box::new([[0; 64]; 16]),
            path: vec![],
            nodes: 0,
            stopped: false,
        }
    }

    /// `past` holds the hashes of earlier positions, so repetitions are seen as draws.
    pub fn think(&mut self, p: &Position, past: &[u64], max_depth: u32, stop: Stop) -> Found {
        self.path = past.to_vec();
        self.nodes = 0;
        self.stopped = false;
        self.killers = [[Move::default(); 2]; MAX_PLY];
        self.history.iter_mut().flatten().for_each(|h| *h /= 8);
        let legal = p.legal();
        let mut found = Found { best: legal.first().copied(), ..Default::default() };
        if legal.is_empty() {
            found.score = if p.in_check() { -MATE } else { 0 };
            return found;
        }
        for depth in 1..=max_depth.min(64) {
            let mut width = if depth > 4 { 30 } else { INF };
            let score = loop {
                let (a, b) = ((found.score - width).max(-INF), (found.score + width).min(INF));
                let s = self.search(p, depth as i32, a, b, 0, true, stop);
                if self.stopped || (s > a && s < b) || width >= INF {
                    break s;
                }
                width = if width > 400 { INF } else { width * 4 };
            };
            if self.stopped {
                break;
            }
            let line = self.line(p, depth as usize);
            found = Found { best: line.first().copied().or(found.best), score, depth, nodes: self.nodes, line };
            if legal.len() == 1 && depth >= 5 || found.mate_in().is_some_and(|m| m.unsigned_abs() * 2 < depth) {
                break;
            }
        }
        found.nodes = self.nodes;
        found
    }

    fn line(&self, p: &Position, longest: usize) -> Vec<Move> {
        let mut p = p.clone();
        let mut out = vec![];
        let mut seen = vec![];
        while out.len() < longest && !seen.contains(&p.hash) {
            seen.push(p.hash);
            let e = self.table[p.hash as usize & (self.table.len() - 1)];
            if e.key != p.hash || !p.legal().contains(&e.best) {
                break;
            }
            out.push(e.best);
            p = p.try_move(e.best).unwrap();
        }
        out
    }

    fn order(&self, p: &Position, moves: &[Move], first: Move, ply: usize) -> Vec<(i32, Move)> {
        let mut v: Vec<(i32, Move)> = moves
            .iter()
            .map(|&m| {
                let taken = p.board[m.to as usize] & 7;
                let mover = p.board[m.from as usize];
                let rank = if m == first {
                    1 << 30
                } else if taken > 0 || m.promo == QUEEN {
                    (1 << 24) + VALUE[taken as usize].0 * 16 + VALUE[m.promo as usize].0 * 16 - (mover & 7) as i32
                } else if m == self.killers[ply][0] {
                    (1 << 22) + 1
                } else if m == self.killers[ply][1] {
                    1 << 22
                } else {
                    self.history[mover as usize][m.to as usize]
                };
                (rank, m)
            })
            .collect();
        v.sort_unstable_by_key(|x| -x.0);
        v
    }

    #[allow(clippy::too_many_arguments)]
    fn search(&mut self, p: &Position, mut depth: i32, mut alpha: i32, mut beta: i32, ply: usize, may_pass: bool, stop: Stop) -> i32 {
        if self.nodes.is_multiple_of(2048) && self.nodes > 0 && stop(self.nodes) {
            self.stopped = true;
        }
        if self.stopped {
            return 0;
        }
        if ply > 0 && (p.halfmove >= 100 || self.path.iter().rev().take(p.halfmove as usize).any(|&h| h == p.hash) || bare(p)) {
            return 0;
        }
        let check = p.in_check();
        depth += check as i32;
        if depth <= 0 || ply >= MAX_PLY - 1 {
            return self.quiet(p, alpha, beta, ply);
        }
        self.nodes += 1;
        if ply > 0 {
            alpha = alpha.max(ply as i32 - MATE);
            beta = beta.min(MATE - ply as i32);
            if alpha >= beta {
                return alpha;
            }
        }
        let slot = p.hash as usize & (self.table.len() - 1);
        let e = self.table[slot];
        let mut first = Move::default();
        let pv = beta - alpha > 1;
        if e.key == p.hash {
            first = e.best;
            let s = from_table(e.score, ply);
            if !pv && e.depth as i32 >= depth && (e.bound == 1 || (e.bound == 2 && s >= beta) || (e.bound == 3 && s <= alpha)) {
                return s;
            }
        }
        self.path.push(p.hash);
        let side = if p.black_to_move { BLACK } else { 0 };
        if !pv && !check && beta.abs() < MATE - 1000 {
            let now = evaluate(p);
            if depth <= 3 && now - 110 * depth >= beta {
                self.path.pop();
                return now;
            }
            let has_piece = p.board.iter().any(|&q| (q & BLACK) == side && (KNIGHT..=QUEEN).contains(&(q & 7)));
            if may_pass && depth >= 3 && now >= beta && has_piece {
                let s = -self.search(&p.pass(), depth - 3 - depth / 4, -beta, 1 - beta, ply + 1, false, stop);
                if s >= beta && !self.stopped {
                    self.path.pop();
                    return if s > MATE - 1000 { beta } else { s };
                }
            }
        }
        let mut moves = Vec::with_capacity(48);
        p.pseudo(false, &mut moves);
        let (mut best, mut best_move, start) = (-INF, Move::default(), alpha);
        let mut tried = 0;
        for (_, m) in self.order(p, &moves, first, ply) {
            let Some(n) = p.try_move(m) else { continue };
            tried += 1;
            let calm = p.board[m.to as usize] == 0 && m.promo == 0;
            let s = if tried == 1 {
                -self.search(&n, depth - 1, -beta, -alpha, ply + 1, true, stop)
            } else {
                let mut less = 0;
                if calm && !check && depth >= 3 && tried > 3 {
                    less = 1 + (tried > 10) as i32 + (depth > 6) as i32 - pv as i32;
                }
                let mut s = -self.search(&n, depth - 1 - less, -alpha - 1, -alpha, ply + 1, true, stop);
                if s > alpha && less > 0 {
                    s = -self.search(&n, depth - 1, -alpha - 1, -alpha, ply + 1, true, stop);
                }
                if s > alpha && s < beta {
                    s = -self.search(&n, depth - 1, -beta, -alpha, ply + 1, true, stop);
                }
                s
            };
            if self.stopped {
                self.path.pop();
                return 0;
            }
            if s > best {
                best = s;
                best_move = m;
            }
            alpha = alpha.max(s);
            if alpha >= beta {
                if calm {
                    if self.killers[ply][0] != m {
                        self.killers[ply] = [m, self.killers[ply][0]];
                    }
                    let h = &mut self.history[p.board[m.from as usize] as usize][m.to as usize];
                    *h = (*h + depth * depth).min(1 << 20);
                }
                break;
            }
        }
        self.path.pop();
        if tried == 0 {
            return if check { ply as i32 - MATE } else { 0 };
        }
        let bound = if best >= beta { 2 } else if best > start { 1 } else { 3 };
        self.table[slot] = Entry { key: p.hash, best: best_move, score: to_table(best, ply), depth: depth as i8, bound };
        best
    }

    /// Follows captures until the position is calm enough to judge.
    fn quiet(&mut self, p: &Position, mut alpha: i32, beta: i32, ply: usize) -> i32 {
        self.nodes += 1;
        let check = p.in_check();
        let mut best = -INF;
        if !check || ply >= MAX_PLY - 1 {
            best = evaluate(p);
            if best >= beta || ply >= MAX_PLY - 1 {
                return best;
            }
            alpha = alpha.max(best);
        }
        let stand = best;
        let mut moves = Vec::with_capacity(16);
        p.pseudo(!check, &mut moves);
        for (_, m) in self.order(p, &moves, Move::default(), ply) {
            let gain = VALUE[(p.board[m.to as usize] & 7) as usize].1 + VALUE[m.promo as usize].1;
            if !check && stand + gain + 200 < alpha {
                continue;
            }
            let Some(n) = p.try_move(m) else { continue };
            best = best.max(-self.quiet(&n, -beta, -alpha, ply + 1));
            alpha = alpha.max(best);
            if alpha >= beta {
                break;
            }
        }
        if best == -INF { ply as i32 - MATE } else { best }
    }
}

/// Neither side can ever give mate: bare kings, or one knight or bishop more.
pub fn bare(p: &Position) -> bool {
    let mut small = 0;
    for q in p.board {
        match q & 7 {
            0 | KING => {}
            KNIGHT | BISHOP => small += 1,
            _ => return false,
        }
    }
    small <= 1
}

/// How much a move throws away, looking only at captures.
pub fn surprise(p: &Position, m: Move) -> i32 {
    let mut e = Engine::new(0);
    let before = e.quiet(p, -INF, INF, 0);
    let after = -e.quiet(&p.try_move(m).expect("legal move"), -INF, INF, 0);
    (before - after - 40).clamp(0, 2000)
}
