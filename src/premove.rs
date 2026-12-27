//! Premove mates: one fixed list of moves that gives mate whatever the opponent does.
//!
//! An ordinary "mate in 5" is a tree, with a different answer to every defence. This
//! looks for a mate that needs no answers, so all of it can be entered in advance. The
//! search moves through sets of positions: every position the game could be in, given
//! our moves and all possible replies. A move is allowed only if it is legal in every
//! one of them, and the list is finished when each has ended in mate.

use crate::chess::{Move, Position};
use std::collections::HashSet;

/// Sets larger than this are given up on.
const WIDEST: usize = 3000;

pub struct Search {
    /// Positions that may still be looked at.
    pub budget: u64,
    failed: HashSet<(u64, u32)>,
}

impl Search {
    pub fn new(budget: u64) -> Self {
        Search { budget, failed: HashSet::new() }
    }

    /// The shortest such list for `black` or white, up to `longest` moves. It may be the
    /// opponent's turn, which is when premoves are entered. None means that there is none
    /// or, if the budget reached zero, that none was found in time.
    pub fn mate(&mut self, p: &Position, black: bool, longest: u32) -> Option<Vec<Move>> {
        let mut set = vec![p.clone()];
        if p.black_to_move != black {
            set = replies(p);
        }
        if set.is_empty() {
            return None;
        }
        (1..=longest).find_map(|n| {
            let mut line = vec![];
            self.go(&set, n, &mut line).then_some(line)
        })
    }

    fn go(&mut self, set: &[Position], left: u32, line: &mut Vec<Move>) -> bool {
        // The order of a set does not matter, so neither may its key.
        let key = (set.iter().fold(0u64, |k, p| k.wrapping_add(p.hash)), left);
        if self.budget == 0 || self.failed.contains(&key) {
            return false;
        }
        let mut shared = set[0].legal();
        for p in &set[1..] {
            if shared.is_empty() {
                break;
            }
            let legal = p.legal();
            shared.retain(|m| legal.contains(m));
        }
        let mut next: Vec<(Move, Vec<Position>)> = vec![];
        'moves: for m in shared {
            let mut after = vec![];
            let mut known = HashSet::new();
            for p in set {
                self.budget = self.budget.saturating_sub(1);
                let n = p.try_move(m).unwrap();
                let check = n.in_check();
                if left == 1 && !check {
                    continue 'moves;
                }
                let answers = replies(&n);
                if answers.is_empty() {
                    if check {
                        continue; // Mate: this game is over.
                    }
                    continue 'moves; // Stalemate.
                }
                if left == 1 {
                    continue 'moves;
                }
                after.extend(answers.into_iter().filter(|a| known.insert(a.hash)));
                if after.len() > WIDEST {
                    continue 'moves;
                }
            }
            if after.is_empty() {
                line.push(m);
                return true;
            }
            next.push((m, after));
        }
        next.sort_by_key(|x| x.1.len());
        for (m, after) in next {
            line.push(m);
            if self.go(&after, left - 1, line) {
                return true;
            }
            line.pop();
        }
        if self.budget > 0 {
            self.failed.insert(key);
        }
        false
    }
}

fn replies(p: &Position) -> Vec<Position> {
    p.legal().into_iter().filter_map(|m| p.try_move(m)).collect()
}

/// Plays the list against every possible defence. True if all of them end in mate.
pub fn always_mates(p: &Position, black: bool, line: &[Move]) -> bool {
    let answers = p.legal();
    if p.black_to_move != black {
        return if answers.is_empty() { p.in_check() } else { answers.iter().all(|&m| always_mates(&p.try_move(m).unwrap(), black, line)) };
    }
    match line {
        [m, rest @ ..] => answers.contains(m) && always_mates(&p.try_move(*m).unwrap(), black, rest),
        [] => false,
    }
}
