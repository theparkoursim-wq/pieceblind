//! The rules and the engine, against published numbers and known mates.

use pieceblind::chess::{Position, START};
use pieceblind::search::{Engine, MATE};

fn perft(fen: &str, counts: &[u64]) {
    let p = Position::from_fen(fen).unwrap();
    for (i, &n) in counts.iter().enumerate() {
        assert_eq!(p.perft(i as u32 + 1), n, "{fen} at depth {}", i + 1);
    }
}

// Counts from https://www.chessprogramming.org/Perft_Results
#[test]
fn perft_start() {
    perft(START, &[20, 400, 8902, 197281, 4865609]);
}
#[test]
fn perft_castling_and_pins() {
    perft("r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R w KQkq - 0 1", &[48, 2039, 97862, 4085603]);
}
#[test]
fn perft_en_passant() {
    perft("8/2p5/3p4/KP5r/1R3p1k/8/4P1P1/8 w - - 0 1", &[14, 191, 2812, 43238, 674624]);
}
#[test]
fn perft_promotions() {
    perft("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1", &[6, 264, 9467, 422333]);
}
#[test]
fn perft_position_five() {
    perft("rnbq1k1r/pp1Pbppp/2p5/8/2B5/8/PPP1NnPP/RNBQK2R w KQ - 1 8", &[44, 1486, 62379, 2103487]);
}

fn walk(p: &Position, depth: u32) {
    assert_eq!(p.hash, p.full_hash(), "{}", p.fen());
    if depth > 0 {
        for m in p.legal() {
            walk(&p.try_move(m).unwrap(), depth - 1);
        }
    }
}
#[test]
fn the_running_hash_equals_one_made_from_scratch() {
    walk(&Position::from_fen("r3k2r/Pppp1ppp/1b3nbN/nP6/BBP1P3/q4N2/Pp1P2PP/R2Q1RK1 w kq - 0 1").unwrap(), 3);
}

#[test]
fn fen_survives_a_round_trip() {
    for fen in [START, "r3k2r/p1ppqpb1/bn2pnp1/3PN3/1p2P3/2N2Q1p/PPPBBPPP/R3K2R b Kq - 3 17"] {
        assert_eq!(Position::from_fen(fen).unwrap().fen(), fen);
    }
    for bad in ["", "8/8/8/8/8/8/8/8 w - - 0 1", "9k/8/8/8/8/8/8/K7 w - - 0 1", "rnbqkbnrr/8/8/8/8/8/8/K7 w - - 0 1"] {
        assert!(Position::from_fen(bad).is_err(), "{bad}");
    }
}

#[test]
fn moves_are_written_the_standard_way() {
    let san = |fen: &str, uci: &str| {
        let p = Position::from_fen(fen).unwrap();
        p.san(p.find_uci(uci).unwrap())
    };
    assert_eq!(san(START, "g1f3"), "Nf3");
    assert_eq!(san("4k3/8/8/8/8/8/8/R3K2R w KQ - 0 1", "e1g1"), "O-O");
    assert_eq!(san("6k1/8/8/8/8/8/K7/R6R w - - 0 1", "a1d1"), "Rad1");
    assert_eq!(san("2k5/8/8/R7/8/8/8/R6K w - - 0 1", "a1a3"), "R1a3");
    assert_eq!(san("3r3k/4P3/8/8/8/8/8/K7 w - - 0 1", "e7d8q"), "exd8=Q+");
    assert_eq!(san("6k1/5ppp/8/8/8/8/8/K3R3 w - - 0 1", "e1e8"), "Re8#");
}

fn finds(fen: &str, best: &str, mate: Option<i32>) {
    let p = Position::from_fen(fen).unwrap();
    let f = Engine::new(18).think(&p, &[], 64, &mut |n| n > 400_000);
    assert_eq!(p.san(f.best.unwrap()), best, "{fen} {f:?}");
    assert_eq!(f.mate_in(), mate, "{fen}");
}

#[test]
fn finds_forced_mates() {
    finds("6k1/5ppp/8/8/8/8/8/K3R3 w - - 0 1", "Re8#", Some(1));
    // A smothered mate: the queen gives herself up.
    finds("r6k/6pp/7N/8/8/1Q6/8/6K1 w - - 0 1", "Qg8+", Some(2));
    finds("kbK5/pp6/1P6/8/8/8/8/R7 w - - 0 1", "Ra6", Some(2));
}

#[test]
fn takes_a_free_queen_and_knows_when_the_game_is_over() {
    let p = Position::from_fen("3q2k1/8/8/8/3Q4/8/7P/7K w - - 0 1").unwrap();
    let f = Engine::new(16).think(&p, &[], 6, &mut |_| false);
    assert!(p.san(f.best.unwrap()).starts_with("Qxd8") && f.score > 900, "{f:?}");
    let stale = Position::from_fen("7k/5Q2/6K1/8/8/8/8/8 b - - 0 1").unwrap();
    let f = Engine::new(10).think(&stale, &[], 5, &mut |_| false);
    assert_eq!((f.best, f.score), (None, 0));
    let mated = Position::from_fen("7k/6Q1/6K1/8/8/8/8/8 b - - 0 1").unwrap();
    assert_eq!(Engine::new(10).think(&mated, &[], 5, &mut |_| false).score, -MATE);
}
