//! Enhanced warning lights and freeway sign projectors. All geometry is in
//! the owning mesh's frame, including combined scenery baked in world space.
use super::{Fixture, city::Style, fixtures::group_indices};
use crate::scenes::world::environment_lights::BlinkClock;
use blackbox_gfx::LocalLight;
use blackbox_hash::bstring_hash;
use blackbox_solid::Solid;
use blackbox_tpk::TextureAnim;
use glam::{Mat4, Vec2, Vec3};
use nfsmw_data::world::lights::{Kind, markers};

const AMBER: u32 = 2665018195;
const GREEN: u32 = 2360267080;
const CROSS: u32 = 2706068716;
const ARROW: u32 = 1771590190;
const PROJECTOR: u32 = 535917023;

pub(in crate::scenes::world) fn warning(name: &str, texture: u32) -> Option<Style> {
    match texture {
        AMBER if name.starts_with("XS_CHEVRCNRA_") || name.starts_with("XS_MEDIANPOLE") => Some(Style::Amber),
        AMBER
            if name.starts_with("XO_SAWHORSE_")
                || name.starts_with("XO_BRIDGEGATEA_")
                || name.starts_with("XO_RAILROADARM_") =>
        {
            Some(Style::Barricade)
        }
        GREEN if name.starts_with("XS_MEDIANPOLEGREEN_") => Some(Style::Green),
        CROSS if name.starts_with("XO_TOLLBOOTH_LIGHT_") || name.starts_with("XS_TRAFFICSIGNALCROSS_") => {
            Some(Style::LaneCross)
        }
        ARROW if name.starts_with("XS_TRAFFICSIGNALARROW_") => Some(Style::LaneArrow),
        _ => blinks(name, texture).then_some(Style::Amber),
    }
}

/// The amber lamps on the bends and islands of Carbon's city, which blink by the same markers.
fn blinks(name: &str, texture: u32) -> bool {
    ["XSS_CHEVR", "XSU_CHEV", "XSS_MEDIANPOLE"].iter().any(|sign| name.starts_with(sign))
        && ["SFX_BLINKINGHAZARDLIGHT_01_D", "SFX_BLINKORANGELIGHT_01_D"].iter().any(|t| bstring_hash(t) == texture)
}

/// The cross is an animated surface, independent of the three marker clocks.
/// Use the same frame selector as the renderer, including animation-speed changes.
pub(super) fn cross_on(anims: &[TextureAnim], seconds: f32) -> bool {
    anims.iter().find(|a| a.name_hash == CROSS).and_then(|a| a.frame_at(seconds)).is_some_and(|frame| frame != CROSS)
}

pub(super) fn lit(f: &Fixture, transform: Mat4, clock: &BlinkClock, cross: bool) -> bool {
    let kind = match f.style {
        Style::Amber => Kind::AmberBlink,
        // All the bulbs on an unmarked gate share one material and one phase.
        Style::Barricade => return clock.lit(Kind::AmberBlink, transform.w_axis.x),
        Style::Green => Kind::GreenBlink,
        Style::LaneCross => return cross,
        _ => return true,
    };
    clock.lit(kind, transform.transform_point3(f.glow_position).x)
}

pub(super) fn shape(style: Style, light: &mut LocalLight) {
    let (outer, inner) = match style {
        Style::Amber | Style::Barricade | Style::Green => (0.06, 0.48),
        Style::LaneCross | Style::LaneArrow => (0.08, 0.62),
        Style::SignLamp => (0.34, 0.90),
        Style::UplightWarm | Style::UplightCool => (0.62, 0.94),
        Style::Bollard => (0.20, 0.65),
        _ => return,
    };
    light.outer_cos = outer;
    light.inner_cos = inner;
    light.casts_shadow = false;
}

/// The paired lights sit below the sign on inclined brackets. The highest
/// vertices are on the outside edge. Fit the horizontal direction toward
/// the lower edge so opposite gantries illuminate their own lettering.
fn projector(points: &[Vec3], center: Vec3) -> Option<Vec3> {
    let slope: Vec3 = points.iter().map(|&p| (p - center).with_z(0.0) * (center.z - p.z)).sum();
    let inward = slope.try_normalize()?;
    Some((inward + Vec3::Z * 0.85).normalize())
}

pub(super) fn fixture(style: Style, points: &[Vec3], marker: Option<Vec3>) -> Option<Fixture> {
    let lo = points.iter().copied().reduce(Vec3::min)?;
    let hi = points.iter().copied().reduce(Vec3::max)?;
    let center = (lo + hi) * 0.5;
    let extent = (hi - lo).length();
    if !center.is_finite() || !(0.04..4.5).contains(&extent) {
        return None;
    }
    let mut glow_position = marker.filter(|p| p.distance_squared(center) < 0.36).unwrap_or(center);
    let (position, direction) = match style {
        Style::SignLamp => {
            let axis = projector(points, center)?;
            (center + 0.28 * axis, axis)
        }
        Style::LaneCross | Style::LaneArrow => {
            let &[a, b, c, ..] = points else { return None };
            let face = (b - a).cross(c - a).try_normalize()?;
            glow_position += face * 0.045;
            (center + face * 0.25, (face * 0.48 - Vec3::Z).normalize())
        }
        _ => (glow_position + Vec3::Z * 0.12, Vec3::NEG_Z),
    };
    Some(Fixture {
        style,
        position,
        direction,
        street: true,
        fixed: false,
        lens: None,
        lens_half: Vec2::splat(0.16),
        glow_position,
        lantern_half_height: 0.0,
        glass: false,
    })
}

// Triangle order within a support is interleaved. Cluster by the centres
// of the small individual lamp meshes instead of assuming contiguous indices.
fn partition(solid: &Solid, base: usize, indices: &[u16], style: Style) -> Option<Vec<Vec<Vec3>>> {
    let (triangles, remainder) = indices.as_chunks::<3>();
    if !remainder.is_empty() {
        return None;
    }
    let mut groups: Vec<(Vec3, Vec<Vec3>)> = Vec::new();
    for tri in triangles {
        let [Some(a), Some(b), Some(c)] = tri.map(|i| solid.vertices.get(base.checked_add(usize::from(i))?)) else {
            return None;
        };
        let pts = [a, b, c].map(|v| Vec3::from_array(v.position));
        if !pts.iter().all(|p| p.is_finite()) {
            return None;
        }
        let center = (pts[0] + pts[1] + pts[2]) / 3.0;
        let radius = match style {
            Style::SignLamp => 1.4,
            Style::LaneCross | Style::LaneArrow => 1.8,
            _ => 0.72,
        };
        if let Some((_, group)) =
            groups.iter_mut().find(|(anchor, _)| anchor.distance_squared(center) < radius * radius)
        {
            group.extend(pts);
            continue;
        }
        groups.push((center, pts.to_vec()));
    }
    Some(groups.into_iter().map(|(_, points)| points).collect())
}

pub(super) fn fixtures(name: &str, solid: &Solid) -> Option<Vec<Fixture>> {
    for group in &solid.groups {
        let Some(texture) = group.diffuse_texture(solid) else { continue };
        let style = match (texture, name.starts_with("XS_FWY_SUPPORTLIGHTS_")) {
            (PROJECTOR, true) => Style::SignLamp,
            _ => {
                let Some(style) = warning(name, texture) else { continue };
                style
            }
        };
        let indices = group_indices(solid, group)?;
        let parts = partition(solid, group.base_vertex as usize, indices, style)?;
        let marker = markers(solid)
            .into_iter()
            .find(|m| matches!(m.kind, Kind::AmberBlink | Kind::GreenBlink))
            .map(|m| m.position);
        return Some(parts.iter().filter_map(|p| fixture(style, p, marker)).collect());
    }
    None
}
