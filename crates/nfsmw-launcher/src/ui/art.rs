//! The picture behind everything, and the window's icon. Where the picture comes from is in `assets/launcher/README.md`.

use eframe::egui::{Color32, ColorImage};

const BACKGROUND: &[u8] = include_bytes!("../../../../assets/launcher/background.jpg");

/// Unpack the picture. Without it the window is plain dark.
pub fn draw() -> ColorImage {
    let Ok(picture) = image::load_from_memory(BACKGROUND) else {
        return ColorImage::filled([1, 1], Color32::BLACK);
    };
    let picture = picture.to_rgb8();
    let size = [picture.width() as usize, picture.height() as usize];
    ColorImage::from_rgb(size, picture.as_raw())
}

/// The window's icon, the same as the program's.
pub fn icon() -> eframe::egui::IconData {
    const SIZE: usize = 128;
    eframe::egui::IconData { rgba: crate::icon::draw(SIZE), width: SIZE as u32, height: SIZE as u32 }
}

#[cfg(test)]
mod tests {
    #[test]
    fn the_picture_unpacks() {
        assert_eq!(super::draw().size, [1920, 1080]);
    }
}
