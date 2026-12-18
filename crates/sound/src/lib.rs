//! The companion's sound effects, embedded from assets/sounds and mixed on the default output.

use std::io::Cursor;
use std::sync::OnceLock;
use std::sync::atomic::{AtomicU32, Ordering};
use std::time::{SystemTime, UNIX_EPOCH};

use rodio::{Decoder, DeviceSinkBuilder, Source, mixer::Mixer};

/// Every sound plays at the same gain: their levels are balanced in the files.
const VOLUME: f32 = 0.42;
/// Each play shifts its pitch by up to this ratio, so repeats don't sound mechanical.
const PITCH_JITTER: f32 = 0.025;

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Sound {
    Hover,
    Press,
    Open,
    Close,
    Land,
    Pop,
    Copy,
    Chime,
    Tink,
    Merge,
    Star,
    Twinkle,
    Split,
    No,
    Shh,
    Wake,
    Delete,
    Select,
    Drop,
    Swipe,
    Expand,
    Collapse,
    Purr,
}

macro_rules! sound {
    ($file:literal) => {
        include_bytes!(concat!("../../../assets/sounds/", $file)) as &[u8]
    };
}

impl Sound {
    fn wav(self) -> &'static [u8] {
        match self {
            Sound::Hover => sound!("hover.wav"),
            Sound::Press => sound!("press.wav"),
            Sound::Open => sound!("open.wav"),
            Sound::Close => sound!("close.wav"),
            Sound::Land => sound!("land.wav"),
            Sound::Pop => sound!("pop.wav"),
            Sound::Copy => sound!("copy.wav"),
            Sound::Chime => sound!("chime.wav"),
            Sound::Tink => sound!("tink.wav"),
            Sound::Merge => sound!("merge.wav"),
            Sound::Star => sound!("star.wav"),
            Sound::Twinkle => sound!("twinkle.wav"),
            Sound::Split => sound!("split.wav"),
            Sound::No => sound!("no.wav"),
            Sound::Shh => sound!("shh.wav"),
            Sound::Wake => sound!("wake.wav"),
            Sound::Delete => sound!("delete.wav"),
            Sound::Select => sound!("select.wav"),
            Sound::Drop => sound!("drop.wav"),
            Sound::Swipe => sound!("swipe.wav"),
            Sound::Expand => sound!("expand.wav"),
            Sound::Collapse => sound!("collapse.wav"),
            Sound::Purr => sound!("purr.wav"),
        }
    }
}

static MIXER: OnceLock<Option<Mixer>> = OnceLock::new();
/// The user's volume, from 0 (muted) to 1, as `f32` bits.
static USER_VOLUME: AtomicU32 = AtomicU32::new(f32::to_bits(1.));

/// Scales every sound from now on: 0 mutes them, 1 plays them as mixed.
pub fn set_volume(volume: f32) {
    USER_VOLUME.store(volume.clamp(0., 1.).to_bits(), Ordering::Relaxed);
}

/// Opens the default output device, off the main thread. Until it is open, or without one,
/// sounds are skipped.
pub fn init() {
    // The device sink stops the sound when dropped, and may not leave its thread.
    let spawned = std::thread::Builder::new().name("sound".into()).spawn(|| {
        match DeviceSinkBuilder::open_default_sink() {
            Ok(mut sink) => {
                sink.log_on_drop(false);
                let _ = MIXER.set(Some(sink.mixer().clone()));
                loop {
                    std::thread::park();
                }
            }
            Err(error) => {
                eprintln!("mimiq: no sound ({error})");
                let _ = MIXER.set(None);
            }
        }
    });
    if let Err(error) = spawned {
        eprintln!("mimiq: no sound ({error})");
    }
}

pub fn play(sound: Sound) {
    play_pitched(sound, 1.);
}

/// Plays `sound` faster and higher above 1, slower and lower under it.
pub fn play_pitched(sound: Sound, pitch: f32) {
    let Some(Some(mixer)) = MIXER.get() else {
        return;
    };
    let volume = f32::from_bits(USER_VOLUME.load(Ordering::Relaxed));
    if volume <= 0. {
        return;
    }
    match Decoder::new_wav(Cursor::new(sound.wav())) {
        Ok(decoded) => mixer.add(
            decoded
                .speed(pitch * (1. + jitter() * PITCH_JITTER))
                .amplify(VOLUME * volume),
        ),
        Err(error) => eprintln!("mimiq: {sound:?} could not play ({error})"),
    }
}

/// A number from -1 to 1 that changes from one call to the next.
fn jitter() -> f32 {
    let nanos = SystemTime::now()
        .duration_since(UNIX_EPOCH)
        .map_or(0, |since| since.subsec_nanos());
    let mut x = nanos ^ 0x9e37_79b9;
    x ^= x << 13;
    x ^= x >> 17;
    x ^= x << 5;
    x as f32 / u32::MAX as f32 * 2. - 1.
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_sound_decodes() {
        let sounds = [
            Sound::Hover,
            Sound::Press,
            Sound::Open,
            Sound::Close,
            Sound::Land,
            Sound::Pop,
            Sound::Copy,
            Sound::Chime,
            Sound::Tink,
            Sound::Merge,
            Sound::Star,
            Sound::Twinkle,
            Sound::Split,
            Sound::No,
            Sound::Shh,
            Sound::Wake,
            Sound::Delete,
            Sound::Select,
            Sound::Drop,
            Sound::Swipe,
            Sound::Expand,
            Sound::Collapse,
            Sound::Purr,
        ];
        for sound in sounds {
            let decoded = Decoder::new_wav(Cursor::new(sound.wav()));
            assert!(decoded.is_ok_and(|d| d.count() > 0), "{sound:?}");
        }
    }
}
