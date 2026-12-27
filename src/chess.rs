//! The rules of chess: positions, legal moves, FEN and move notation.

use crate::{Game, Look};

pub const PAWN: u8 = 1;
pub const KNIGHT: u8 = 2;
pub const BISHOP: u8 = 3;
pub const ROOK: u8 = 4;
pub const QUEEN: u8 = 5;
pub const KING: u8 = 6;
/// Added to a piece kind to make it black.
pub const BLACK: u8 = 8;
const NONE: u8 = 64;

pub const START: &str = "rnbqkbnr/pppppppp/8/8/8/8/PPPPPPPP/RNBQKBNR w KQkq - 0 1";

/// Squares run from a1 = 0, b1 = 1 up to h8 = 63.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Default, Hash)]
pub struct Move {
    pub from: u8,
    pub to: u8,
    /// The piece kind a pawn becomes, or 0.
    pub promo: u8,
}

impl Move {
    pub fn uci(self) -> String {
        let mut s = square(self.from) + &square(self.to);
        if self.promo > 0 {
            s.push(b".pnbrqk"[self.promo as usize] as char);
        }
        s
    }
}

pub fn square(s: u8) -> String {
    format!("{}{}", (b'a' + s % 8) as char, s / 8 + 1)
}

#[derive(Clone, PartialEq, Eq, Debug)]
pub struct Position {
    pub board: [u8; 64],
    pub black_to_move: bool,
    /// Bits: 1 white short, 2 white long, 4 black short, 8 black long.
    pub castling: u8,
    /// Square behind a pawn that just moved two, or 64.
    pub en_passant: u8,
    pub halfmove: u16,
    pub fullmove: u16,
    kings: [u8; 2],
    pub hash: u64,
}

/// One round of splitmix64: a fixed, well mixed number for each key.
const fn mix(key: u64) -> u64 {
    let mut z = key.wrapping_mul(0x9E37_79B9_7F4A_7C15).wrapping_add(0x1234_5678_9ABC_DEF1);
    z = (z ^ (z >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    z = (z ^ (z >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    z ^ (z >> 31)
}

const fn piece_keys() -> [[u64; 64]; 15] {
    let mut t = [[0; 64]; 15];
    let mut p = 0;
    while p < 15 {
        let mut s = 0;
        while s < 64 {
            t[p][s] = mix((p * 64 + s) as u64 + 1);
            s += 1;
        }
        p += 1;
    }
    t
}
static KEYS: [[u64; 64]; 15] = piece_keys();
const SIDE_KEY: u64 = mix(5000);

const KNIGHT_STEPS: [(i8, i8); 8] = [(1, 2), (2, 1), (2, -1), (1, -2), (-1, -2), (-2, -1), (-2, 1), (-1, 2)];
const LINES: [(i8, i8); 8] = [(0, 1), (0, -1), (1, 0), (-1, 0), (1, 1), (1, -1), (-1, 1), (-1, -1)];

fn step(s: u8, (df, dr): (i8, i8)) -> Option<u8> {
    let f = (s % 8) as i8 + df;
    let r = (s / 8) as i8 + dr;
    ((0..8).contains(&f) && (0..8).contains(&r)).then_some((r * 8 + f) as u8)
}

/// Castling rights lost when something leaves or lands on a square.
fn rights_lost(s: u8) -> u8 {
    match s {
        0 => 2,
        4 => 3,
        7 => 1,
        56 => 8,
        60 => 12,
        63 => 4,
        _ => 0,
    }
}

impl Default for Position {
    fn default() -> Self {
        Position::from_fen(START).unwrap()
    }
}

impl Position {
    pub fn from_fen(fen: &str) -> Result<Position, String> {
        let mut parts = fen.split_whitespace();
        let rows: Vec<&str> = parts.next().ok_or("empty FEN")?.split('/').collect();
        if rows.len() != 8 {
            return Err(format!("a FEN needs 8 rows, this has {}", rows.len()));
        }
        let mut board = [0u8; 64];
        for (i, row) in rows.iter().enumerate() {
            let mut file = 0;
            for c in row.chars() {
                if let Some(n) = c.to_digit(10) {
                    file += n as usize;
                    continue;
                }
                let kind = "pnbrqk".find(c.to_ascii_lowercase()).ok_or(format!("unknown piece {c}"))? as u8 + 1;
                if file > 7 {
                    return Err(format!("row {row} is too long"));
                }
                board[(7 - i) * 8 + file] = kind + if c.is_lowercase() { BLACK } else { 0 };
                file += 1;
            }
            if file != 8 {
                return Err(format!("row {row} does not have 8 squares"));
            }
        }
        let king = |k: u8| -> Result<u8, String> {
            let found: Vec<usize> = (0..64).filter(|&s| board[s] == k).collect();
            if found.len() == 1 { Ok(found[0] as u8) } else { Err("each side needs exactly one king".into()) }
        };
        let kings = [king(KING)?, king(KING + BLACK)?];
        let black_to_move = parts.next() == Some("b");
        let mut castling = 0;
        for c in parts.next().unwrap_or("-").chars() {
            let (bit, k, r, p) = match c {
                'K' => (1, 4, 7, 0),
                'Q' => (2, 4, 0, 0),
                'k' => (4, 60, 63, BLACK),
                'q' => (8, 60, 56, BLACK),
                _ => continue,
            };
            if board[k] == KING + p && board[r] == ROOK + p {
                castling |= bit;
            }
        }
        let en_passant = match parts.next().unwrap_or("-").as_bytes() {
            [f @ b'a'..=b'h', r @ (b'3' | b'6')] => (r - b'1') * 8 + f - b'a',
            _ => NONE,
        };
        let halfmove = parts.next().and_then(|x| x.parse().ok()).unwrap_or(0);
        let fullmove = parts.next().and_then(|x| x.parse().ok()).unwrap_or(1);
        let mut p = Position { board, black_to_move, castling, en_passant, halfmove, fullmove, kings, hash: 0 };
        p.hash = p.full_hash();
        if p.attacked(p.kings[!black_to_move as usize], black_to_move) {
            return Err("the side that just moved is still in check".into());
        }
        Ok(p)
    }

    pub fn fen(&self) -> String {
        let mut s = String::new();
        for r in (0..8).rev() {
            let mut gap = 0;
            for f in 0..8 {
                let p = self.board[r * 8 + f];
                if p == 0 {
                    gap += 1;
                    continue;
                }
                if gap > 0 {
                    s += &gap.to_string();
                    gap = 0;
                }
                let c = b".pnbrqk"[(p & 7) as usize] as char;
                s.push(if p < BLACK { c.to_ascii_uppercase() } else { c });
            }
            if gap > 0 {
                s += &gap.to_string();
            }
            if r > 0 {
                s.push('/');
            }
        }
        let rights: String = "KQkq".chars().enumerate().filter(|(i, _)| self.castling >> i & 1 == 1).map(|x| x.1).collect();
        format!(
            "{s} {} {} {} {} {}",
            if self.black_to_move { 'b' } else { 'w' },
            if rights.is_empty() { "-" } else { &rights },
            if self.en_passant == NONE { "-".into() } else { square(self.en_passant) },
            self.halfmove,
            self.fullmove
        )
    }

    pub fn full_hash(&self) -> u64 {
        let mut h = self.state_hash();
        for s in 0..64 {
            if self.board[s] > 0 {
                h ^= KEYS[self.board[s] as usize][s];
            }
        }
        h
    }

    fn state_hash(&self) -> u64 {
        mix(6000 + self.castling as u64) ^ mix(7000 + self.en_passant as u64) ^ if self.black_to_move { SIDE_KEY } else { 0 }
    }

    /// Does the given side attack this square?
    pub fn attacked(&self, s: u8, by_black: bool) -> bool {
        let side = if by_black { BLACK } else { 0 };
        let at = |x: Option<u8>| x.map_or(0, |x| self.board[x as usize]);
        // A black pawn attacks downwards, so it sits one rank above its target.
        let dr = if by_black { 1 } else { -1 };
        if at(step(s, (-1, dr))) == PAWN + side || at(step(s, (1, dr))) == PAWN + side {
            return true;
        }
        if KNIGHT_STEPS.iter().any(|&d| at(step(s, d)) == KNIGHT + side) {
            return true;
        }
        for (i, &d) in LINES.iter().enumerate() {
            let slider = if i < 4 { ROOK } else { BISHOP } + side;
            let mut x = step(s, d);
            let mut first = true;
            while let Some(t) = x {
                let p = self.board[t as usize];
                if p > 0 {
                    if p == slider || p == QUEEN + side || (first && p == KING + side) {
                        return true;
                    }
                    break;
                }
                first = false;
                x = step(t, d);
            }
        }
        false
    }

    /// How many squares the bishop, rook or queen on `s` can see.
    pub fn reach(&self, s: u8) -> u32 {
        let lines = match self.board[s as usize] & 7 {
            ROOK => &LINES[..4],
            BISHOP => &LINES[4..],
            _ => &LINES[..],
        };
        let mut n = 0;
        for &d in lines {
            let mut x = step(s, d);
            while let Some(t) = x {
                n += 1;
                x = if self.board[t as usize] == 0 { step(t, d) } else { None };
            }
        }
        n
    }

    pub fn in_check(&self) -> bool {
        self.attacked(self.kings[self.black_to_move as usize], !self.black_to_move)
    }

    /// Moves that obey how pieces move, but may leave the king in check.
    pub fn pseudo(&self, only_captures: bool, out: &mut Vec<Move>) {
        let side = if self.black_to_move { BLACK } else { 0 };
        let enemy = |p: u8| p > 0 && (p & BLACK) != side;
        for from in 0..64u8 {
            let p = self.board[from as usize];
            if p == 0 || (p & BLACK) != side {
                continue;
            }
            let mut add = |to: u8| out.push(Move { from, to, promo: 0 });
            match p & 7 {
                PAWN => {
                    let (dr, home, last) = if side == 0 { (1, 1, 7) } else { (-1, 6, 0) };
                    let mut push = |to: u8| {
                        if to / 8 == last {
                            for promo in [QUEEN, KNIGHT, ROOK, BISHOP] {
                                out.push(Move { from, to, promo });
                            }
                        } else {
                            out.push(Move { from, to, promo: 0 });
                        }
                    };
                    for df in [-1, 1] {
                        if let Some(to) = step(from, (df, dr)) {
                            if enemy(self.board[to as usize]) || to == self.en_passant {
                                push(to);
                            }
                        }
                    }
                    if let Some(to) = step(from, (0, dr)) {
                        if self.board[to as usize] == 0 {
                            if !only_captures || to / 8 == last {
                                push(to);
                            }
                            if from / 8 == home && !only_captures {
                                let two = step(to, (0, dr)).unwrap();
                                if self.board[two as usize] == 0 {
                                    push(two);
                                }
                            }
                        }
                    }
                }
                kind @ (KNIGHT | KING) => {
                    let steps = if kind == KNIGHT { &KNIGHT_STEPS } else { &LINES };
                    for &d in steps {
                        if let Some(to) = step(from, d) {
                            let q = self.board[to as usize];
                            if enemy(q) || (q == 0 && !only_captures) {
                                add(to);
                            }
                        }
                    }
                    if kind == KING && !only_captures {
                        let rights = if side == 0 { self.castling } else { self.castling >> 2 };
                        let free = |a: u8, b: u8| (a..=b).all(|s| self.board[s as usize] == 0);
                        let safe = |a: u8, b: u8| (a..=b).all(|s| !self.attacked(s, side == 0));
                        if rights & 1 > 0 && free(from + 1, from + 2) && safe(from, from + 2) {
                            add(from + 2);
                        }
                        if rights & 2 > 0 && free(from - 3, from - 1) && safe(from - 2, from) {
                            add(from - 2);
                        }
                    }
                }
                kind => {
                    let lines = match kind {
                        ROOK => &LINES[..4],
                        BISHOP => &LINES[4..],
                        _ => &LINES[..],
                    };
                    for &d in lines {
                        let mut x = step(from, d);
                        while let Some(to) = x {
                            let q = self.board[to as usize];
                            if enemy(q) || (q == 0 && !only_captures) {
                                add(to);
                            }
                            if q > 0 {
                                break;
                            }
                            x = step(to, d);
                        }
                    }
                }
            }
        }
    }

    fn put(&mut self, s: u8, p: u8) {
        let old = self.board[s as usize];
        if old > 0 {
            self.hash ^= KEYS[old as usize][s as usize];
        }
        if p > 0 {
            self.hash ^= KEYS[p as usize][s as usize];
        }
        self.board[s as usize] = p;
    }

    /// Plays a pseudo-legal move. None if it leaves the mover's king in check.
    pub fn try_move(&self, m: Move) -> Option<Position> {
        let mut n = self.clone();
        let black = self.black_to_move;
        let side = if black { BLACK } else { 0 };
        let p = self.board[m.from as usize];
        let taken = self.board[m.to as usize];
        n.hash ^= self.state_hash();
        n.put(m.from, 0);
        n.put(m.to, if m.promo > 0 { m.promo + side } else { p });
        n.en_passant = NONE;
        match p & 7 {
            PAWN => {
                if m.to == self.en_passant {
                    n.put(if black { m.to + 8 } else { m.to - 8 }, 0);
                } else if m.to.abs_diff(m.from) == 16 {
                    // Only recorded when a pawn stands ready to use it.
                    let ready = [-1, 1].iter().any(|&d| step(m.to, (d, 0)).is_some_and(|s| self.board[s as usize] == PAWN + (side ^ BLACK)));
                    if ready {
                        n.en_passant = (m.to + m.from) / 2;
                    }
                }
            }
            KING => {
                n.kings[black as usize] = m.to;
                if m.to.abs_diff(m.from) == 2 {
                    let (a, b) = if m.to > m.from { (m.to + 1, m.to - 1) } else { (m.to - 2, m.to + 1) };
                    n.put(a, 0);
                    n.put(b, ROOK + side);
                }
            }
            _ => {}
        }
        if n.attacked(n.kings[black as usize], !black) {
            return None;
        }
        n.castling &= !(rights_lost(m.from) | rights_lost(m.to));
        n.halfmove = if p & 7 == PAWN || taken > 0 { 0 } else { self.halfmove + 1 };
        n.fullmove += black as u16;
        n.black_to_move = !black;
        n.hash ^= n.state_hash();
        Some(n)
    }

    /// Hands the turn over without moving. Used only inside the search.
    pub fn pass(&self) -> Position {
        let mut n = self.clone();
        n.hash ^= self.state_hash();
        n.en_passant = NONE;
        n.black_to_move = !self.black_to_move;
        n.halfmove += 1;
        n.hash ^= n.state_hash();
        n
    }

    pub fn legal(&self) -> Vec<Move> {
        let mut v = Vec::with_capacity(48);
        self.pseudo(false, &mut v);
        v.retain(|&m| self.try_move(m).is_some());
        v
    }

    pub fn find_uci(&self, uci: &str) -> Option<Move> {
        self.legal().into_iter().find(|m| m.uci() == uci)
    }

    /// Standard notation, such as Nbd7, exd6 or O-O+.
    pub fn san(&self, m: Move) -> String {
        let kind = self.board[m.from as usize] & 7;
        let mut s = String::new();
        if kind == KING && m.to.abs_diff(m.from) == 2 {
            s += if m.to > m.from { "O-O" } else { "O-O-O" };
        } else {
            let takes = self.board[m.to as usize] > 0 || (kind == PAWN && m.to % 8 != m.from % 8);
            if kind == PAWN {
                if takes {
                    s.push((b'a' + m.from % 8) as char);
                }
            } else {
                s.push(b".PNBRQK"[kind as usize] as char);
                let twins: Vec<u8> = self
                    .legal()
                    .iter()
                    .filter(|o| o.to == m.to && o.from != m.from && self.board[o.from as usize] & 7 == kind)
                    .map(|o| o.from)
                    .collect();
                if !twins.is_empty() {
                    let name = square(m.from);
                    if twins.iter().all(|t| t % 8 != m.from % 8) {
                        s += &name[..1];
                    } else if twins.iter().all(|t| t / 8 != m.from / 8) {
                        s += &name[1..];
                    } else {
                        s += &name;
                    }
                }
            }
            if takes {
                s.push('x');
            }
            s += &square(m.to);
            if m.promo > 0 {
                s.push('=');
                s.push(b".PNBRQK"[m.promo as usize] as char);
            }
        }
        if let Some(n) = self.try_move(m) {
            if n.in_check() {
                s.push(if n.legal().is_empty() { '#' } else { '+' });
            }
        }
        s
    }

    /// Counts the positions reachable in `depth` moves. The standard test of a move generator.
    pub fn perft(&self, depth: u32) -> u64 {
        if depth == 0 {
            return 1;
        }
        let mut v = Vec::with_capacity(48);
        self.pseudo(false, &mut v);
        v.iter().filter_map(|&m| self.try_move(m)).map(|n| n.perft(depth - 1)).sum()
    }
}

impl Game for Position {
    type Move = Move;
    const SQUARES: usize = 64;

    fn moves(&self) -> Vec<Move> {
        self.legal()
    }

    fn after(&self, m: Move) -> Self {
        self.try_move(m).expect("legal move")
    }

    fn look(&self, s: usize) -> Look {
        match self.board[s] {
            0 => Look::Empty,
            p if p < BLACK => Look::White,
            _ => Look::Black,
        }
    }

    fn key(&self) -> u64 {
        self.hash
    }

    fn surprise(&self, m: Move) -> i32 {
        crate::search::surprise(self, m)
    }
}
