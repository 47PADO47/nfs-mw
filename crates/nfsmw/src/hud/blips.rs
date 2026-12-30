//! The map blips on the minimap: every [`BlipStyle`] registered here gets a pool of HUD objects from the package, and
//! each frame every blip of a registered style is placed with `blackbox_minimap::place_blip`. A blip whose condition
//! hides it, that is not drawn in its style's visibility, or that lands outside the disc, takes no object; a drawn
//! blip past the pool is not drawn. The look comes from the style, on the binding's tick (`docs/specs/hud-minimap.md`
//! section 7).

use blackbox_feng::{ObjectRef, PackageId, Runtime, fe_hash_upper};
use blackbox_minimap::Orientation;

use super::blip_style::{BlipStyle, MapBlip, TICK_SECONDS, colour_to_apply, drawn_in, look_of};
use super::blip_styles;
use super::minimap::MinimapBinding;
use super::state::{HudState, MapPosition};

/// One HUD object of a style's pool, with the colour the package gave it.
struct Slot {
    style: usize,
    object: ObjectRef,
    package: [u8; 4],
}

/// The registered styles, their pools and the frame counter that animates them.
pub struct BlipBinding {
    styles: Vec<Box<dyn BlipStyle>>,
    slots: Vec<Slot>,
    /// Seconds since the binding began, advanced by the frame time. The look tick is this over `TICK_SECONDS`.
    elapsed: f32,
}

impl BlipBinding {
    /// The game's own styles.
    pub fn builtin(rt: &mut Runtime, package: PackageId) -> Self {
        Self::new(rt, package, blip_styles::builtin())
    }

    /// Registers `styles`, finds their pools' objects and hides them all.
    pub fn new(rt: &mut Runtime, package: PackageId, styles: Vec<Box<dyn BlipStyle>>) -> Self {
        let mut binding = Self { styles: Vec::new(), slots: Vec::new(), elapsed: 0.0 };
        for style in styles {
            binding.add(rt, package, style);
        }
        binding
    }

    /// The name hashes of the pool objects of the styles registered now (see `HudViewport::new`).
    pub fn icon_hashes(&self) -> Vec<u32> {
        self.styles.iter().flat_map(|style| style.icons()).map(|name| fe_hash_upper(&name)).collect()
    }

    /// Registers one more style. A style whose name is already registered is ignored.
    pub fn add(&mut self, rt: &mut Runtime, package: PackageId, style: Box<dyn BlipStyle>) {
        if self.styles.iter().any(|s| s.name() == style.name()) {
            return;
        }
        let index = self.styles.len();
        let icons = style.icons();
        let mut found = 0;
        for name in &icons {
            let Some(object) = rt.find(package, fe_hash_upper(name)) else {
                continue;
            };
            rt.set_hidden(object, true);
            let package = rt.object(object).map_or([0xff; 4], |state| state.data.colour_rgba());
            self.slots.push(Slot { style: index, object, package });
            found += 1;
        }
        // A style whose icons are not in the package stays registered: it draws once its objects exist.
        log::info!("blip style {}: {found} of {} pool objects in the HUD package", style.name(), icons.len());
        self.styles.push(style);
    }

    /// Moves the looks on by `dt` seconds. Call once per frame.
    pub fn advance(&mut self, dt: f32) {
        self.elapsed += dt;
    }

    /// Places the blips of `state` on the minimap. Call before `Runtime::update`, after the minimap itself.
    pub fn apply(&mut self, rt: &mut Runtime, state: &HudState, minimap: &MinimapBinding) {
        let tick = (self.elapsed / TICK_SECONDS) as u32;
        self.hide_all(rt);
        let Some(at) = state.minimap else {
            return;
        };
        let view = minimap.view(state, &at);
        let centre = minimap.centre();
        let mut used = vec![0usize; self.styles.len()];
        // The nearest blip of each nearest-only style, by its index in `state.blips`.
        let nearest: Vec<Option<usize>> = self
            .styles
            .iter()
            .map(
                |style| if style.nearest_only() { nearest_blip(&state.blips, style.name(), at.position) } else { None },
            )
            .collect();
        let destination = Destination::of(&state.blips);
        let bare = destination.and_then(|to| to.icon_of_its_own(&state.blips));
        for (bi, blip) in state.blips.iter().chain(&bare).enumerate() {
            let sought = destination.is_some_and(|to| to.holds(blip));
            let pool = match blip.style {
                blip_styles::CHALLENGER => blip_styles::RACER,
                name => name,
            };
            let Some(index) = self.styles.iter().position(|s| s.name() == pool) else {
                continue;
            };
            let style = self.styles[index].as_ref();
            if style.nearest_only() && nearest[index] != Some(bi) && !sought {
                continue;
            }
            let Some(look) = look_of(style, blip, tick) else {
                continue;
            };
            let direction = direction_of(blip, &at);
            let placed = minimap.blip(&view, at.orientation, blip.position, direction);
            if !drawn_in(style.visibility(blip), placed.inside) && !sought {
                continue;
            }
            let Some(slot) = self.slots.iter().filter(|s| s.style == index).nth(used[index]) else {
                continue;
            };
            let o = slot.object;
            // The place the route leads to stays on the rim however far it is.
            let alpha = if sought { look.alpha } else { placed.alpha * look.alpha };
            // Only a blip that is drawn takes an object: one out of the disc must not hide a nearer one.
            if alpha <= 0.0 {
                continue;
            }
            used[index] += 1;
            rt.set_hidden(o, false);
            let mut offset = placed.offset;
            if blip.style == blip_styles::CHALLENGER {
                let player = minimap.blip(&view, at.orientation, at.position, direction);
                offset = blip_styles::offer_position(offset.into(), player.offset.into(), 1.).to_array();
            }
            rt.set_position_xy(o, centre[0] + offset[0], centre[1] + offset[1]);
            rt.set_rotation_z(o, (placed.rotation + look.spin).to_radians());
            // The colour's alpha would overwrite the fade, so the colour goes first and the fade last.
            // Return a reused car arrow to its package tint at race start.
            let tint = match blip.style {
                blip_styles::CHALLENGER => Some(blip_styles::CHALLENGER_TINT),
                blip_styles::RACER => Some(look.colour.unwrap_or(slot.package)),
                _ => colour_to_apply(&look, style.fallback_colour(), slot.package),
            };
            if let Some(colour) = tint {
                rt.set_colour_rgba(o, colour);
            }
            if !style.keeps_package_alpha() {
                rt.set_alpha(o, (alpha * 255.0) as u8);
            }
            if let Some(script) = look.script.filter(|script| rt.script_of(o) != Some(*script)) {
                rt.run_script(o, script);
            }
        }
    }

    fn hide_all(&self, rt: &mut Runtime) {
        for slot in &self.slots {
            rt.set_hidden(slot.object, true);
        }
    }
}

/// How near to the end of the GPS route a place's icon counts as the one the route leads to, metres: the route ends on the
/// road beside the place.
const DESTINATION_REACH: f32 = 40.0;

/// The end of the GPS route.
#[derive(Clone, Copy)]
struct Destination(MapBlip);

impl Destination {
    fn of(blips: &[MapBlip]) -> Option<Self> {
        blips.iter().find(|blip| blip.style == blip_styles::GPS && blip.active).copied().map(Self)
    }

    /// Whether `blip` belongs to the end of the route: the glow, or the icon of a place there.
    fn holds(&self, blip: &MapBlip) -> bool {
        let away = |i: usize| blip.position[i] - self.0.position[i];
        blip.heading.is_none() && away(0).hypot(away(1)) <= DESTINATION_REACH
    }

    /// The checkpoint's icon for an end that no place's icon marks (a point set by a command or a mod) **[ours]**.
    fn icon_of_its_own(&self, blips: &[MapBlip]) -> Option<MapBlip> {
        let marked = blips.iter().any(|blip| blip.style != blip_styles::GPS && self.holds(blip));
        (!marked).then_some(MapBlip { style: blip_styles::CHECKPOINT, ..self.0 })
    }
}

/// The index in `blips` of the blip of `style` nearest to `from` (render space), or `None` when there is none.
pub(super) fn nearest_blip(blips: &[MapBlip], style: &str, from: [f32; 2]) -> Option<usize> {
    let distance = |b: &MapBlip| {
        let (dx, dy) = (b.position[0] - from[0], b.position[1] - from[1]);
        dx * dx + dy * dy
    };
    blips
        .iter()
        .enumerate()
        .filter(|(_, b)| b.style == style)
        .min_by(|(_, a), (_, b)| distance(a).total_cmp(&distance(b)))
        .map(|(i, _)| i)
}

/// The direction a blip is placed with. A moving one (a cop, the helicopter) points the way it is going. A fixed one stays
/// upright on the screen: north on a north-up map, as the original sets the blips' rotation to 0 there, and the player's
/// heading on a map that turns under the arrow (`docs/specs/hud-minimap.md` section 4, step 7).
pub(super) fn direction_of(blip: &MapBlip, at: &MapPosition) -> [f32; 2] {
    if let Some(heading) = blip.heading {
        return heading;
    }
    match at.orientation {
        Orientation::North => [0.0, 1.0],
        Orientation::Heading => at.heading,
    }
}
