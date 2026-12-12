//! Clips and their SQLite database (no GPUI).

mod kind;
mod store;

pub use kind::Kind;
pub use rusqlite::Error;
pub use store::{Clip, ClipId, Recorded, Store};
