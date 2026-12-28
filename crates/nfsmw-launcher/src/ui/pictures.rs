//! The same zoomable preview for the installed list, source browser and setup.
use super::{theme, widgets};
use crate::{
    job::{Job, Progress},
    sources::{self, Snapshot},
};
use eframe::egui::{self, ColorImage, Context, Key, TextureHandle, Ui, Vec2, vec2};
use std::path::{Path, PathBuf};

#[derive(Clone)]
pub enum Picture {
    File(PathBuf),
    Remote(Snapshot, String),
}

impl Picture {
    fn read(&self, p: &Progress) -> Option<ColorImage> {
        match self {
            Self::File(path) => decode(path),
            Self::Remote(snapshot, path) => sources::picture(snapshot, path, p).ok(),
        }
    }
}

/// Keep the original resolution for the overlay, subject to the same input limits as catalogue pictures.
pub fn decode(path: &Path) -> Option<ColorImage> {
    let meta = path.metadata().ok()?;
    if meta.len() > 32 * 1024 * 1024 {
        return None;
    }
    let mut reader = image::ImageReader::open(path).ok()?.with_guessed_format().ok()?;
    let mut limits = image::Limits::default();
    limits.max_image_width = Some(8192);
    limits.max_image_height = Some(8192);
    limits.max_alloc = Some(96 * 1024 * 1024);
    reader.limits(limits);
    let image = reader.decode().ok()?;
    let image = match image.width().max(image.height()) > 3840 {
        true => image.thumbnail(3840, 3840),
        false => image,
    }
    .into_rgba8();
    Some(ColorImage::from_rgba_unmultiplied([image.width() as usize, image.height() as usize], image.as_raw()))
}

pub fn installed(dir: &Path, first: Option<PathBuf>) -> Vec<PathBuf> {
    let mut images = Vec::new();
    if let Some(first) = first {
        images.push(first);
    }
    let Ok(files) = dir.read_dir() else { return images };
    let mut extra = Vec::new();
    for file in files.flatten() {
        let path = file.path();
        let stem = path.file_stem().unwrap_or_default().to_string_lossy().to_ascii_lowercase();
        let suffix = stem.strip_prefix("preview").or_else(|| stem.strip_prefix("screenshot"));
        if !suffix.is_some_and(|s| s.trim_start_matches(['-', '_']).bytes().all(|c| c.is_ascii_digit())) {
            continue;
        }
        if !path.extension().is_some_and(|s| s.eq_ignore_ascii_case("jpg") || s.eq_ignore_ascii_case("png")) {
            continue;
        }
        if !images.contains(&path) && file.file_type().is_ok_and(|t| t.is_file()) {
            extra.push(path);
        }
    }
    extra.sort();
    images.extend(extra);
    images.truncate(16);
    images
}

fn fit(size: Vec2, space: Vec2, scale: f32) -> Vec2 {
    size * (space.x / size.x).min(space.y / size.y).min(2. / scale)
}

pub fn thumbnail(ui: &mut Ui, tex: &TextureHandle) -> bool {
    let size = fit(tex.size_vec2(), vec2(ui.available_width(), f32::INFINITY), ui.ctx().pixels_per_point());
    let response = ui.add(egui::Image::new((tex.id(), size)).sense(egui::Sense::click()));
    if response.has_focus() {
        ui.painter().rect_stroke(response.rect, 0., egui::Stroke::new(2., theme::SIGNAL), egui::StrokeKind::Inside);
    }
    let clicked = response.on_hover_cursor(egui::CursorIcon::ZoomIn).clicked();
    widgets::quiet(ui, "Click or press Enter / A to enlarge");
    clicked
}

pub struct Gallery {
    pictures: Vec<Picture>,
    current: usize,
    texture: Option<TextureHandle>,
    loading: Option<Job<Option<ColorImage>>>,
}

impl Gallery {
    pub fn new(pictures: Vec<Picture>, first: &TextureHandle) -> Self {
        Self { pictures, current: 0, texture: Some(first.clone()), loading: None }
    }

    pub fn busy(&self) -> bool {
        self.loading.is_some()
    }

    fn turn(&mut self, ctx: &Context, by: isize) {
        if self.pictures.len() < 2 {
            return;
        }
        self.current = (self.current as isize + by).rem_euclid(self.pictures.len() as isize) as usize;
        self.texture = None;
        if let Some(job) = self.loading.take() {
            job.progress.stop();
        }
        let source = self.pictures[self.current].clone();
        self.loading = Some(Job::start(ctx, move |p| source.read(p)));
    }

    /// The overlay owns input until it closes. Keep the underlying selection and scroll position.
    pub fn show(&mut self, ui: &mut Ui) -> bool {
        let ctx = ui.ctx();
        if let Some(result) = self.loading.as_ref().and_then(Job::poll) {
            self.loading = None;
            self.texture = result.flatten().map(|p| ctx.load_texture("Enlarged preview", p, Default::default()));
        }
        let whole = ctx.viewport_rect();
        let painter = ctx.layer_painter(egui::LayerId::new(egui::Order::Foreground, egui::Id::new("photo")));
        painter.rect_filled(whole, 0., egui::Color32::from_black_alpha(243));
        let mut area = whole.shrink(12.);
        area.max.y -= 32.;
        if let Some(tex) = &self.texture {
            let size = fit(tex.size_vec2(), area.size(), ctx.pixels_per_point());
            let rect = egui::Rect::from_center_size(area.center(), size);
            painter.image(
                tex.id(),
                rect,
                egui::Rect::from_min_max(egui::Pos2::ZERO, egui::pos2(1., 1.)),
                egui::Color32::WHITE,
            );
        }
        if self.texture.is_none() {
            let text = match self.busy() {
                true => "Loading preview…",
                false => "Preview unavailable.",
            };
            painter.text(area.center(), egui::Align2::CENTER_CENTER, text, theme::strong(20.), theme::TEXT);
        }
        let mut hint = "Click, Esc or B to close".to_owned();
        if self.pictures.len() > 1 {
            hint = format!("Left / Right    {} of {}        {hint}", self.current + 1, self.pictures.len());
        }
        painter.text(
            whole.center_bottom() - vec2(0., 20.),
            egui::Align2::CENTER_CENTER,
            hint,
            theme::strong(16.),
            theme::TEXT,
        );
        let key = |key| ctx.input_mut(|input| input.consume_key(egui::Modifiers::NONE, key));
        if key(Key::ArrowLeft) {
            self.turn(ctx, -1);
        }
        if key(Key::ArrowRight) {
            self.turn(ctx, 1);
        }
        key(Key::Escape) || key(Key::Enter) || ctx.input(|i| i.pointer.any_click())
    }
}

impl Drop for Gallery {
    fn drop(&mut self) {
        if let Some(job) = &self.loading {
            job.progress.stop();
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn left_and_right_wrap_and_escape_closes_the_gallery() {
        let ctx = Context::default();
        theme::install(&ctx);
        let texture = ctx.load_texture("test", ColorImage::filled([8, 8], egui::Color32::WHITE), Default::default());
        let pictures = vec![Picture::File(PathBuf::new()); 3];
        let mut gallery = Gallery::new(pictures, &texture);
        for (key, index, closed) in [(Key::ArrowLeft, 2, false), (Key::ArrowRight, 0, false), (Key::Escape, 0, true)] {
            let input = egui::RawInput {
                events: [true, false]
                    .into_iter()
                    .map(|pressed| egui::Event::Key {
                        key,
                        physical_key: None,
                        pressed,
                        repeat: false,
                        modifiers: egui::Modifiers::NONE,
                    })
                    .collect(),
                ..Default::default()
            };
            ctx.run_ui(input, |ui| assert_eq!(gallery.show(ui), closed)).textures_delta.clear();
            assert_eq!(gallery.current, index);
        }
    }

    #[test]
    fn installed_pictures_keep_the_cover_first_and_only_include_preview_files() {
        let dir = tempfile::tempdir().unwrap();
        let cover = dir.path().join("preview.png");
        let extra = dir.path().join("screenshot-2.jpg");
        for file in [&cover, &extra, &dir.path().join("other.jpg"), &dir.path().join("preview-3.txt")] {
            std::fs::write(file, []).unwrap();
        }
        assert_eq!(installed(dir.path(), Some(cover.clone())), [cover, extra]);
    }

    #[test]
    fn fit_bounds_in_physical_pixels_and_preserves_shape() {
        assert_eq!(fit(vec2(100., 50.), vec2(1000., 500.), 2.), vec2(100., 50.));
        assert_eq!(fit(vec2(1920., 1080.), vec2(960., 720.), 1.), vec2(960., 540.));
    }
}
