//! Works out the moves of a game from pictures that show only the colour of what
//! stands on each square.
//!
//! Between two consecutive positions of chess this is always enough: the mover's
//! colour leaves one square and arrives on another, which names the move. Castling
//! moves two pieces of one colour and is the only move that does. The one thing the
//! colours cannot say is what a pawn became.
//!
//! When moves were missed there can be several explanations. The tracker keeps them
//! all and drops each one when a later picture contradicts it.

use crate::{Game, Look};

/// Most explanations kept at once.
const KEEP: usize = 48;
/// Most moves that may have been missed between two pictures, plus one.
const REACH: usize = 3;
/// Pictures remembered for `recover`.
const TRAIL: usize = 5;

#[derive(Clone, Debug)]
pub struct Line<G: Game> {
    pub game: G,
    pub moves: Vec<G::Move>,
    /// How odd the assumed moves are, in hundredths of a pawn for chess.
    pub cost: i32,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum Seen {
    /// The picture agrees with what was already known.
    Same,
    /// This many moves were added.
    Moved(usize),
    /// The last move was read again and changed. Happens when castling is
    /// photographed after the rook moved but before the king did.
    Corrected,
    /// The last move was taken back.
    TakenBack,
    /// No legal moves explain the picture. These squares disagree.
    Lost(Vec<usize>),
}

#[derive(Clone, Debug)]
pub struct Tracker<G: Game> {
    /// Best explanation first.
    lines: Vec<Line<G>>,
    /// The latest pictures that changed something, each with the explanations before it.
    trail: Vec<(Vec<Line<G>>, Vec<Look>)>,
}

fn differences<G: Game>(g: &G, seen: &[Look]) -> usize {
    (0..G::SQUARES).filter(|&s| seen[s] != Look::Hidden && seen[s] != g.look(s)).count()
}

/// Every way to reach the picture from `line` in exactly `plies` moves.
fn explain<G: Game>(line: &Line<G>, seen: &[Look], plies: usize, out: &mut Vec<Line<G>>) {
    let gap = differences(&line.game, seen);
    if plies == 0 {
        if gap == 0 {
            out.push(line.clone());
        }
        return;
    }
    if gap > plies * G::MOST_CHANGES {
        return;
    }
    for m in line.game.moves() {
        let game = line.game.after(m);
        if plies == 1 && differences(&game, seen) > 0 {
            continue;
        }
        let mut next = Line { game, moves: line.moves.clone(), cost: line.cost };
        next.moves.push(m);
        let found = out.len();
        explain(&next, seen, plies - 1, out);
        if out.len() > found {
            let odd = line.game.surprise(m);
            out[found..].iter_mut().for_each(|l| l.cost += odd);
        }
    }
}

fn explain_all<G: Game>(from: &[Line<G>], seen: &[Look], plies: usize) -> Vec<Line<G>> {
    let mut out = Vec::new();
    for l in from {
        explain(l, seen, plies, &mut out);
    }
    out.sort_by_key(|l| l.cost);
    // Two orders of the same moves reach the same position: the likelier order stays.
    let mut keys = std::collections::HashSet::new();
    out.retain(|l| keys.insert(l.game.key()));
    out.truncate(KEEP);
    out
}

impl<G: Game> Tracker<G> {
    pub fn new(start: G) -> Self {
        Tracker { lines: vec![Line { game: start, moves: vec![], cost: 0 }], trail: vec![] }
    }

    /// The most likely game so far.
    pub fn best(&self) -> &Line<G> {
        &self.lines[0]
    }

    /// Every game that agrees with the pictures, most likely first.
    pub fn lines(&self) -> &[Line<G>] {
        &self.lines
    }

    pub fn observe(&mut self, seen: &[Look]) -> Seen {
        assert_eq!(seen.len(), G::SQUARES);
        let same = explain_all(&self.lines, seen, 0);
        if !same.is_empty() {
            self.lines = same;
            return Seen::Same;
        }
        for plies in 1..=REACH {
            // Three moves deep is only affordable from the likeliest games.
            let from = &self.lines[..self.lines.len().min(if plies > 2 { 6 } else { KEEP })];
            let next = explain_all(from, seen, plies);
            if !next.is_empty() {
                let old = std::mem::replace(&mut self.lines, next);
                self.trail.push((old, seen.to_vec()));
                if self.trail.len() > TRAIL {
                    self.trail.remove(0);
                }
                return Seen::Moved(plies);
            }
            let Some((before, _)) = self.trail.last().filter(|_| plies == 1) else { continue };
            let back = explain_all(before, seen, 0);
            if !back.is_empty() {
                self.lines = back;
                self.trail.pop();
                return Seen::TakenBack;
            }
        }
        if let Some((before, picture)) = self.trail.last_mut() {
            let again = explain_all(before, seen, 1);
            if !again.is_empty() {
                self.lines = again;
                *picture = seen.to_vec();
                return Seen::Corrected;
            }
        }
        let g = &self.lines[0].game;
        Seen::Lost((0..G::SQUARES).filter(|&s| seen[s] != Look::Hidden && seen[s] != g.look(s)).collect())
    }

    /// For when the game stays lost: an earlier picture was probably explained wrongly.
    /// Goes back over the latest pictures, this time weighing explanations of every
    /// length, and returns whether some game agrees with all of them and with `seen`.
    pub fn recover(&mut self, seen: &[Look]) -> bool {
        for back in 1..=self.trail.len() {
            let from = self.trail.len() - back;
            let mut lines = self.trail[from].0.clone();
            let mut trail = vec![];
            let pictures: Vec<Vec<Look>> = self.trail[from..].iter().map(|t| t.1.clone()).chain([seen.to_vec()]).collect();
            for picture in pictures {
                let mut next = vec![];
                for plies in 0..=REACH {
                    let some = &lines[..lines.len().min(if plies > 2 { 6 } else { 24 })];
                    next.extend(explain_all(some, &picture, plies).into_iter().map(|mut l| {
                        // Missing a move is unusual, so longer explanations start behind.
                        l.cost += 40 * plies as i32;
                        l
                    }));
                }
                next.sort_by_key(|l| l.cost);
                next.truncate(KEEP);
                trail.push((std::mem::replace(&mut lines, next), picture));
            }
            if !lines.is_empty() {
                self.lines = lines;
                self.trail.truncate(from);
                self.trail.extend(trail);
                let extra = self.trail.len().saturating_sub(TRAIL);
                self.trail.drain(..extra);
                return true;
            }
        }
        false
    }

    /// Settles what the colours cannot: keeps only the games ending in this move.
    /// Returns false, changing nothing, if there is none.
    pub fn settle(&mut self, last: impl Fn(&G::Move) -> bool) -> bool {
        let keep: Vec<_> = self.lines.iter().filter(|l| l.moves.last().is_some_and(&last)).cloned().collect();
        let found = !keep.is_empty();
        if found {
            self.lines = keep;
        }
        found
    }
}
