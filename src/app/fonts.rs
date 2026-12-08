//! The app's typeface. Slackbase's Native Mac look sets all of its interface
//! text in Geist (Vercel with basement.studio, SIL Open Font License 1.1; the
//! license ships beside the fonts in `assets/fonts/geist/LICENSE.txt`), bundled
//! so it looks the same on every Mac. Code keeps the platform's monospace font.

use gpui_kit::App;
use gpui_kit::component::Theme;
use std::borrow::Cow;

/// The family name the bundled files register.
pub const UI_FONT_FAMILY: &str = "Geist";

/// The bundled faces: the weights the interface uses, and italics for
/// formatted text.
const FACES: [&str; 6] = [
    "assets/fonts/geist/Geist-Regular.ttf",
    "assets/fonts/geist/Geist-Italic.ttf",
    "assets/fonts/geist/Geist-Medium.ttf",
    "assets/fonts/geist/Geist-SemiBold.ttf",
    "assets/fonts/geist/Geist-Bold.ttf",
    "assets/fonts/geist/Geist-BoldItalic.ttf",
];

/// The license the fonts are distributed under; it travels with them.
pub const LICENSE_PATH: &str = "assets/fonts/geist/LICENSE.txt";

/// The bytes of each bundled face, from the app's embedded assets.
pub fn bundled_faces() -> Vec<Cow<'static, [u8]>> {
    FACES
        .iter()
        .filter_map(|path| {
            let data = gpui_kit::AssetSource::load(&crate::app::assets::KbuiAssets, path)
                .ok()
                .flatten();
            if data.is_none() {
                tracing::warn!("bundled font missing: {path}");
            }
            data
        })
        .collect()
}

/// Registers Geist and makes it the interface font of every window. Window
/// fills stay the app's own: GPUI Kit's root draws none, so the main window's
/// list can be see-through. If the fonts cannot be loaded, the system font
/// stays, and nothing else changes.
pub fn install(cx: &mut App) {
    let faces = bundled_faces();
    let loaded = !faces.is_empty()
        && cx
            .text_system()
            .add_fonts(faces)
            .inspect_err(|error| tracing::warn!("could not add Geist: {error}"))
            .is_ok();
    Theme::update(cx, |theme| {
        if loaded {
            theme.font_family = UI_FONT_FAMILY.into();
        }
        theme.colors.background = gpui_kit::transparent_black();
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_face_and_its_license_are_bundled() {
        assert_eq!(bundled_faces().len(), FACES.len());
        let license = gpui_kit::AssetSource::load(&crate::app::assets::KbuiAssets, LICENSE_PATH)
            .ok()
            .flatten()
            .expect("the Geist license ships with the fonts");
        let license = String::from_utf8_lossy(&license);
        assert!(license.contains("SIL Open Font License, Version 1.1"));
    }
}
