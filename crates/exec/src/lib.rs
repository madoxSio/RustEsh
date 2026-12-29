//! Le serveur d'exécution (annexe K).

pub mod message;
mod remote;
pub mod server;

/// La version de la spec que suit ce programme (gardée à un seul endroit : la v2 arrive).
pub const SPEC_VERSION: &str = "1.9.0";
