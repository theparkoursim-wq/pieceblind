//! From pictures to moves, with a make-believe camera.

mod common;
use common::*;
use pieceblind::chess::Position;
use pieceblind::tracker::{Seen, Tracker};
use pieceblind::vision::{Eye, Frame};

fn wood() -> Scene {
    Scene {
        corners: [[130.0, 450.0], [560.0, 440.0], [470.0, 60.0], [200.0, 70.0]],
        paint: [[222.0, 190.0, 150.0], [140.0, 92.0, 60.0], [236.0, 222.0, 196.0], [48.0, 36.0, 32.0]],
        shade: 0.45,
        noise: 18.0,
        light: 1.0,
    }
}

fn frame(pixels: &[u8]) -> Frame<'_> {
    Frame { pixels, width: W, height: H }
}

fn follow(scene: &Scene, corners: [[f64; 2]; 4], seed: u64) {
    let mut dice = Dice(seed);
    let start = Position::default();
    let photo = scene.photo(&looks(&start), &mut dice);
    let mut eye = Eye::learn(&frame(&photo), corners, &start).unwrap();
    let mut t = Tracker::new(start);
    for (i, (_, p)) in random_game(&mut dice, 60).iter().enumerate() {
        let photo = scene.photo(&looks(p), &mut dice);
        let seen = eye.read(&frame(&photo));
        assert_eq!(seen, looks(p), "picture {i}, clarity {}", eye.clarity);
        assert_eq!(t.observe(&seen), Seen::Moved(1));
        eye.adapt(&frame(&photo), &t.best().game);
    }
}

#[test]
fn reads_a_tilted_unevenly_lit_board() {
    follow(&wood(), wood().corners, 3);
}
#[test]
fn reads_white_counters_on_white_squares() {
    let mut s = wood();
    s.paint = [[238.0, 238.0, 236.0], [70.0, 110.0, 80.0], [236.0, 236.0, 232.0], [30.0, 30.0, 34.0]];
    follow(&s, s.corners, 4);
}
#[test]
fn corners_may_start_anywhere_and_go_either_way() {
    let c = wood().corners;
    for turn in 0..4 {
        let around: [[f64; 2]; 4] = std::array::from_fn(|i| c[(i + turn) % 4]);
        let back: [[f64; 2]; 4] = std::array::from_fn(|i| c[(turn + 4 - i) % 4]);
        for corners in [around, back] {
            let mut dice = Dice(5);
            let start = Position::default();
            let photo = wood().photo(&looks(&start), &mut dice);
            let f = Frame { pixels: &photo, width: W, height: H };
            let eye = Eye::learn(&f, corners, &start).unwrap();
            let [x, y] = eye.point(0.0, 0.0);
            assert!((x - c[0][0]).abs() < 1.0 && (y - c[0][1]).abs() < 1.0, "a1 was put at {x} {y}");
        }
    }
}
#[test]
fn light_may_fade_during_the_game() {
    let mut s = wood();
    let mut dice = Dice(9);
    let start = Position::default();
    let photo = s.photo(&looks(&start), &mut dice);
    let mut eye = Eye::learn(&Frame { pixels: &photo, width: W, height: H }, s.corners, &start).unwrap();
    for (_, p) in random_game(&mut dice, 40) {
        s.light *= 0.985;
        let photo = s.photo(&looks(&p), &mut dice);
        let f = Frame { pixels: &photo, width: W, height: H };
        assert_eq!(eye.read(&f), looks(&p), "light {}", s.light);
        eye.adapt(&f, &p);
    }
}
#[test]
fn refuses_what_it_cannot_tell_apart() {
    let mut s = wood();
    s.paint[3] = s.paint[2];
    let mut dice = Dice(1);
    let photo = s.photo(&looks(&Position::default()), &mut dice);
    assert!(Eye::learn(&Frame { pixels: &photo, width: W, height: H }, s.corners, &Position::default()).is_err());
}
