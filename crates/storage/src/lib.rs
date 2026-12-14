//! Clips, the images copied, the icons of the sites linked, and their SQLite database (no GPUI).

mod kind;
mod picture;
mod store;

pub use kind::Kind;
pub use picture::{Picture, favicon, pixels};
pub use rusqlite::Error;
pub use store::{Clip, ClipId, ClipImage, Collection, CollectionId, Recorded, Store};
