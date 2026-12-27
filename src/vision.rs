//! Turns a camera frame into a colour per square. There is no trained model: the
//! pieces standing in their starting places are the only lesson it needs.

use crate::{Game, Look};

/// An RGBA picture.
pub struct Frame<'a> {
    pub pixels: &'a [u8],
    pub width: usize,
    pub height: usize,
}

impl Frame<'_> {
    fn at(&self, x: f64, y: f64) -> Option<[f64; 3]> {
        let (x, y) = (x.round(), y.round());
        if x < 0.0 || y < 0.0 || x >= self.width as f64 || y >= self.height as f64 {
            return None;
        }
        let i = (y as usize * self.width + x as usize) * 4;
        Some([self.pixels[i] as f64, self.pixels[i + 1] as f64, self.pixels[i + 2] as f64])
    }
}

/// Maps the board, as 0 to 8 along files and ranks, to the picture.
#[derive(Clone, Copy, Debug)]
pub struct View([f64; 8]);

impl View {
    /// `corners` are the outer corners of the board, in order around it.
    pub fn new(corners: [[f64; 2]; 4]) -> Option<View> {
        let board = [[0.0, 0.0], [8.0, 0.0], [8.0, 8.0], [0.0, 8.0]];
        let mut m = [[0.0; 9]; 8];
        for i in 0..4 {
            let ([x, y], [u, v]) = (board[i], corners[i]);
            m[2 * i] = [x, y, 1.0, 0.0, 0.0, 0.0, -u * x, -u * y, u];
            m[2 * i + 1] = [0.0, 0.0, 0.0, x, y, 1.0, -v * x, -v * y, v];
        }
        for c in 0..8 {
            let pivot = (c..8).max_by(|&a, &b| m[a][c].abs().total_cmp(&m[b][c].abs()))?;
            m.swap(c, pivot);
            if m[c][c].abs() < 1e-9 {
                return None;
            }
            for r in 0..8 {
                if r != c {
                    let k = m[r][c] / m[c][c];
                    for j in c..9 {
                        m[r][j] -= k * m[c][j];
                    }
                }
            }
        }
        Some(View(std::array::from_fn(|i| m[i][8] / m[i][i])))
    }

    pub fn point(&self, x: f64, y: f64) -> [f64; 2] {
        let h = &self.0;
        let w = h[6] * x + h[7] * y + 1.0;
        [(h[0] * x + h[1] * y + h[2]) / w, (h[3] * x + h[4] * y + h[5]) / w]
    }
}

const FEATURES: usize = 5;
/// What is measured on a square: how the middle differs from the square's own corners
/// in red, green and blue, how uneven the middle is, and how bright it is.
/// Differences of logarithms cancel out shade and uneven light.
type Measure = [f64; FEATURES];

fn median(v: &mut [f64]) -> f64 {
    v.sort_unstable_by(f64::total_cmp);
    v[v.len() / 2]
}

fn measure(frame: &Frame, view: &View, file: f64, rank: f64) -> Option<Measure> {
    let log = |c: [f64; 3]| c.map(|v| (v + 12.0).ln());
    let sample = |x: f64, y: f64| {
        let [u, v] = view.point(file + x, rank + y);
        frame.at(u, v).map(log)
    };
    let mut middle: [Vec<f64>; 3] = Default::default();
    let mut edge: [Vec<f64>; 3] = Default::default();
    for i in 0..11 {
        for j in 0..11 {
            let c = sample(0.28 + 0.044 * i as f64, 0.28 + 0.044 * j as f64)?;
            (0..3).for_each(|k| middle[k].push(c[k]));
        }
    }
    for (cx, cy) in [(0.09, 0.09), (0.91, 0.09), (0.09, 0.91), (0.91, 0.91)] {
        for d in [-0.03, 0.0, 0.03] {
            for e in [-0.03, 0.0, 0.03] {
                let c = sample(cx + d, cy + e)?;
                (0..3).for_each(|k| edge[k].push(c[k]));
            }
        }
    }
    let mean = |v: &[f64]| v.iter().sum::<f64>() / v.len() as f64;
    let g = mean(&middle[1]);
    let rough = (mean(&middle[1].iter().map(|v| (v - g).powi(2)).collect::<Vec<_>>())).sqrt();
    let mut out = [0.0; FEATURES];
    for k in 0..3 {
        out[k] = mean(&middle[k]) - median(&mut edge[k]);
    }
    out[3] = (rough + 0.02).ln() * 0.5;
    out[4] = g * 0.5;
    Some(out)
}

/// Knows how an empty square, a white piece and a black piece look on this board,
/// separately for light and dark squares.
#[derive(Clone, Debug)]
pub struct Eye {
    view: View,
    /// How many quarter turns separate the first corner from a1.
    turns: usize,
    means: [[Measure; 3]; 2],
    spread: Measure,
    /// How many times further apart than their own scatter the closest two looks are.
    pub clarity: f64,
}

fn turned(turns: usize, file: usize, rank: usize) -> (f64, f64) {
    let (f, r) = (file as f64, rank as f64);
    match turns {
        0 => (f, r),
        1 => (7.0 - r, f),
        2 => (7.0 - f, 7.0 - r),
        _ => (r, 7.0 - f),
    }
}

fn distance(a: &Measure, b: &Measure, spread: &Measure) -> f64 {
    (0..FEATURES).map(|k| (a[k] - b[k]).powi(2) / spread[k]).sum()
}

impl Eye {
    /// Learns the looks from a frame of a known position, usually the start of the game.
    /// The corners may begin at any corner of the board, but must go around it.
    pub fn learn<G: Game>(frame: &Frame, corners: [[f64; 2]; 4], known: &G) -> Result<Eye, &'static str> {
        // Going around the other way mirrors the board, so put them in one direction.
        let area: f64 = (0..4).map(|i| corners[i][0] * corners[(i + 1) % 4][1] - corners[(i + 1) % 4][0] * corners[i][1]).sum();
        let corners = if area > 0.0 { [corners[0], corners[3], corners[2], corners[1]] } else { corners };
        let view = View::new(corners).ok_or("those four corners do not make a board")?;
        let best = (0..4).filter_map(|t| Eye::learn_turned(frame, view, t, known)).max_by(|a, b| a.clarity.total_cmp(&b.clarity));
        let eye = best.ok_or("the whole board must be inside the picture")?;
        let right = eye.read(frame).iter().enumerate().filter(|(s, l)| **l == known.look(*s)).count();
        if right < 62 {
            return Err("the pieces do not stand out from the board; try more even light or a higher camera");
        }
        Ok(eye)
    }

    fn learn_turned<G: Game>(frame: &Frame, view: View, turns: usize, known: &G) -> Option<Eye> {
        let mut groups: [[Vec<Measure>; 3]; 2] = Default::default();
        for s in 0..64 {
            let (x, y) = turned(turns, s % 8, s / 8);
            let look = known.look(s) as usize;
            if look < 3 {
                groups[(s % 8 + s / 8) % 2][look].push(measure(frame, &view, x, y)?);
            }
        }
        let mut means = [[[0.0; FEATURES]; 3]; 2];
        let mut spread = [0.0; FEATURES];
        let mut n = 0.0;
        for (shade, looks) in groups.iter().enumerate() {
            for (look, all) in looks.iter().enumerate() {
                if all.is_empty() {
                    return None;
                }
                for k in 0..FEATURES {
                    let m = all.iter().map(|v| v[k]).sum::<f64>() / all.len() as f64;
                    means[shade][look][k] = m;
                    spread[k] += all.iter().map(|v| (v[k] - m).powi(2)).sum::<f64>();
                }
                n += all.len() as f64;
            }
        }
        // White must be brighter than black, or the board is being read upside down.
        if (0..2).any(|s| means[s][1][4] <= means[s][2][4]) {
            return None;
        }
        spread.iter_mut().for_each(|v| *v = *v / n + 0.0009);
        let mut clarity = f64::MAX;
        for m in &means {
            for (a, b) in [(0, 1), (0, 2), (1, 2)] {
                clarity = clarity.min(distance(&m[a], &m[b], &spread).sqrt());
            }
        }
        Some(Eye { view, turns, means, spread, clarity })
    }

    /// Where a point of the board (files and ranks from 0 to 8) is in the picture.
    pub fn point(&self, file: f64, rank: f64) -> [f64; 2] {
        let (x, y) = match self.turns {
            0 => (file, rank),
            1 => (8.0 - rank, file),
            2 => (8.0 - file, 8.0 - rank),
            _ => (rank, 8.0 - file),
        };
        self.view.point(x, y)
    }

    pub fn read(&self, frame: &Frame) -> [Look; 64] {
        std::array::from_fn(|s| {
            let (x, y) = turned(self.turns, s % 8, s / 8);
            let Some(m) = measure(frame, &self.view, x, y) else { return Look::Hidden };
            let d = self.means[(s % 8 + s / 8) % 2].map(|c| distance(&m, &c, &self.spread));
            let mut order = [0, 1, 2];
            order.sort_by(|&a, &b| d[a].total_cmp(&d[b]));
            // Too alike to choose, or unlike anything learnt.
            if d[order[1]] < d[order[0]] * 1.6 + 1.0 || d[order[0]] > 250.0 {
                return Look::Hidden;
            }
            [Look::Empty, Look::White, Look::Black][order[0]]
        })
    }

    /// Moves the learnt looks a little towards a frame whose position is known, to
    /// follow daylight and the camera's own adjustments.
    pub fn adapt<G: Game>(&mut self, frame: &Frame, known: &G) {
        for s in 0..64 {
            let (x, y) = turned(self.turns, s % 8, s / 8);
            let look = known.look(s) as usize;
            if let (Some(m), true) = (measure(frame, &self.view, x, y), look < 3) {
                let mean = &mut self.means[(s % 8 + s / 8) % 2][look];
                (0..FEATURES).for_each(|k| mean[k] += 0.02 * (m[k] - mean[k]));
            }
        }
    }
}
