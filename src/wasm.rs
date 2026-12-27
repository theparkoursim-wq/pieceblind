//! Plain C exports for the web page. The page writes into `buffer` and reads text back.
//!
//! The page runs two copies of this module: one watches, the other thinks, so that a
//! long think never makes the camera stutter.

use crate::chess::{square, Move, Position};
use crate::premove::Search;
use crate::search::Engine;
use crate::tracker::{Seen, Tracker};
use crate::vision::{Eye, Frame};
use crate::Look;
use std::cell::RefCell;

struct App {
    buffer: Vec<u8>,
    text: String,
    size: (usize, usize),
    eye: Option<Eye>,
    start: Position,
    tracker: Tracker<Position>,
    seen: [Look; 64],
    engine: Option<Engine>,
}

thread_local! {
    static APP: RefCell<App> = RefCell::new(App {
        buffer: vec![],
        text: String::new(),
        size: (0, 0),
        eye: None,
        start: Position::default(),
        tracker: Tracker::new(Position::default()),
        seen: [Look::Hidden; 64],
        engine: None,
    });
}

fn with<R>(f: impl FnOnce(&mut App) -> R) -> R {
    APP.with(|a| f(&mut a.borrow_mut()))
}

impl App {
    fn string(&self, len: usize) -> String {
        String::from_utf8_lossy(&self.buffer[..len.min(self.buffer.len())]).into_owned()
    }
    fn frame(&self) -> Frame<'_> {
        Frame { pixels: &self.buffer, width: self.size.0, height: self.size.1 }
    }
}

/// Makes room for `len` bytes and says where they go.
#[no_mangle]
pub extern "C" fn reserve(len: usize) -> *mut u8 {
    with(|a| {
        a.buffer.resize(len, 0);
        a.buffer.as_mut_ptr()
    })
}
#[no_mangle]
pub extern "C" fn text() -> *const u8 {
    with(|a| a.text.as_ptr())
}
#[no_mangle]
pub extern "C" fn text_len() -> usize {
    with(|a| a.text.len())
}
#[no_mangle]
pub extern "C" fn frame_size(width: usize, height: usize) {
    with(|a| a.size = (width, height));
}

/// Starts following a game from the FEN in the buffer. Returns 1, or 0 with a reason in the text.
#[no_mangle]
pub extern "C" fn new_game(len: usize) -> i32 {
    with(|a| match Position::from_fen(&a.string(len)) {
        Ok(p) => {
            a.start = p.clone();
            a.tracker = Tracker::new(p);
            1
        }
        Err(e) => {
            a.text = e;
            0
        }
    })
}

/// Learns the board from the frame in the buffer and the position being followed.
#[no_mangle]
pub extern "C" fn learn(x0: f64, y0: f64, x1: f64, y1: f64, x2: f64, y2: f64, x3: f64, y3: f64) -> i32 {
    with(|a| {
        let corners = [[x0, y0], [x1, y1], [x2, y2], [x3, y3]];
        match Eye::learn(&a.frame(), corners, &a.tracker.best().game) {
            Ok(eye) => {
                // Where every corner of every square falls in the picture.
                let grid: Vec<String> = (0..81).map(|i| eye.point((i % 9) as f64, (i / 9) as f64)).map(|[x, y]| format!("[{x:.1},{y:.1}]")).collect();
                a.text = format!("{{\"clarity\":{:.1},\"grid\":[{}]}}", eye.clarity, grid.join(","));
                a.eye = Some(eye);
                1
            }
            Err(e) => {
                a.text = e.into();
                0
            }
        }
    })
}

/// Reads the frame in the buffer: 64 digits, a1 first. 0 empty, 1 white, 2 black, 3 hidden.
#[no_mangle]
pub extern "C" fn look() -> i32 {
    with(|a| {
        let Some(eye) = &a.eye else { return 0 };
        a.seen = eye.read(&a.frame());
        a.text = a.seen.iter().map(|l| (b'0' + *l as u8) as char).collect();
        1
    })
}

/// Explains the last look as moves, and describes the game.
#[no_mangle]
pub extern "C" fn follow() {
    with(|a| {
        let news = match a.tracker.observe(&a.seen) {
            Seen::Same => "\"same\"".into(),
            Seen::Moved(n) => format!("\"moved\",\"plies\":{n}"),
            Seen::Corrected => "\"corrected\"".into(),
            Seen::TakenBack => "\"back\"".into(),
            Seen::Lost(s) => format!("\"lost\",\"squares\":{s:?}"),
        };
        if !news.contains("lost") {
            let frame = Frame { pixels: &a.buffer, width: a.size.0, height: a.size.1 };
            if let Some(eye) = &mut a.eye {
                eye.adapt(&frame, &a.tracker.best().game);
            }
        }
        a.text = describe(a, &news);
    })
}

/// After staying lost for a while: looks for an earlier misunderstanding.
#[no_mangle]
pub extern "C" fn recover() -> i32 {
    with(|a| {
        let seen = a.seen;
        let found = a.tracker.recover(&seen);
        a.text = describe(a, "\"recovered\"");
        found as i32
    })
}

#[no_mangle]
pub extern "C" fn state() {
    with(|a| a.text = describe(a, "\"same\""));
}

/// Says that the last pawn became another piece (2 knight, 3 bishop, 4 rook, 5 queen).
#[no_mangle]
pub extern "C" fn settle(promo: u8) -> i32 {
    with(|a| a.tracker.settle(|m| m.promo == promo) as i32)
}

fn describe(a: &App, news: &str) -> String {
    let best = a.tracker.best();
    let mut p = a.start.clone();
    let mut san = vec![];
    let mut past = vec![];
    for &m in &best.moves {
        san.push(format!("\"{}\"", p.san(m)));
        past.push(format!("\"{:x}\"", p.hash));
        p = p.try_move(m).unwrap();
    }
    let legal: Vec<String> = p.legal().iter().map(|m| format!("\"{}\"", m.uci())).collect();
    let last = best.moves.last().map_or("null".into(), |m| format!("\"{}\"", m.uci()));
    format!(
        "{{\"news\":{news},\"fen\":\"{}\",\"san\":[{}],\"past\":[{}],\"last\":{last},\"games\":{},\"legal\":[{}],\"check\":{}}}",
        p.fen(),
        san.join(","),
        past.join(","),
        a.tracker.lines().len(),
        legal.join(","),
        p.in_check()
    )
}

/// The FEN after a move given as "FEN|uci". Lets the page's practice camera move pieces.
#[no_mangle]
pub extern "C" fn play(len: usize) -> i32 {
    with(|a| {
        let s = a.string(len);
        let Some((fen, uci)) = s.split_once('|') else { return 0 };
        let next = Position::from_fen(fen).ok().and_then(|p| p.find_uci(uci).and_then(|m| p.try_move(m)));
        a.text = next.as_ref().map(|p| p.fen()).unwrap_or_default();
        next.is_some() as i32
    })
}

/// Searches "FEN|hash hash ..." and describes the best move.
#[no_mangle]
pub extern "C" fn think(len: usize, nodes: f64, depth: u32) -> i32 {
    with(|a| {
        let s = a.string(len);
        let (fen, past) = s.split_once('|').unwrap_or((&s, ""));
        let Ok(p) = Position::from_fen(fen) else { return 0 };
        let past: Vec<u64> = past.split_whitespace().filter_map(|h| u64::from_str_radix(h, 16).ok()).collect();
        let f = a.engine.get_or_insert_with(|| Engine::new(18)).think(&p, &past, depth, &mut |n| n as f64 >= nodes);
        let sign = if p.black_to_move { -1 } else { 1 };
        a.text = format!(
            "{{\"score\":{},\"mate\":{},\"depth\":{},\"nodes\":{},\"line\":{}}}",
            sign * f.score,
            f.mate_in().map_or("null".into(), |m| (m * sign).to_string()),
            f.depth,
            f.nodes,
            line(&p, &f.line)
        );
        1
    })
}

/// Looks for a premove mate for white (0) or black (1) from the FEN in the buffer.
#[no_mangle]
pub extern "C" fn premoves(len: usize, black: i32, longest: u32, budget: f64) -> i32 {
    with(|a| {
        let Ok(p) = Position::from_fen(&a.string(len)) else { return 0 };
        let mut s = Search::new(budget as u64);
        let found = s.mate(&p, black == 1, longest);
        // The squares are enough: the replies in between are unknown, so there is no notation.
        let moves: Vec<String> = found.iter().flatten().map(|m| format!("{{\"uci\":\"{}\",\"to\":\"{}\"}}", m.uci(), square(m.to))).collect();
        a.text = format!("{{\"moves\":[{}],\"complete\":{}}}", moves.join(","), s.budget > 0);
        found.is_some() as i32
    })
}

fn line(p: &Position, moves: &[Move]) -> String {
    let mut p = p.clone();
    let mut out = vec![];
    for &m in moves {
        out.push(format!("{{\"uci\":\"{}\",\"san\":\"{}\"}}", m.uci(), p.san(m)));
        p = p.try_move(m).unwrap();
    }
    format!("[{}]", out.join(","))
}
