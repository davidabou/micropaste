use std::borrow::Cow;

/// Outfit, under the SIL Open Font License (assets/fonts/outfit/OFL.txt), in the weights the
/// views use.
const OUTFIT: [&[u8]; 3] = [
    include_bytes!("../../../assets/fonts/outfit/Outfit-Regular.ttf"),
    include_bytes!("../../../assets/fonts/outfit/Outfit-Medium.ttf"),
    include_bytes!("../../../assets/fonts/outfit/Outfit-SemiBold.ttf"),
];

pub(crate) fn load(cx: &gpui::App) {
    let fonts = OUTFIT.into_iter().map(Cow::Borrowed).collect();
    if let Err(error) = cx.text_system().add_fonts(fonts) {
        eprintln!("micropaste: the Outfit font could not be loaded ({error})");
    }
}
