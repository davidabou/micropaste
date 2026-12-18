//! Clips, the images copied, the icons of the sites linked, and their SQLite database (no GPUI).

mod activity;
mod code;
mod color;
mod kind;
mod picture;
mod search;
mod store;

pub use activity::Activity;
pub use color::Color;
pub use kind::Kind;
pub use picture::{
    LinkImage, Picture, app_icon, draw_svg, favicon, file_thumbnail, gray_pixels, is_image_file,
    is_svg_code, pixels, svg_thumbnail,
};
pub use rusqlite::Error;
pub use store::{
    Clip, ClipId, ClipImage, Collection, CollectionId, Recorded, SavedLinkPage, Store,
};
