#![doc = include_str!("../README.md")]

pub mod chess;
pub mod premove;
pub mod search;
pub mod tracker;
pub mod vision;
#[cfg(target_arch = "wasm32")]
mod wasm;

/// All a camera is asked to tell about a square.
#[derive(Clone, Copy, PartialEq, Eq, Debug, Hash)]
#[repr(u8)]
pub enum Look {
    Empty = 0,
    White = 1,
    Black = 2,
    /// Covered by a hand, or too unclear to call.
    Hidden = 3,
}

/// A board game the tracker can follow. Chess is one; draughts, reversi or go fit too.
pub trait Game: Clone {
    type Move: Copy + std::fmt::Debug;
    const SQUARES: usize;
    /// Most squares whose colour one move can change.
    const MOST_CHANGES: usize = 4;

    fn moves(&self) -> Vec<Self::Move>;
    fn after(&self, m: Self::Move) -> Self;
    fn look(&self, square: usize) -> Look;
    /// Equal positions share a key.
    fn key(&self) -> u64;
    /// How unlikely a player is to choose this move. Zero is normal.
    fn surprise(&self, _m: Self::Move) -> i32 {
        0
    }
}
