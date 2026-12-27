//! Shared by the tests: repeatable chance, whole games, and a make-believe camera.
#![allow(dead_code)]

use pieceblind::chess::{Move, Position};
use pieceblind::search::Engine;
use pieceblind::{Game, Look};

pub struct Dice(pub u64);
impl Dice {
    pub fn roll(&mut self, n: usize) -> usize {
        self.0 ^= self.0 << 13;
        self.0 ^= self.0 >> 7;
        self.0 ^= self.0 << 17;
        (self.0 >> 20) as usize % n
    }
    pub fn unit(&mut self) -> f64 {
        self.roll(1 << 20) as f64 / (1 << 20) as f64
    }
}

pub fn looks(p: &Position) -> [Look; 64] {
    std::array::from_fn(|s| p.look(s))
}

/// Any legal moves at all.
pub fn random_game(dice: &mut Dice, longest: usize) -> Vec<(Move, Position)> {
    let mut p = Position::default();
    let mut out = vec![];
    while out.len() < longest {
        let v = p.legal();
        if v.is_empty() {
            break;
        }
        let m = v[dice.roll(v.len())];
        p = p.try_move(m).unwrap();
        out.push((m, p.clone()));
    }
    out
}

/// Sensible moves: a shallow search, after a few random ones so that games differ.
pub fn played_game(dice: &mut Dice, longest: usize) -> Vec<(Move, Position)> {
    let mut e = Engine::new(12);
    let mut p = Position::default();
    let mut out: Vec<(Move, Position)> = vec![];
    let mut past = vec![];
    while out.len() < longest {
        let v = p.legal();
        if v.is_empty() || p.halfmove > 60 {
            break;
        }
        let m = if out.len() < 6 || dice.roll(12) == 0 { v[dice.roll(v.len())] } else { e.think(&p, &past, 3, &mut |n| n > 6000).best.unwrap() };
        past.push(p.hash);
        p = p.try_move(m).unwrap();
        out.push((m, p.clone()));
    }
    out
}

/// A room with a camera in it.
pub struct Scene {
    pub corners: [[f64; 2]; 4],
    /// Light square, dark square, white piece, black piece.
    pub paint: [[f64; 3]; 4],
    /// How much darker the far side of the picture is, from 0 to 1.
    pub shade: f64,
    pub noise: f64,
    pub light: f64,
}

pub const W: usize = 640;
pub const H: usize = 480;

impl Scene {
    pub fn photo(&self, looks: &[Look; 64], dice: &mut Dice) -> Vec<u8> {
        let view = pieceblind::vision::View::new(self.corners).unwrap();
        let mut px = vec![90u8; W * H * 4];
        // Every board point is painted finely enough to leave no gaps.
        let n = 720;
        for i in 0..n {
            for j in 0..n {
                let (x, y) = ((i as f64 + 0.5) * 8.0 / n as f64, (j as f64 + 0.5) * 8.0 / n as f64);
                let (f, r) = (x as usize, y as usize);
                let d = ((x - f as f64 - 0.5).powi(2) + (y - r as f64 - 0.5).powi(2)).sqrt();
                let mut c = self.paint[(f + r + 1) % 2];
                let look = looks[r * 8 + f];
                if d < 0.36 && look != Look::Empty {
                    c = self.paint[1 + look as usize];
                    // The rim of a disc and a ring on top, as on a real counter.
                    if d > 0.32 || (0.18..0.21).contains(&d) {
                        c = c.map(|v| v * 0.72);
                    }
                }
                let [u, v] = view.point(x, y);
                let (u, v) = (u as usize, v as usize);
                if u < W && v < H {
                    let lamp = self.light * (1.0 - self.shade * u as f64 / W as f64);
                    let at = (v * W + u) * 4;
                    for k in 0..3 {
                        px[at + k] = (c[k] * lamp + (dice.unit() - 0.5) * self.noise).clamp(0.0, 255.0) as u8;
                    }
                }
            }
        }
        px
    }
}
