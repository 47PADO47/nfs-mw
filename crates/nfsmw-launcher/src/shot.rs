//! A picture of one page, for the documentation and for checking the look: `--shot out.png --page mods [--size 3840x2160] [--scale 2]`.
//! `--click 520,430` presses a place in the window first, in points; it can be given more than once.
//! `--progress-shot path` also captures the midpoint of a batch install, without interrupting the job.
//! `--pick path` answers the file dialogs. The window stays outside the screen and never takes the focus.

use std::path::PathBuf;

use anyhow::{Context, Result, bail};
use eframe::egui::{
    self, Event, Modifiers, PointerButton, Pos2, RawInput, ViewportBuilder, ViewportCommand, pos2, vec2,
};

use crate::app::Page;

/// Frames to wait after the last job, for textures and layout to settle.
const SETTLE: u32 = 12;

#[derive(Debug, Clone)]
pub struct Shot {
    out: PathBuf,
    progress: Option<PathBuf>,
    pending: Option<PathBuf>,
    pub page: Option<Page>,
    /// The step of the first start to show, when the page is that one.
    pub step: Option<usize>,
    /// The mod to open.
    pub chosen: Option<String>,
    /// What every file dialog answers, instead of opening.
    pub pick: Option<PathBuf>,
    /// Places to press before the picture, the last one first, and the one that is held down now.
    clicks: Vec<Pos2>,
    held: Option<Pos2>,
    size: (f32, f32),
    pub scale: f32,
    calm: u32,
}

impl Shot {
    pub fn from_arguments(arguments: impl Iterator<Item = String>) -> Result<Option<Self>> {
        let mut shot = Self {
            out: PathBuf::new(),
            progress: None,
            pending: None,
            page: None,
            step: None,
            chosen: None,
            pick: None,
            clicks: Vec::new(),
            held: None,
            size: (3840.0, 2160.0),
            scale: 2.6,
            calm: 0,
        };
        let mut arguments = arguments.peekable();
        if arguments.peek().is_none() {
            return Ok(None);
        }
        while let Some(name) = arguments.next() {
            let value = arguments.next().with_context(|| format!("{name} needs a value"))?;
            match name.as_str() {
                "--shot" => shot.out = value.into(),
                "--progress-shot" => shot.progress = Some(value.into()),
                "--page" => shot.page = Some(Page::named(&value).with_context(|| format!("no page {value}"))?),
                "--step" => shot.step = Some(value.parse()?),
                "--pick" => shot.pick = Some(value.into()),
                "--mod" => shot.chosen = Some(value),
                "--click" => {
                    let (x, y) = value.split_once(',').context("a place is written 520,430")?;
                    shot.clicks.insert(0, pos2(x.parse()?, y.parse()?));
                }
                "--scale" => shot.scale = value.parse()?,
                "--size" => {
                    let (width, height) = value.split_once('x').context("a size is written 1920x1080")?;
                    shot.size = (width.parse()?, height.parse()?);
                }
                _ => bail!("unknown option {name}"),
            }
        }
        Ok((!shot.out.as_os_str().is_empty()).then_some(shot))
    }

    pub fn window(&self, window: ViewportBuilder) -> ViewportBuilder {
        window
            .with_position(pos2(-20000.0, -20000.0))
            .with_active(false)
            .with_taskbar(false)
            .with_inner_size(vec2(self.size.0, self.size.1))
    }

    /// Press the next place once everything is calm, and let it go a frame later.
    pub fn feed(&mut self, input: &mut RawInput) {
        let (at, pressed) = match self.held.take() {
            Some(at) => (at, false),
            None if self.calm < SETTLE => return,
            None => {
                let Some(at) = self.clicks.pop() else { return };
                (at, true)
            }
        };
        self.held = pressed.then_some(at);
        self.calm = 0;
        let button = PointerButton::Primary;
        input.events.push(Event::PointerMoved(at));
        input.events.push(Event::PointerButton { pos: at, button, pressed, modifiers: Modifiers::default() });
    }

    /// Fix the scale, and take the picture once nothing is `busy` any more.
    pub fn step(&mut self, ctx: &egui::Context, busy: bool, installing: bool) {
        ctx.set_pixels_per_point(self.scale);
        let pixels = vec2(self.size.0, self.size.1) / self.scale;
        if (ctx.viewport_rect().size() - pixels).length() > 1.0 {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(pixels));
        }
        if installing && self.progress.is_some() {
            self.pending = self.progress.take();
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::UserData::default()));
        }
        self.calm = if busy { 0 } else { self.calm + 1 };
        if self.calm == SETTLE && self.clicks.is_empty() {
            ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::UserData::default()));
        }
        let taken = ctx.input(|input| {
            input.events.iter().find_map(|event| match event {
                Event::Screenshot { image, .. } => Some(image.clone()),
                _ => None,
            })
        });
        if let Some(picture) = taken {
            let [width, height] = picture.size;
            let bytes: Vec<u8> = picture.pixels.iter().flat_map(|pixel| [pixel.r(), pixel.g(), pixel.b()]).collect();
            let saved = image::save_buffer(
                self.pending.as_ref().unwrap_or(&self.out),
                &bytes,
                width as u32,
                height as u32,
                image::ExtendedColorType::Rgb8,
            );
            if let Err(error) = saved {
                eprintln!("the picture is not saved: {error}");
            }
            if self.pending.take().is_none() {
                ctx.send_viewport_cmd(ViewportCommand::Close);
            }
        }
        ctx.request_repaint();
    }
}
