use std::time::Instant;

use gpui::{IntoElement, ParentElement, Styled, div, hsla, px};

/// Frame rate, hit test and focus flow, shown over the companion with `MICROPASTE_DEBUG=1`.
pub struct Diagnostics {
    last_frame: Instant,
    fps: f32,
    pub log: String,
}

impl Diagnostics {
    pub fn from_env() -> Option<Self> {
        std::env::var_os("MICROPASTE_DEBUG").map(|_| Self {
            last_frame: Instant::now(),
            fps: 60.,
            log: String::new(),
        })
    }

    pub fn frame(&mut self) {
        let now = Instant::now();
        let dt = (now - self.last_frame).as_secs_f32();
        self.last_frame = now;
        if dt > 0. {
            self.fps = self.fps * 0.9 + 0.1 / dt;
        }
    }

    pub fn render(&self, active: bool, hit: bool, previous: String) -> impl IntoElement {
        div()
            .absolute()
            .top_0()
            .left_0()
            .px_2()
            .py_1()
            .rounded(px(6.))
            .bg(hsla(0., 0., 0., 0.75))
            .text_xs()
            .text_color(hsla(0., 0., 1., 1.))
            .child(format!(
                "{:.0} fps · {} · hit {} · previous \"{previous}\"",
                self.fps,
                if active { "active" } else { "inactive" },
                if hit { "yes" } else { "no" },
            ))
            .child(self.log.clone())
    }
}
