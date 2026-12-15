//! La mini-arène du match local : un plateau, deux agents `.pbc`, des tours (annexe E).

mod board;
mod game;

pub use board::{Agent, Board, Rng, TurnView};
pub use game::{Config, Match, Outcome, TurnLog};
