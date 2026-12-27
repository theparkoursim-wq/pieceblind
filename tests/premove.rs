//! Premove mates, checked by playing them against every defence.

mod common;
use common::Dice;
use pieceblind::chess::{Move, Position};
use pieceblind::premove::{always_mates, Search};

/// Tries every list of moves, with none of the search's shortcuts.
fn by_brute_force(p: &Position, black: bool, line: &mut Vec<Move>, left: u32) -> bool {
    if always_mates(p, black, line) {
        return true;
    }
    if left == 0 {
        return false;
    }
    let pieces: Vec<u8> = (0..64).filter(|&s| p.board[s as usize] > 0 && (p.board[s as usize] >= 8) == black).collect();
    // A list can only use squares its own pieces reach, so all pairs of squares cover it.
    let froms: Vec<u8> = if line.is_empty() { pieces } else { (0..64).collect() };
    for from in froms {
        for to in 0..64 {
            line.push(Move { from, to, promo: 0 });
            let alive = line.len() > 1 || p.legal().contains(line.last().unwrap());
            if alive && by_brute_force(p, black, line, left - 1) {
                return true;
            }
            line.pop();
        }
    }
    false
}

fn placed(kinds: &str, dice: &mut Dice) -> Option<Position> {
    let mut board = [b'.'; 64];
    for k in kinds.bytes() {
        let s = dice.roll(64);
        if board[s] != b'.' {
            return None;
        }
        board[s] = k;
    }
    let rows: Vec<String> = board.chunks(8).map(|r| r.iter().map(|&c| if c == b'.' { '1' } else { c as char }).collect()).collect();
    Position::from_fen(&format!("{} w - - 0 1", rows.join("/"))).ok()
}

#[test]
fn agrees_with_trying_every_list() {
    let runs: Vec<_> = (0..6u64).map(|seed| std::thread::spawn(move || compared(41 + seed * 17))).collect();
    let (yes, no) = runs.into_iter().map(|r| r.join().unwrap()).fold((0, 0), |a, b| (a.0 + b.0, a.1 + b.1));
    assert!(yes > 5 && no > 5, "{yes} {no}");
}
fn compared(seed: u64) -> (i32, i32) {
    let mut dice = Dice(seed);
    let (mut yes, mut no) = (0, 0);
    while yes + no < 10 {
        let Some(p) = placed(["KQk", "KRRk", "KQRk"][dice.roll(3)], &mut dice) else { continue };
        let found = Search::new(u64::MAX).mate(&p, false, 2);
        assert_eq!(found.is_some(), (0..=2).any(|n| by_brute_force(&p, false, &mut vec![], n)), "{}", p.fen());
        if let Some(line) = found {
            assert!(always_mates(&p, false, &line));
            yes += 1;
        } else {
            no += 1;
        }
    }
    (yes, no)
}

#[test]
fn every_long_list_survives_every_defence() {
    let runs: Vec<_> = (0..6u64).map(|seed| std::thread::spawn(move || lengths_found(8 + seed * 31))).collect();
    let mut lengths = [0; 7];
    for r in runs {
        r.join().unwrap().iter().zip(&mut lengths).for_each(|(n, all)| *all += n);
    }
    println!("of 60 random endings, premove mates by length 1..6: {:?}", &lengths[1..]);
    assert!(lengths[3..].iter().sum::<i32>() > 0);
}
fn lengths_found(seed: u64) -> [i32; 7] {
    let mut dice = Dice(seed);
    let mut lengths = [0; 7];
    let mut tried = 0;
    while tried < 10 {
        let Some(p) = placed(["KQRk", "KRRk", "KQQkp"][dice.roll(3)], &mut dice) else { continue };
        tried += 1;
        if let Some(line) = Search::new(300_000).mate(&p, false, 6) {
            assert!(always_mates(&p, false, &line), "{}", p.fen());
            lengths[line.len()] += 1;
        }
    }
    lengths
}

#[test]
fn works_on_the_opponents_turn_and_for_black() {
    // Black's king can only shuffle between h8 and g8 behind its own pawns.
    let p = Position::from_fen("6k1/5ppp/8/8/8/8/8/K3R3 b - - 0 1").unwrap();
    assert!(Search::new(100_000).mate(&p, false, 1).is_none(), "h6 or f8 avoids it");
    let p = Position::from_fen("k3r3/8/8/8/8/8/5PPP/6K1 b - - 0 1").unwrap();
    assert_eq!(Search::new(100_000).mate(&p, true, 1).unwrap()[0].uci(), "e8e1");
}
