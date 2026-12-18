//! Reads the text in the images copied, with the system's own recognition: it never leaves the
//! computer.

use std::time::Duration;

use gpui::Context;

use crate::Clips;

/// Between two images, for a history full of them not to keep the processor busy.
const PAUSE: Duration = Duration::from_millis(250);

impl Clips {
    /// Reads the images not read yet, the latest first, away from the UI thread.
    pub(crate) fn read_image_texts(&mut self, cx: &mut Context<Self>) {
        if self.reading_images {
            return;
        }
        self.reading_images = true;
        cx.spawn(async move |this, cx| {
            let longest = cx
                .background_executor()
                .spawn(async { platform::longest_readable_side() })
                .await;
            // No language Windows can read: they are read once one is installed.
            let Some(longest) = longest else {
                return;
            };
            while let Ok(Some((id, png))) = this.update(cx, |this, _| this.unread_image()) {
                let text = cx
                    .background_executor()
                    .spawn(async move {
                        let (width, height, gray) = storage::gray_pixels(&png, longest)?;
                        platform::read_text(width, height, &gray)
                    })
                    .await
                    .unwrap_or_default();
                let saved = this.update(cx, |this, cx| {
                    let saved = this.store.set_image_text(id, text.trim());
                    let done = saved.is_ok();
                    this.log(saved);
                    if done && !text.trim().is_empty() {
                        this.reload(cx);
                        cx.notify();
                    }
                    done
                });
                if !matches!(saved, Ok(true)) {
                    return;
                }
                cx.background_executor().timer(PAUSE).await;
            }
        })
        .detach();
    }

    /// The next image to read. Without any, the reading is over.
    fn unread_image(&mut self) -> Option<(storage::ClipId, Vec<u8>)> {
        let unread = self.store.unread_image().unwrap_or_else(|error| {
            eprintln!("mimiq: an image to read could not be found ({error})");
            None
        });
        self.reading_images = unread.is_some();
        unread
    }
}

#[cfg(test)]
mod tests {
    #[test]
    fn reads_the_text_drawn_in_an_image() {
        // Not every Windows has the recognition, nor any other system.
        let Some(longest) = platform::longest_readable_side() else {
            return;
        };
        let svg = r#"<svg xmlns="http://www.w3.org/2000/svg" width="480" height="160">
            <text x="20" y="60" font-family="Arial" font-size="32">Invoice 2048</text>
            <text x="20" y="120" font-family="Arial" font-size="32">Hello world</text>
        </svg>"#;
        let png = storage::draw_svg(svg, &[]).unwrap();
        let (width, height, gray) = storage::gray_pixels(&png, longest).unwrap();
        let text = platform::read_text(width, height, &gray).unwrap();
        assert_eq!(text, "Invoice 2048\nHello world");
    }
}
