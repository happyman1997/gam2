//! Every test of the simulation in one binary: one build and one link instead of 26, and their tests run side by side
//! (file by file, the longest three — lull, defense, frontiers — ran one after another). `cargo test --release -p sim
//! --test all own_units::` runs one file's.

mod artifacts;
mod data_snapshot;
mod defense;
mod doctrines;
mod field;
mod forks;
mod frontiers;
mod habits;
mod journey;
mod late;
mod leaders;
mod legacy;
mod levels;
mod lull;
mod modules;
mod own_units;
mod paths;
mod pools;
mod rares;
mod rules;
mod run;
mod sets;
mod signatures;
mod weapons;
mod world;
