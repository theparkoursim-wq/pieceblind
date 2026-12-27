//! Can a game really be followed from colours alone?

mod common;
use common::*;
use pieceblind::chess::Position;
use pieceblind::tracker::{Seen, Tracker};
use pieceblind::Look;
use std::collections::HashMap;

/// The claim the project rests on: two different moves that leave the same colours
/// behind can only be the same pawn becoming different pieces.
#[test]
fn colours_name_every_move_but_the_piece_a_pawn_becomes() {
    let mut dice = Dice(7);
    let mut checked = 0;
    for _ in 0..300 {
        for (_, p) in random_game(&mut dice, 160) {
            let mut seen: HashMap<[Look; 64], (u8, u8)> = HashMap::new();
            for m in p.legal() {
                let to = seen.entry(looks(&p.try_move(m).unwrap())).or_insert((m.from, m.to));
                assert_eq!(*to, (m.from, m.to), "{}", p.fen());
                checked += 1;
            }
        }
    }
    assert!(checked > 500_000, "{checked}");
}

#[test]
fn follows_whole_games_move_by_move() {
    let mut dice = Dice(11);
    for _ in 0..30 {
        let game = random_game(&mut dice, 200);
        let mut t = Tracker::new(Position::default());
        for (i, (m, p)) in game.iter().enumerate() {
            assert_eq!(t.observe(&looks(p)), Seen::Moved(1), "move {i}");
            if m.promo > 0 {
                assert!(t.settle(|x| x.promo == m.promo));
            }
            assert_eq!(t.best().game, *p);
        }
    }
}

#[test]
fn castling_seen_rook_first_is_corrected() {
    let mut t = Tracker::new(Position::from_fen("4k3/8/8/8/8/8/8/4K2R w K - 0 1").unwrap());
    let half = Position::from_fen("4k3/8/8/8/8/8/8/4KR2 b - - 0 1").unwrap();
    let whole = Position::from_fen("4k3/8/8/8/8/8/8/5RK1 b - - 0 1").unwrap();
    assert_eq!(t.observe(&looks(&half)), Seen::Moved(1));
    assert_eq!(t.observe(&looks(&whole)), Seen::Corrected);
    assert_eq!(t.best().moves.iter().map(|m| m.uci()).collect::<Vec<_>>(), ["e1g1"]);
}

#[test]
fn takebacks_hands_and_nonsense() {
    let start = Position::default();
    let e4 = start.try_move(start.find_uci("e2e4").unwrap()).unwrap();
    let mut t = Tracker::new(start.clone());
    // A hand over the kingside hides the move until it leaves.
    let mut hand = looks(&e4);
    (0..64).filter(|s| s % 8 > 2).for_each(|s| hand[s] = Look::Hidden);
    assert_eq!(t.observe(&hand), Seen::Same);
    assert_eq!(t.observe(&looks(&e4)), Seen::Moved(1));
    assert_eq!(t.observe(&looks(&start)), Seen::TakenBack);
    let mut wrong = looks(&start);
    wrong[0] = Look::Black;
    wrong[63] = Look::Empty;
    wrong[27] = Look::White;
    assert_eq!(t.observe(&wrong), Seen::Lost(vec![0, 27, 63]));
    assert_eq!(t.best().game, start, "nonsense must not change the game");
}

/// The camera misses moves: it looks only every second or third one.
/// Prints how often the position is right, first guess and among those kept.
#[test]
fn missed_moves_are_filled_in() {
    let runs: Vec<_> = [2usize, 3].map(|every| std::thread::spawn(move || measure(every))).into_iter().collect();
    for (r, need) in runs.into_iter().zip([0.9, 0.8]) {
        let (first, kept, looks) = r.join().unwrap();
        assert!(first as f64 > need * looks as f64, "{first} of {looks}");
        assert!(kept >= first);
    }
}
fn measure(every: usize) -> (usize, usize, usize) {
    let games: Vec<_> = (0..40u64)
        .map(|g| {
            std::thread::spawn(move || {
                let game = played_game(&mut Dice(23 + g * 977), 100);
                let mut t = Tracker::new(Position::default());
                let (mut n, mut slowest) = ([0; 4], 0);
                for (_, p) in game.iter().skip(every - 1).step_by(every) {
                    let clock = std::time::Instant::now();
                    let lost = matches!(t.observe(&looks(p)), Seen::Lost(_));
                    n[3] += (lost && !t.recover(&looks(p))) as usize;
                    slowest = slowest.max(clock.elapsed().as_millis());
                    n[0] += (t.best().game.hash == p.hash) as usize;
                    n[1] += t.lines().iter().any(|l| l.game.hash == p.hash) as usize;
                    n[2] += 1;
                }
                (n, slowest)
            })
        })
        .collect();
    let all: Vec<_> = games.into_iter().map(|g| g.join().unwrap()).collect();
    let [first, kept, total, lost] = std::array::from_fn(|i| all.iter().map(|x| x.0[i]).sum::<usize>());
    let gone = all.iter().filter(|x| x.0[3] > 0).count();
    let slowest = all.iter().map(|x| x.1).max().unwrap();
    println!("one look every {every} moves: {total} looks, first guess right {first}, true game kept {kept}, lost {lost} in {gone} of 40 games, slowest look {slowest} ms");
    (first, kept, total)
}
