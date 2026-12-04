//! Battle logic for the game: deterministic, no graphics.
//! Two armies and a seed in, an outcome and (optionally) an event list out.

pub mod battle;
pub mod data;
pub mod defense;
pub mod model;
pub mod power;
pub mod rng;
pub mod run;

pub use battle::{fight, Battle, Cast, Event, Outcome};
