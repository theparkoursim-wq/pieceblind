//! Hunts for long premove mates in random endings: `cargo run --release --example hunt -- KRRkp 5 20`
//! prints lists of at least 5 moves found within 20 seconds.

use pieceblind::chess::Position;
use pieceblind::premove::{always_mates, Search};
use std::time::{Duration, Instant};

fn main() {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let [kinds, least, seconds] = &args[..] else { return eprintln!("usage: hunt <pieces, e.g. KRRkp> <least moves> <seconds>") };
    let (least, seconds): (usize, u64) = (least.parse().unwrap(), seconds.parse().unwrap());
    let mut x = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos() as u64 | 1;
    let clock = Instant::now();
    let mut tried = 0;
    while clock.elapsed() < Duration::from_secs(seconds) {
        let mut board = [b'1'; 64];
        for k in kinds.bytes() {
            x ^= x << 13;
            x ^= x >> 7;
            x ^= x << 17;
            let s = (x >> 20) as usize % 64;
            // Pawns cannot stand on the first or last rank.
            board[if k | 32 == b'p' { 8 + s % 48 } else { s }] = k;
        }
        if kinds.bytes().any(|k| !board.contains(&k)) {
            continue;
        }
        let rows: Vec<&str> = board.chunks(8).map(|r| std::str::from_utf8(r).unwrap()).collect();
        let Ok(p) = Position::from_fen(&format!("{} w - - 0 1", rows.join("/"))) else { continue };
        tried += 1;
        if let Some(line) = Search::new(200_000).mate(&p, false, 8) {
            if line.len() >= least && always_mates(&p, false, &line) {
                let list: Vec<String> = line.iter().map(|m| m.uci()).collect();
                println!("{} | {} | {}", line.len(), p.fen(), list.join(" "));
            }
        }
    }
    println!("{tried} positions tried");
}
