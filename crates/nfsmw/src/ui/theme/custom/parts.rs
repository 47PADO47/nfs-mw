//! The pieces the contextual layouts draw with: plates, labels, solid fills, segmented and continuous bars, small line
//! icons and key caps, each laid out at the HUD scale and faded by `[custom_hud] opacity` times the element's own fade.
//! A component collects them in [`Parts`] while it lays out, and draws the [`Drawn`] list in the order they were added,
//! so a plate added before its text draws under it.

use blackbox_ui::{Component, DEFAULT_Z, DrawList, Image, LayoutCx, LineJoin, Polyline, Rect};
use glam::Vec2;

use super::art;
use super::layout::{Anchor, HudBox};
use super::plate::{Plate, PlateStyle};
use super::shape::{Rgba, Shape, clear};
use super::text::{Label, Sizing, size};
use super::tokens::{fade, keys};
use crate::settings::hud::HudSettings;
use crate::ui::input_icons::{ATLAS, Glyph};
use crate::ui::prompts::Prompt;

/// The gap between two segments of a segmented bar, at scale 1.
const SEGMENT_GAP: f32 = 2.5;
/// The width of the coloured tick that leads a card, and the room beside its text, at scale 1.
const CARD_TICK: f32 = 3.0;
const CARD_PAD: f32 = 5.0;
/// The lean of a small bar, and the share of the text colour its empty part has.
const GAUGE_LEAN: f32 = 0.5;
const GAUGE_EMPTY: f32 = 0.22;
/// How far a bare label's shadow lies from it at scale 1, its share of the label's opacity, the share of the thinner one
/// on the other side, and the soft ground's.
const SHADOW_DROP: f32 = 0.8;
const SHADOW: f32 = 0.72;
const HALO: f32 = 0.42;
const SHADE: f32 = 0.16;
/// How far that ground reaches past the text before it is gone, at scale 1.
const SHADE_REACH: (f32, f32) = (34.0, 20.0);
/// The mark under a band at scale 1.
const BAND_MARK: (f32, f32) = (26.0, 2.4);
/// The depths of bare text and of the ground behind it.
const TEXT_Z: f32 = DEFAULT_Z - 0.5;
const SHADE_Z: f32 = DEFAULT_Z + 1.0;

/// How a card is drawn: the width of its icon's cell at scale 1, the colour of its tick and icon, whether it is a warning
/// that stands on a full ground, and its depth.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Card {
    pub tab: f32,
    pub key: &'static str,
    pub solid: bool,
    pub z: f32,
}

/// Where a card's contents go: the cell for its icon, the room for its text, and the icon's colour key.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct CardFaces {
    pub tab: Rect,
    pub text: Rect,
    pub icon: &'static str,
}

/// The laid-out parts of a component for one frame.
#[derive(Default)]
pub struct Drawn(Vec<Box<dyn Component>>);

impl Component for Drawn {
    /// The parts are laid out as they are added.
    fn layout(&mut self, _cx: &LayoutCx<'_>, _bounds: Rect) {}

    fn build(&self, out: &mut DrawList) {
        Drawn::build(self, out);
    }
}

impl Drawn {
    /// Emits every part, in the order it was added.
    pub fn build(&self, out: &mut DrawList) {
        for part in &self.0 {
            part.build(out);
        }
    }
}

/// The parts of one component as it lays out: the frame it is placed in, the text sizing and the opacity it draws at.
pub struct Parts<'a> {
    cx: LayoutCx<'a>,
    frame: HudBox,
    sizing: Sizing,
    /// `[custom_hud] opacity`.
    base: f32,
    /// What the next parts draw at: the base times the element's fade.
    opacity: f32,
    drawn: Vec<Box<dyn Component>>,
}

impl<'a> Parts<'a> {
    /// Parts laid out against `cx`'s skin in `frame`, sized and faded by `settings`.
    pub fn new(cx: &LayoutCx<'a>, frame: HudBox, settings: &HudSettings) -> Self {
        let sizing = Sizing::of(&frame, settings);
        Self { cx: *cx, frame, sizing, base: settings.opacity, opacity: settings.opacity, drawn: Vec::new() }
    }

    /// Draws the parts that follow at `fade` (0 to 1) times the HUD's opacity.
    pub fn fade(&mut self, fade: f32) {
        self.opacity = self.base * fade.clamp(0.0, 1.0);
    }

    /// Draws what `draw` adds at `share` (0 to 1) of the parts' opacity.
    pub fn dim(&mut self, share: f32, draw: impl FnOnce(&mut Self)) {
        let whole = self.opacity;
        self.opacity = whole * share;
        draw(self);
        self.opacity = whole;
    }

    /// Draws the parts that follow at least at `floor`, whatever the HUD's opacity (a safety warning).
    pub fn at_least(&mut self, floor: f32) {
        self.opacity = self.opacity.max(floor);
    }

    pub fn scale(&self) -> f32 {
        self.frame.scale()
    }

    /// The text sizing the parts are drawn at.
    pub fn sizing(&self) -> Sizing {
        self.sizing
    }

    /// Draws the parts that follow at `fade` times the HUD's opacity, which counts as at least `floor`: a warning that
    /// must be read whatever the player set.
    pub fn fade_from(&mut self, floor: f32, fade: f32) {
        self.opacity = self.base.max(floor) * fade.clamp(0.0, 1.0);
    }

    /// A card over `rect` and where its text goes: a leaning tick in the card's colour, the icon's cell, and behind it all
    /// a dark ground that runs out to the right (a full one with high contrast, a deeper one for a warning). The words are
    /// always light on dark; only the tick and the icon carry the colour.
    pub fn card(&mut self, rect: Rect, card: Card) -> CardFaces {
        let s = self.scale();
        let tick = edges(rect.min_x(), rect.min_y(), rect.min_x() + CARD_TICK * s, rect.max_y());
        let tab = edges(tick.max_x(), rect.min_y(), tick.max_x() + card.tab * s, rect.max_y());
        let ground = match (self.high_contrast(), card.solid) {
            (true, _) => [self.colour(keys::SURFACE, 1.0); 2],
            (false, true) => [self.colour(keys::INK, 0.92), self.colour(keys::INK, 0.55)],
            (false, false) => [self.colour(keys::INK, 0.72), self.colour(keys::INK, 0.0)],
        };
        let colour = self.colour(card.key, 1.0);
        self.shape(Shape::new().at_depth(card.z).shaded(rect, ground).slab(tick, colour));
        let text = edges(tab.max_x() + CARD_PAD * s, rect.min_y(), rect.max_x() - CARD_PAD * s, rect.max_y());
        CardFaces { tab, text, icon: card.key }
    }

    /// The ground of a call across the middle of the screen: dark in the middle of `rect`, gone at both ends, with a short
    /// leaning mark of `key` under its middle.
    pub fn band(&mut self, rect: Rect, key: &str) {
        if self.high_contrast() {
            self.plate(rect, PlateStyle::SURFACE);
        }
        let s = self.scale();
        let (ink, mark) = (self.colour(keys::INK, 0.6), self.colour(key, 1.0));
        let half = Rect::new(rect.x - rect.w / 4.0, rect.y, rect.w / 2.0, rect.h);
        let shape = Shape::new()
            .across(half, clear(ink), ink)
            .across(Rect { x: rect.x + rect.w / 4.0, ..half }, ink, clear(ink))
            .leaning(GAUGE_LEAN)
            .slab(Rect::new(rect.x, rect.max_y(), BAND_MARK.0 * s, BAND_MARK.1 * s), mark);
        self.shape(shape);
    }

    /// A leaning bar over `rect` filled from the left to `fraction` in `key`, with a light of strength `glow` under the
    /// filled part.
    pub fn gauge(&mut self, rect: Rect, fraction: f32, key: &str, glow: f32) {
        let fraction = match fraction.is_nan() {
            true => 0.0,
            false => fraction.clamp(0.0, 1.0),
        };
        let full = Rect::new(rect.min_x() + rect.w * fraction / 2.0, rect.y, rect.w * fraction, rect.h);
        let shape = Shape::new()
            .light((full.x, full.y), (0.62 * full.w, 3.2 * full.h), self.colour(key, glow))
            .leaning(GAUGE_LEAN)
            .slab(rect, self.colour(keys::TEXT, GAUGE_EMPTY))
            .slab(full, self.colour(key, 1.0));
        self.shape(shape);
    }

    /// `label` at a smaller size when it is wider than `room` canvas units.
    pub fn fitted(&self, label: Label, room: f32) -> Label {
        label.fitted(room, self.sizing)
    }

    /// The rectangle of an element `size` units across at scale 1, at `anchor`, moved by `offset` (`HudBox::place`).
    pub fn place(&self, anchor: Anchor, offset: (f32, f32), size: (f32, f32)) -> Rect {
        self.frame.place(anchor, offset, size)
    }

    /// A plate over `rect` in `style` (its own opacity times the parts' opacity).
    pub fn plate(&mut self, rect: Rect, style: PlateStyle) {
        let style = style.scaled(self.scale()).with_opacity(style.opacity * self.opacity);
        self.drawn.push(Box::new(Plate::new(rect, style, &self.cx)));
    }

    /// `label` laid out in `rect`.
    pub fn text(&mut self, label: Label, rect: Rect) {
        let text = label.opacity(self.opacity).laid_out(rect, self.sizing, &self.cx);
        self.drawn.push(Box::new(text));
    }

    /// `label` in `rect` straight over the world, with no plate: a dark copy just behind it and a thinner one on its other
    /// side keep it readable on a bright ground.
    pub fn bare(&mut self, label: Label, rect: Rect) {
        let drop = SHADOW_DROP * self.scale();
        for (away, share) in [(drop, SHADOW), (-0.7 * drop, HALO)] {
            let shadow = label.clone().colour(keys::INK).opacity(self.opacity * share).z(TEXT_Z + 0.1);
            let below = Rect::new(rect.x + away, rect.y + away, rect.w, rect.h);
            self.drawn.push(Box::new(shadow.laid_out(below, self.sizing, &self.cx)));
        }
        self.text(label.z(TEXT_Z), rect);
    }

    /// How wide `label` is drawn, canvas units.
    pub fn width(&self, label: &Label) -> f32 {
        label.width(self.sizing)
    }

    /// The skin colour `key` at the parts' opacity times `share`, for a [`Shape`]. Clear when the skin lacks it.
    pub fn colour(&self, key: &str, share: f32) -> Rgba {
        self.cx.skin.colour(key).map_or([0; 4], |colour| fade(colour, self.opacity * share))
    }

    /// Whether the look is the high-contrast one, which puts plates behind what otherwise has none.
    pub fn high_contrast(&self) -> bool {
        self.cx.skin.colour(keys::OUTLINE).is_some()
    }

    /// Adds a part already laid out.
    pub fn push(&mut self, part: impl Component + 'static) {
        self.drawn.push(Box::new(part));
    }

    /// Adds `shape`, in the colours it was made with.
    pub fn shape(&mut self, shape: Shape) {
        if !shape.is_empty() {
            self.drawn.push(Box::new(shape));
        }
    }

    /// The ground behind `rect`'s bare text: a soft shadow that fades out all round, or a solid plate with high contrast.
    pub fn shade(&mut self, rect: Rect) {
        if self.high_contrast() {
            self.plate(rect.inset(-4.0, -3.0), PlateStyle::SURFACE.with_z(SHADE_Z));
            return;
        }
        let ink = self.colour(keys::INK, SHADE);
        let s = self.scale();
        self.shape(Shape::new().at_depth(SHADE_Z).upright().soft(rect, (SHADE_REACH.0 * s, SHADE_REACH.1 * s), ink));
    }

    /// A bar of `count` leaning segments across `rect`, the first `lit` in `on` and the rest faint.
    pub fn segments(&mut self, rect: Rect, count: usize, lit: usize, on: &'static str) {
        if count == 0 {
            return;
        }
        let gap = SEGMENT_GAP * self.scale();
        let width = ((rect.w - gap * (count - 1) as f32) / count as f32).max(0.0);
        let (on, off) = (self.colour(on, 1.0), self.colour(keys::TEXT, GAUGE_EMPTY));
        let mut shape = Shape::new().leaning(GAUGE_LEAN);
        for i in 0..count {
            let left = rect.min_x() + i as f32 * (width + gap);
            let colour = match i < lit {
                true => on,
                false => off,
            };
            shape = shape.slab(edges(left, rect.min_y(), left + width, rect.max_y()), colour);
        }
        self.shape(shape);
    }

    /// A line through `points` (canvas units), `width` units wide at scale 1, in the skin colour `key`. Nothing when the
    /// skin lacks the colour.
    pub fn stroke(&mut self, points: Vec<Vec2>, width: f32, key: &'static str) {
        let Some(colour) = self.cx.skin.colour(key) else { return };
        let line = Polyline::new(points, width * self.scale() / art::LINE_BODY, fade(colour, self.opacity))
            .with_join(LineJoin::Mitre { limit: 2.0 })
            .with_texture(art::LINE);
        self.drawn.push(Box::new(line));
    }

    /// The key cap of an action's live binding (`ui/prompts.rs`) in `rect`: the controller's glyph, or the key's name
    /// on a small raised plate.
    pub fn key(&mut self, prompt: &Prompt, rect: Rect) {
        match prompt {
            Prompt::Icon(glyph) => self.glyph(*glyph, rect),
            Prompt::Key(name) => {
                self.shape(Shape::new().slab(rect, self.colour(keys::TEXT, 1.0)));
                self.text(key_label(name), rect);
            }
        }
    }

    /// How wide the key cap of `prompt` is, `height` units high at scale 1, in canvas units.
    pub fn key_width(&self, prompt: &Prompt, height: f32) -> f32 {
        let side = height * self.scale();
        match prompt {
            Prompt::Icon(_) => side,
            Prompt::Key(name) => (self.width(&key_label(name)) + 10.0 * self.scale()).max(side),
        }
    }

    /// A controller glyph from the input prompts' atlas, square in `rect`.
    fn glyph(&mut self, glyph: Glyph, rect: Rect) {
        let side = rect.w.min(rect.h);
        let mut image = Image::raw(ATLAS).with_uv(glyph.uv()).with_tint(fade([255, 255, 255, 255], self.opacity));
        image.layout(&self.cx, Rect::new(rect.x, rect.y, side, side));
        self.drawn.push(Box::new(image));
    }

    /// The parts, ready to build. Empty when the parts draw at no opacity.
    pub fn finish(self) -> Drawn {
        if self.base <= 0.0 {
            return Drawn::default();
        }
        Drawn(self.drawn)
    }
}

/// The name on a key cap.
fn key_label(name: &str) -> Label {
    Label::heading(name.to_uppercase(), size::HEADING).colour(keys::INK).justify(centred())
}

/// Text centred both ways in its rectangle.
pub fn centred() -> u32 {
    blackbox_ui::justify::H_CENTRE | blackbox_ui::justify::V_CENTRE
}

/// Text at the left, centred vertically.
pub fn left() -> u32 {
    blackbox_ui::justify::V_CENTRE
}

/// Text at the right, centred vertically.
pub fn right() -> u32 {
    blackbox_ui::justify::H_RIGHT | blackbox_ui::justify::V_CENTRE
}

/// The rectangle with the given edges (a `Rect` is centred).
pub fn edges(x0: f32, y0: f32, x1: f32, y1: f32) -> Rect {
    Rect::new((x0 + x1) / 2.0, (y0 + y1) / 2.0, (x1 - x0).max(0.0), (y1 - y0).max(0.0))
}

/// Lays cells out left to right along a row at the HUD scale: each cell is as tall as the row and as wide as asked.
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Row {
    x: f32,
    top: f32,
    height: f32,
    scale: f32,
}

impl Row {
    /// A row from the left edge `left`, between `top` and `top + height` (canvas units), with widths at `scale`.
    pub fn new(left: f32, top: f32, height: f32, scale: f32) -> Self {
        Self { x: left, top, height, scale }
    }

    /// The next cell, `width` units wide at scale 1.
    pub fn cell(&mut self, width: f32) -> Rect {
        let w = width * self.scale;
        let rect = edges(self.x, self.top, self.x + w, self.top + self.height);
        self.x += w;
        rect
    }

    /// Leaves `width` units at scale 1 empty.
    pub fn skip(&mut self, width: f32) {
        self.x += width * self.scale;
    }
}
