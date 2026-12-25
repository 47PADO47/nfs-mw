//! The pieces the HUD draws with: solid leaning panels with their slash, tiles, cards, labels, bars, small line icons and
//! key caps, each laid out at the HUD scale and faded by `[custom_hud] opacity` times the element's own fade.
//! A component collects them in [`Parts`] while it lays out, and draws the [`Drawn`] list in the order they were added,
//! so a panel added before its text draws under it.

use blackbox_ui::{Component, DEFAULT_Z, DrawList, Image, LayoutCx, LineJoin, Polyline, Rect};
use glam::Vec2;

use super::art;
use super::layout::{Anchor, HudBox};
use super::shape::{Rgba, Shape, deep, mix};
use super::text::{Label, Sizing, size};
use super::tokens::{fade, keys};
use crate::settings::hud::HudSettings;
use crate::ui::input_icons::{ATLAS, Glyph};
use crate::ui::prompts::Prompt;

/// How far a bare label's shadow lies from it at scale 1, its share of the label's opacity, and the share of the thinner
/// one on the other side.
const SHADOW_DROP: f32 = 0.8;
const SHADOW: f32 = 0.72;
const HALO: f32 = 0.42;
/// How solid a panel is, and with high contrast; the share of the text colour its dust has; and how much of a panel one
/// whole picture of the grit covers, at scale 1.
const PANEL: f32 = 0.97;
const PANEL_CONTRAST: f32 = 1.0;
const DUST: f32 = 0.07;
const GRIT_SPAN: f32 = 260.0;
/// The slash that closes a panel at its outer side, at scale 1: its width, and the gap between the two.
const SLASH: f32 = 4.2;
const SLASH_GAP: f32 = 5.0;
/// How solid a card's ground is at its icon and at its other end, and the room beside its text at scale 1.
const CARD: (f32, f32) = (0.94, 0.62);
const CARD_PAD: f32 = 7.0;
/// The depth of bare text.
const TEXT_Z: f32 = DEFAULT_Z - 0.5;

/// How a card is drawn: the width of its icon's tile at scale 1, the tile's colour, whether it is a warning that stands on
/// a full ground, and its depth.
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
    /// These parts, then `more`.
    pub fn then(mut self, more: Drawn) -> Self {
        self.0.extend(more.0);
        self
    }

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
    /// `[custom_hud] opacity`, at what shows of the frame's elements.
    base: f32,
    /// What the next parts draw at: the base times the element's fade.
    opacity: f32,
    drawn: Vec<Box<dyn Component>>,
}

impl<'a> Parts<'a> {
    /// Parts laid out against `cx`'s skin in `frame`, sized and faded by `settings`.
    pub fn new(cx: &LayoutCx<'a>, frame: HudBox, settings: &HudSettings) -> Self {
        let sizing = Sizing::of(&frame, settings);
        let base = settings.opacity * frame.shown();
        Self { cx: *cx, frame, sizing, base, opacity: base, drawn: Vec::new() }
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

    pub fn scale(&self) -> f32 {
        self.frame.scale()
    }

    /// The context the parts are laid out with, for one that is not made here.
    pub fn cx(&self) -> LayoutCx<'a> {
        self.cx
    }

    /// The text sizing the parts are drawn at.
    pub fn sizing(&self) -> Sizing {
        self.sizing
    }

    /// Draws the parts that follow at `fade` times the HUD's opacity, which counts as at least `floor`: a warning that
    /// must be read whatever the player set.
    pub fn fade_from(&mut self, floor: f32, fade: f32) {
        self.opacity = self.base.max(floor * self.frame.shown()) * fade.clamp(0.0, 1.0);
    }

    /// A panel over `rect`: a solid, leaning slab of the look's near-black with dust in it. What the HUD says stands on one.
    pub fn panel(&mut self, rect: Rect) {
        self.panel_at(rect, DEFAULT_Z);
    }

    /// A panel at depth `z`.
    pub fn panel_at(&mut self, rect: Rect, z: f32) {
        self.ground(rect, (self.solidity(PANEL), self.solidity(PANEL)), z);
    }

    /// `share`, or nearly solid with high contrast.
    fn solidity(&self, share: f32) -> f32 {
        match self.high_contrast() {
            true => PANEL_CONTRAST,
            false => share,
        }
    }

    /// The near-black over `rect`, as solid as the two numbers at its left and at its right, with its dust.
    fn ground(&mut self, rect: Rect, (left, right): (f32, f32), z: f32) {
        let ends = [self.colour(keys::INK, left), self.colour(keys::INK, right)];
        let [bright, dim] = [left, right].map(|share| self.colour(keys::TEXT, DUST * share));
        let uv = self.grit(rect);
        self.shape(Shape::new().at_depth(z).shaded(rect, ends).part_of(
            art::GRIT,
            rect,
            uv,
            [bright, dim, dim, bright],
        ));
    }

    /// The part of the grit's picture that lies on `rect`, so its grain is the same size on every slab.
    fn grit(&self, rect: Rect) -> [f32; 4] {
        let span = GRIT_SPAN * self.scale();
        let (w, h) = ((rect.w / span).min(0.95), (rect.h / span).min(0.65));
        [0.03, 0.30, 0.03 + w, 0.30 + h]
    }

    /// A solid leaning tile of `key` over `rect` with grit in its paint: what a panel wants seen first.
    pub fn tile(&mut self, rect: Rect, key: &str) {
        self.tile_at(rect, key, DEFAULT_Z);
    }

    /// A tile at depth `z`.
    pub fn tile_at(&mut self, rect: Rect, key: &str, z: f32) {
        let (paint, grit) = (self.paint(key), self.colour(keys::INK, 0.45));
        let uv = self.grit(rect);
        self.shape(Shape::new().at_depth(z).shaded(rect, paint).part_of(art::GRIT, rect, uv, [grit; 4]));
    }

    /// The colours a solid fill of `key` runs between, left to right: the accent deepens, as on a menu's selected row.
    pub fn paint(&self, key: &str) -> [Rgba; 2] {
        let colour = self.colour(key, 1.0);
        match key == keys::ACCENT {
            true => [mix(colour, [255, 255, 255, colour[3]], 0.10), deep(colour)],
            false => [colour; 2],
        }
    }

    /// The slash that closes `panel` at its left (`side` -1) or right (1), in `key`.
    pub fn slash(&mut self, panel: Rect, side: f32, key: &str, z: f32) {
        let s = self.scale();
        let away = panel.w / 2.0 + (SLASH_GAP + SLASH / 2.0) * s;
        let slash = Rect::new(panel.x + side * away, panel.y, SLASH * s, panel.h);
        self.shape(Shape::new().at_depth(z).shaded(slash, self.paint(key)));
    }

    /// A card over `rect` and where its contents go: a tile in the card's colour for the icon, and a dark ground that gets
    /// lighter towards its end (a solid one for a warning and with high contrast).
    pub fn card(&mut self, rect: Rect, card: Card) -> CardFaces {
        let s = self.scale();
        let tab = edges(rect.min_x(), rect.min_y(), rect.min_x() + card.tab * s, rect.max_y());
        let end = match card.solid {
            true => CARD.0,
            false => CARD.1,
        };
        self.ground(rect, (self.solidity(CARD.0), self.solidity(end)), card.z);
        self.tile_at(tab, card.key, card.z);
        let text = edges(tab.max_x() + CARD_PAD * s, rect.min_y(), rect.max_x() - CARD_PAD * s, rect.max_y());
        CardFaces { tab, text, icon: on(card.key) }
    }

    /// The ground of a call across the middle of the screen: a panel over `rect` between two slashes in `key`.
    pub fn band(&mut self, rect: Rect, key: &str) {
        self.panel(rect);
        for side in [-1.0, 1.0] {
            self.slash(rect, side, key, DEFAULT_Z);
        }
    }

    /// A bar over `rect` filled from the left to `fraction` in `key`.
    pub fn gauge(&mut self, rect: Rect, fraction: f32, key: &str) {
        let fraction = match fraction.is_nan() {
            true => 0.0,
            false => fraction.clamp(0.0, 1.0),
        };
        let full = Rect::new(rect.min_x() + rect.w * fraction / 2.0, rect.y, rect.w * fraction, rect.h);
        let track = self.colour(keys::INK, self.solidity(PANEL));
        self.shape(Shape::new().slab(rect, track).shaded(full, self.paint(key)));
    }

    /// `label` at a smaller size when it is wider than `room` canvas units.
    pub fn fitted(&self, label: Label, room: f32) -> Label {
        label.fitted(room, self.sizing)
    }

    /// The rectangle of an element `size` units across at scale 1, at `anchor`, moved by `offset` (`HudBox::place`).
    pub fn place(&self, anchor: Anchor, offset: (f32, f32), size: (f32, f32)) -> Rect {
        self.frame.place(anchor, offset, size)
    }

    /// `label` laid out in `rect`.
    pub fn text(&mut self, label: Label, rect: Rect) {
        let text = label.opacity(self.opacity).laid_out(rect, self.sizing, &self.cx);
        self.drawn.push(Box::new(text));
    }

    /// `label` in `rect` straight over the world, with no panel: a dark copy just behind it and a thinner one on its other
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

    /// Whether the look is the high-contrast one, which makes every ground nearly solid.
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
    /// on a white tile.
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

/// The colour of what stands on a solid fill of `key`.
pub fn on(key: &str) -> &'static str {
    match key {
        keys::ACCENT => keys::ON_ACCENT,
        keys::CRITICAL => keys::CRITICAL_TEXT,
        keys::DANGER | keys::POLICE => keys::TEXT,
        _ => keys::INK,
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
