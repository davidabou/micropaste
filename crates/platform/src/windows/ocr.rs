//! Windows' own text recognition, offline, in the languages of the user's profile.

use windows::Graphics::Imaging::{BitmapPixelFormat, SoftwareBitmap};
use windows::Media::Ocr::OcrEngine;
use windows::Storage::Streams::DataWriter;
use windows::core::Result;

/// The longest side of an image whose text can be read, in pixels. `None` if no text can be:
/// Windows has the recognition for none of the user's languages.
pub fn longest_readable_side() -> Option<u32> {
    OcrEngine::TryCreateFromUserProfileLanguages().ok()?;
    OcrEngine::MaxImageDimension().ok()
}

/// The text in an image, given by its gray levels row by row from the top: a line of text per
/// line. Takes a while.
pub fn read_text(width: u32, height: u32, gray: &[u8]) -> Option<String> {
    recognize(width, height, gray)
        .inspect_err(|error| eprintln!("mimiq: the text of an image was not read ({error})"))
        .ok()
}

fn recognize(width: u32, height: u32, gray: &[u8]) -> Result<String> {
    let writer = DataWriter::new()?;
    writer.WriteBytes(gray)?;
    let bitmap = SoftwareBitmap::CreateCopyFromBuffer(
        &writer.DetachBuffer()?,
        BitmapPixelFormat::Gray8,
        width as i32,
        height as i32,
    )?;
    let found = OcrEngine::TryCreateFromUserProfileLanguages()?
        .RecognizeAsync(&bitmap)?
        .join()?;
    let lines = found
        .Lines()?
        .into_iter()
        .map(|line| Ok(line.Text()?.to_string_lossy()))
        .collect::<Result<Vec<_>>>()?;
    Ok(lines.join("\n"))
}
