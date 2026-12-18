//! Copied images: kept as PNG, with a small thumbnail for the clip list.

use std::io::Cursor;

use image::codecs::jpeg::JpegEncoder;
use image::{DynamicImage, ImageFormat, ImageReader, RgbaImage, imageops, imageops::FilterType};
use resvg::{tiny_skia, usvg};

/// The thumbnail's side: enough for the list's square tile on a 300% screen.
const THUMBNAIL: u32 = 96;
/// A favicon's largest side, for the tile's glyph on a 300% screen.
const FAVICON: u32 = 64;
/// A link's preview image's widest, for the details' width on a 200% screen.
const LINK_IMAGE: u32 = 640;
const JPEG_QUALITY: u8 = 85;

pub struct Picture {
    pub png: Vec<u8>,
    pub thumbnail: Vec<u8>,
    pub width: u32,
    pub height: u32,
    /// The same for the same pixels, whatever format they came in.
    pub key: String,
}

impl Picture {
    /// Reads an image in a format the clipboard gives: PNG, BMP, JPEG or GIF.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let format = image::guess_format(bytes).ok()?;
        let mut rgba = image::load_from_memory_with_format(bytes, format)
            .ok()?
            .into_rgba8();
        // Bitmaps on the clipboard often leave alpha at zero, yet they are opaque.
        if format == ImageFormat::Bmp && rgba.pixels().all(|pixel| pixel[3] == 0) {
            rgba.pixels_mut().for_each(|pixel| pixel[3] = u8::MAX);
        }
        let (width, height) = rgba.dimensions();
        if width == 0 || height == 0 {
            return None;
        }
        let png = if format == ImageFormat::Png {
            bytes.to_vec()
        } else {
            encode(&rgba)?
        };
        // The tile is square: crop the middle, as it would cover the tile.
        let side = width.min(height);
        let square = imageops::crop_imm(&rgba, (width - side) / 2, (height - side) / 2, side, side);
        let thumbnail = if side > THUMBNAIL {
            imageops::resize(&*square, THUMBNAIL, THUMBNAIL, FilterType::CatmullRom)
        } else {
            square.to_image()
        };
        Some(Self {
            thumbnail: encode(&thumbnail)?,
            key: key(&rgba),
            png,
            width,
            height,
        })
    }
}

/// The image a page shows when it is shared (`og:image`): JPEG, or PNG where it is
/// see-through.
#[derive(Clone, PartialEq, Eq, Debug)]
pub struct LinkImage {
    pub bytes: Vec<u8>,
    pub png: bool,
    pub width: u32,
    pub height: u32,
}

impl LinkImage {
    /// Reads a page's image, shrunk to the details' width.
    pub fn read(bytes: &[u8]) -> Option<Self> {
        let mut image = image::load_from_memory(bytes).ok()?;
        if image.width() == 0 || image.height() == 0 {
            return None;
        }
        if image.width() > LINK_IMAGE {
            image = image.resize(LINK_IMAGE, LINK_IMAGE * 8, FilterType::CatmullRom);
        }
        let rgba = image.into_rgba8();
        let png = rgba.pixels().any(|pixel| pixel[3] < u8::MAX);
        let (width, height) = rgba.dimensions();
        let bytes = if png { encode(&rgba)? } else { jpeg(rgba)? };
        Some(Self {
            bytes,
            png,
            width,
            height,
        })
    }

    /// One saved from [`LinkImage::read`].
    pub fn saved(bytes: Vec<u8>) -> Option<Self> {
        let format = image::guess_format(&bytes).ok()?;
        let (width, height) = ImageReader::with_format(Cursor::new(&bytes), format)
            .into_dimensions()
            .ok()?;
        Some(Self {
            png: format == ImageFormat::Png,
            bytes,
            width,
            height,
        })
    }
}

/// A site's icon, as a PNG small enough for the tile. A dark one-color glyph turns white, as
/// sites draw it in dark mode: it would not show on the app's dark tile.
pub fn favicon(bytes: &[u8]) -> Option<Vec<u8>> {
    let Ok(mut icon) = image::load_from_memory(bytes) else {
        return svg(bytes).as_ref().and_then(lighten);
    };
    if icon.width() == 0 || icon.height() == 0 {
        return None;
    }
    if icon.width().max(icon.height()) > FAVICON {
        icon = icon.resize(FAVICON, FAVICON, FilterType::CatmullRom);
    }
    lighten(&icon.into_rgba8())
}

/// An app's icon from its RGBA rows, `size` pixels square, as PNG.
pub fn app_icon(size: u32, rgba: Vec<u8>) -> Option<Vec<u8>> {
    encode(&RgbaImage::from_raw(size, size, rgba)?)
}

fn lighten(rgba: &RgbaImage) -> Option<Vec<u8>> {
    let mut rgba = rgba.clone();
    if is_dark_glyph(&rgba) {
        rgba.pixels_mut()
            .for_each(|pixel| pixel.0 = [u8::MAX, u8::MAX, u8::MAX, pixel[3]]);
    }
    encode(&rgba)
}

/// An SVG drawn at the favicon's size.
fn svg(bytes: &[u8]) -> Option<RgbaImage> {
    let tree = usvg::Tree::from_data(bytes, &usvg::Options::default()).ok()?;
    let size = tree.size();
    draw(&tree, FAVICON as f32 / size.width().max(size.height()))
}

/// An SVG as PNG, its texts in `fonts`, then in the system's for what they lack.
pub fn draw_svg(svg: &str, fonts: &[&[u8]]) -> Option<Vec<u8>> {
    let mut options = usvg::Options::default();
    let database = options.fontdb_mut();
    for font in fonts {
        database.load_font_data(font.to_vec());
    }
    database.load_system_fonts();
    encode(&draw(&usvg::Tree::from_str(svg, &options).ok()?, 1.)?)
}

fn draw(tree: &usvg::Tree, scale: f32) -> Option<RgbaImage> {
    let size = tree.size();
    let width = (size.width() * scale).round().max(1.) as u32;
    let height = (size.height() * scale).round().max(1.) as u32;
    let mut pixmap = tiny_skia::Pixmap::new(width, height)?;
    resvg::render(
        tree,
        tiny_skia::Transform::from_scale(scale, scale),
        &mut pixmap.as_mut(),
    );
    let rgba = pixmap
        .pixels()
        .iter()
        .flat_map(|pixel| {
            let color = pixel.demultiply();
            [color.red(), color.green(), color.blue(), color.alpha()]
        })
        .collect();
    RgbaImage::from_raw(width, height, rgba)
}

/// Gray, nearly black where it is drawn, and see-through around.
fn is_dark_glyph(rgba: &RgbaImage) -> bool {
    const SEEN: u8 = 64;
    const DARK: u8 = 72;
    const GRAY: u8 = 24;
    let total = rgba.pixels().len();
    let drawn: Vec<_> = rgba.pixels().filter(|pixel| pixel[3] >= SEEN).collect();
    let see_through = total - drawn.len();
    let dark = drawn
        .iter()
        .filter(|pixel| {
            let [r, g, b, _] = pixel.0;
            r.max(g).max(b) <= DARK && r.max(g).max(b) - r.min(g).min(b) <= GRAY
        })
        .count();
    !drawn.is_empty() && see_through * 10 >= total && dark * 20 >= drawn.len() * 19
}

/// A PNG's size and pixels, as RGBA rows from the top.
pub fn pixels(png: &[u8]) -> Option<(u32, u32, Vec<u8>)> {
    let rgba = image::load_from_memory_with_format(png, ImageFormat::Png)
        .ok()?
        .into_rgba8();
    let (width, height) = rgba.dimensions();
    Some((width, height, rgba.into_raw()))
}

fn jpeg(rgba: RgbaImage) -> Option<Vec<u8>> {
    let rgb = DynamicImage::ImageRgba8(rgba).into_rgb8();
    let mut jpeg = Vec::new();
    JpegEncoder::new_with_quality(&mut jpeg, JPEG_QUALITY)
        .encode_image(&rgb)
        .ok()?;
    Some(jpeg)
}

fn encode(rgba: &RgbaImage) -> Option<Vec<u8>> {
    let mut png = Vec::new();
    rgba.write_to(&mut Cursor::new(&mut png), ImageFormat::Png)
        .ok()?;
    Some(png)
}

/// FNV-1a over the size and pixels: stable across builds, unlike the standard hasher.
fn key(rgba: &RgbaImage) -> String {
    const OFFSET: u64 = 0xcbf2_9ce4_8422_2325;
    const PRIME: u64 = 0x0100_0000_01b3;
    let (width, height) = rgba.dimensions();
    let hash = width
        .to_le_bytes()
        .iter()
        .chain(&height.to_le_bytes())
        .chain(rgba.as_raw())
        .fold(OFFSET, |hash, byte| {
            (hash ^ u64::from(*byte)).wrapping_mul(PRIME)
        });
    format!("{hash:016x}")
}

#[cfg(test)]
mod tests {
    use super::*;

    fn png(width: u32, height: u32, rgba: [u8; 4]) -> Vec<u8> {
        encode(&RgbaImage::from_pixel(width, height, image::Rgba(rgba))).unwrap()
    }

    #[test]
    fn the_thumbnail_is_the_middle_square() {
        let picture = Picture::read(&png(1111, 187, [255, 0, 0, 255])).unwrap();
        assert_eq!((picture.width, picture.height), (1111, 187));
        let (width, height, _) = pixels(&picture.thumbnail).unwrap();
        assert_eq!((width, height), (THUMBNAIL, THUMBNAIL));
        let small = Picture::read(&png(40, 20, [255, 0, 0, 255])).unwrap();
        let (width, height, _) = pixels(&small.thumbnail).unwrap();
        assert_eq!((width, height), (20, 20));
    }

    #[test]
    fn a_link_image_is_shrunk_and_kept_as_jpeg_when_opaque() {
        let image = LinkImage::read(&png(1200, 630, [10, 20, 30, 255])).unwrap();
        assert_eq!(
            (image.width, image.height, image.png),
            (LINK_IMAGE, 336, false)
        );
        assert_eq!(LinkImage::saved(image.bytes.clone()), Some(image));
        let clear = LinkImage::read(&png(40, 20, [0, 0, 0, 0])).unwrap();
        assert_eq!((clear.width, clear.height, clear.png), (40, 20, true));
        assert_eq!(LinkImage::read(b"not an image"), None);
    }

    #[test]
    fn a_large_favicon_is_shrunk() {
        let (width, height, _) = pixels(&favicon(&png(180, 180, [0, 0, 0, 255])).unwrap()).unwrap();
        assert_eq!((width, height), (FAVICON, FAVICON));
        let (width, height, _) = pixels(&favicon(&png(16, 16, [0, 0, 0, 255])).unwrap()).unwrap();
        assert_eq!((width, height), (16, 16));
        assert_eq!(favicon(b"not an image"), None);
    }

    #[test]
    fn an_svg_is_drawn_at_the_favicon_size() {
        let svg = br##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 16 8">
            <rect width="16" height="8" fill="#f00"/></svg>"##;
        let (width, height, rgba) = pixels(&favicon(svg).unwrap()).unwrap();
        assert_eq!((width, height), (FAVICON, FAVICON / 2));
        assert_eq!(&rgba[..4], [255, 0, 0, 255]);
    }

    #[test]
    fn a_dark_glyph_turns_white() {
        let mut glyph = RgbaImage::from_pixel(8, 8, image::Rgba([0, 0, 0, 0]));
        (2..6).for_each(|x| glyph.put_pixel(x, 4, image::Rgba([20, 20, 24, 255])));
        let (_, _, rgba) = pixels(&favicon(&encode(&glyph).unwrap()).unwrap()).unwrap();
        assert_eq!(&rgba[(4 * 8 + 2) * 4..][..4], [255, 255, 255, 255]);
        assert_eq!(&rgba[..4], [255, 255, 255, 0]);

        let opaque = png(8, 8, [10, 10, 10, 255]);
        let (_, _, rgba) = pixels(&favicon(&opaque).unwrap()).unwrap();
        assert_eq!(&rgba[..4], [10, 10, 10, 255]);
        let colored = png(8, 8, [200, 30, 30, 255]);
        let (_, _, rgba) = pixels(&favicon(&colored).unwrap()).unwrap();
        assert_eq!(&rgba[..4], [200, 30, 30, 255]);
    }

    #[test]
    fn the_same_pixels_give_the_same_key() {
        let red = Picture::read(&png(4, 4, [255, 0, 0, 255])).unwrap();
        let again = Picture::read(&png(4, 4, [255, 0, 0, 255])).unwrap();
        let blue = Picture::read(&png(4, 4, [0, 0, 255, 255])).unwrap();
        assert_eq!(red.key, again.key);
        assert_ne!(red.key, blue.key);
    }

    #[test]
    fn a_bitmap_without_alpha_is_opaque() {
        let mut bmp = Vec::new();
        RgbaImage::from_pixel(2, 2, image::Rgba([10, 20, 30, 0]))
            .write_to(&mut Cursor::new(&mut bmp), ImageFormat::Bmp)
            .unwrap();
        let picture = Picture::read(&bmp).unwrap();
        let (_, _, rgba) = pixels(&picture.png).unwrap();
        assert!(rgba.chunks(4).all(|pixel| pixel[3] == u8::MAX));
    }

    #[test]
    fn what_is_not_an_image_is_refused() {
        assert!(Picture::read(b"hello").is_none());
    }
}
