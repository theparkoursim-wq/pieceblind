//! A UCI chess engine, for use from any chess program.

use pieceblind::chess::Position;
use pieceblind::search::Engine;
use std::io::BufRead;
use std::time::{Duration, Instant};

fn main() {
    let mut engine = Engine::new(20);
    let mut p = Position::default();
    let mut past: Vec<u64> = vec![];
    for line in std::io::stdin().lock().lines().map_while(Result::ok) {
        let words: Vec<&str> = line.split_whitespace().collect();
        let number = |name: &str| words.iter().position(|w| *w == name).and_then(|i| words.get(i + 1)).and_then(|w| w.parse::<u64>().ok());
        match words.first().copied().unwrap_or("") {
            "uci" => println!("id name pieceblind {}\nid author theparkoursim-wq\nuciok", env!("CARGO_PKG_VERSION")),
            "isready" => println!("readyok"),
            "ucinewgame" => engine = Engine::new(20),
            "position" => {
                let moves = words.iter().position(|w| *w == "moves").unwrap_or(words.len());
                let start = if words.get(1) == Some(&"fen") { Position::from_fen(&words[2..moves].join(" ")) } else { Ok(Position::default()) };
                match start {
                    Ok(q) => p = q,
                    Err(e) => {
                        println!("info string {e}");
                        continue;
                    }
                }
                past.clear();
                for w in words.iter().skip(moves + 1) {
                    let Some(m) = p.find_uci(w) else {
                        println!("info string illegal move {w}");
                        break;
                    };
                    past.push(p.hash);
                    p = p.try_move(m).unwrap();
                }
            }
            "go" => {
                let (time, step) = if p.black_to_move { ("btime", "binc") } else { ("wtime", "winc") };
                let limit = number("movetime").or(number(time).map(|t| t / 30 + number(step).unwrap_or(0) * 3 / 4)).map(Duration::from_millis);
                let nodes = number("nodes").unwrap_or(u64::MAX);
                let depth = number("depth").unwrap_or(if limit.is_none() && nodes == u64::MAX { 9 } else { 64 }) as u32;
                let start = Instant::now();
                let f = engine.think(&p, &past, depth, &mut |n| n >= nodes || limit.is_some_and(|l| start.elapsed() >= l));
                let score = f.mate_in().map_or(format!("cp {}", f.score), |m| format!("mate {m}"));
                let line: Vec<String> = f.line.iter().map(|m| m.uci()).collect();
                println!("info depth {} score {score} nodes {} time {} pv {}", f.depth, f.nodes, start.elapsed().as_millis(), line.join(" "));
                println!("bestmove {}", f.best.map_or("0000".into(), |m| m.uci()));
            }
            "d" => println!("{}", p.fen()),
            "quit" => break,
            _ => {}
        }
    }
}
