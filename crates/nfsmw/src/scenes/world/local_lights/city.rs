//! Enhanced lighting profiles selected from installed glass and canopy geometry.
//! Measurements and design rationale are in docs/specs/night-lighting-v3.md.
use super::{Fixture, fixtures::group_indices, profile::LANTERN_TEXTURE};
use blackbox_solid::Solid;
use glam::{Vec2, Vec3};
use std::sync::Arc;

#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub(in crate::scenes::world) enum Style {
    #[default]
    Road,
    Banner,
    Cluster,
    Globe,
    Court,
    Cage,
    Flood,
    Tower,
    Shelter,
    Theater,
    Neon,
    Sign,
    Amber,
    Barricade,
    Green,
    LaneCross,
    LaneArrow,
    SignLamp,
    Tube,
    /// A flood light on the ground that shines up a wall or a tree, with a warm or a cool lamp.
    UplightWarm,
    UplightCool,
    /// A lit post at the kerb.
    Bollard,
    /// A small lamp on a wall.
    Wall,
}

impl Style {
    pub(in crate::scenes::world) fn tint(self) -> Vec3 {
        match self {
            Self::Cluster | Self::Flood | Self::Tower => Vec3::new(0.86, 1.02, 1.28),
            Self::Globe | Self::Shelter | Self::Tube | Self::Bollard => Vec3::new(0.92, 1.03, 1.13),
            Self::Neon => Vec3::new(0.22, 0.68, 1.45),
            Self::Theater => Vec3::new(1.40, 0.84, 0.48),
            Self::Amber | Self::Barricade => Vec3::new(1.0, 0.39, 0.055),
            Self::LaneCross => Vec3::new(1.0, 0.055, 0.019),
            Self::Green | Self::LaneArrow => Vec3::new(0.055, 1.0, 0.26),
            Self::SignLamp => Vec3::new(0.97, 1.04, 1.16),
            Self::UplightCool => Vec3::new(0.50, 0.80, 1.40),
            _ => Vec3::new(1.26, 0.95, 0.64),
        }
    }

    /// Maximum reach and relative intensity of the pool. Decorative lights
    /// should affect the curb without turning an entire block the same hue.
    pub(super) fn pool(self) -> (f32, f32) {
        match self {
            Self::Banner => (16.0, 0.61),
            Self::Cluster => (18.0, 0.70),
            Self::Globe | Self::Court => (10.0, 0.36),
            Self::Cage => (9.0, 0.42),
            Self::Flood => (30.0, 1.1),
            Self::Tower => (96.0, 3.8),
            Self::Shelter => (6.0, 0.28),
            Self::Theater => (19.0, 0.78),
            Self::Neon => (19.0, 0.52),
            Self::Sign => (0.0, 0.0),
            Self::Amber | Self::Barricade | Self::Green => (7.5, 0.32),
            Self::LaneCross | Self::LaneArrow => (9.0, 0.37),
            Self::SignLamp => (9.5, 0.50),
            Self::UplightWarm | Self::UplightCool => (16.0, 1.25),
            Self::Bollard => (7.0, 0.16),
            Self::Wall => (9.0, 0.30),
            Self::Tube | Self::Road => (f32::INFINITY, 1.0),
        }
    }

    pub(super) fn emission(self) -> f32 {
        match self {
            Self::Sign => 0.62,
            Self::Neon => 0.35,
            Self::Theater => 0.66,
            Self::Amber | Self::Barricade => 1.55,
            Self::Green => 2.4,
            Self::LaneCross | Self::LaneArrow => 1.25,
            _ => 1.0,
        }
    }

    pub(super) fn visible_bulb(self) -> bool {
        !matches!(self, Self::Theater | Self::Neon | Self::Sign | Self::Shelter | Self::SignLamp)
    }

    pub(in crate::scenes::world) fn warning(self) -> bool {
        matches!(self, Self::Amber | Self::Barricade | Self::Green | Self::LaneCross | Self::LaneArrow)
    }

    pub(in crate::scenes::world) fn optics(self) -> bool {
        matches!(self, Self::Road | Self::Banner | Self::Globe | Self::Court | Self::Cage)
    }
}

/// Keep the trim and backing groups on their ordinary day and night materials.
pub(in crate::scenes::world) fn sign(name: &str, texture: u32) -> Option<Style> {
    match texture {
        3427921675 | 1918833625 if name.starts_with("XS_LATESHOW_") => Some(Style::Theater),
        555643546 if name.starts_with("XS_ROSEWOODUNIVERSITY_") => Some(Style::Sign),
        572638769 | 1864106738 if name.starts_with("XS_LOTTO") => Some(Style::Sign),
        3936101977 if name.starts_with("XS_CENTURYSQURARE_") => Some(Style::Sign),
        1160695172 | 1160731109 | 6268533 if name.starts_with("TRN_NEON0") => Some(Style::Neon),
        _ => None,
    }
}

fn section(name: &str, texture: u32) -> Option<Style> {
    match texture {
        LANTERN_TEXTURE if name.starts_with("XO_STREETLIGHTM_1") || name.starts_with("XO_CP_STREETLIGHT_1") => {
            Some(Style::Banner)
        }
        LANTERN_TEXTURE if name.starts_with("XO_STREETLIGHTG_1") => Some(Style::Cluster),
        1296694084 if name.starts_with("XO_STREETLIGHTJ_1") => Some(Style::Globe),
        2354614635 if name.starts_with("XO_COURTLIGHTA_1") => Some(Style::Court),
        2747057174 | 3703970675 if name.starts_with("XO_CAGELIGHT") => Some(Style::Cage),
        4237971217 if name.starts_with("XO_FLOODLIGHTAS_1") => Some(Style::Flood),
        4237971217 if name.starts_with("XO_FLOODLIGHTS_1") => Some(Style::Tower),
        2337555694 if name.starts_with("XO_BUSSHELTERB_1") => Some(Style::Shelter),
        3361185211 if name.starts_with("XO_BUSSHELTERD_1") => Some(Style::Shelter),
        _ => sign(name, texture),
    }
}

#[derive(Clone, Copy)]
struct Face {
    p: [Vec3; 3],
    uv: [Vec2; 3],
}

impl Face {
    fn pane(self, style: Style, texture: u32) -> bool {
        let lo = self.p[0].min(self.p[1]).min(self.p[2]);
        let hi = self.p[0].max(self.p[1]).max(self.p[2]);
        let span = hi.z - lo.z;
        match style {
            Style::Banner => lo.z > 6.68 && hi.z < 7.27 && span > 0.20,
            Style::Cluster => lo.z > 6.76 && hi.z < 7.35 && (0.21..0.28).contains(&span),
            Style::Globe => lo.z > 4.30 && hi.z < 4.86,
            Style::Court => lo.z > 4.13 && span > 0.40,
            Style::Cage if texture == 2747057174 => self.uv.iter().all(|v| v.y > 0.70 && v.y < 0.95),
            Style::Cage => true,
            // The reflective cups occupy the upper half of the shoebox
            // atlas. Leave the support and lower service platforms dark.
            Style::Tower => lo.z > 24.0 && self.uv.iter().all(|v| v.y < 0.49) && lo.x > 0.15,
            Style::Flood => true,
            Style::Tube if texture == 2190812320 => hi.y < -0.32,
            Style::Tube => self.uv.iter().all(|v| v.x > 0.55 && (0.29..0.71).contains(&v.y)),
            Style::Theater => texture == 1918833625,
            Style::Neon | Style::Shelter | Style::Sign => true,
            Style::Road
            | Style::Amber
            | Style::Barricade
            | Style::Green
            | Style::LaneArrow
            | Style::LaneCross
            | Style::SignLamp
            | Style::UplightWarm
            | Style::UplightCool
            | Style::Bollard
            | Style::Wall => false,
        }
    }
}

fn panes(solid: &Solid, base: usize, indices: &[u16], style: Style, texture: u32) -> Option<Vec<Vec3>> {
    let (triangles, rest) = indices.as_chunks::<3>();
    if !rest.is_empty() {
        return None;
    }
    let mut points = Vec::new();
    for triangle in triangles {
        let [Some(a), Some(b), Some(c)] = triangle.map(|i| solid.vertices.get(base.checked_add(usize::from(i))?))
        else {
            return None;
        };
        let p = [a, b, c].map(|v| Vec3::from_array(v.position));
        let uv = [a, b, c].map(|v| Vec2::from_array(v.uv));
        if (Face { p, uv }).pane(style, texture) {
            points.extend(p);
        }
    }
    (!points.is_empty()).then_some(points)
}

pub(super) fn tube(solid: &Solid, base: usize, indices: &[u16], texture: u32) -> Option<Arc<[Vec3]>> {
    panes(solid, base, indices, Style::Tube, texture).map(Arc::from)
}

pub(super) fn source(style: Style, points: Vec<Vec3>) -> Option<Fixture> {
    let lo = points.iter().copied().reduce(Vec3::min)?;
    let hi = points.iter().copied().reduce(Vec3::max)?;
    if !lo.is_finite() || !hi.is_finite() {
        return None;
    }
    let center = (lo + hi) * 0.5;
    let mut position = center.with_z(lo.z - 0.09);
    let direction = match style {
        Style::Flood => Vec3::new(0.0, -0.65, -0.76).normalize(),
        Style::Tower => Vec3::new(0.65, 0.0, -0.76).normalize(),
        _ => Vec3::NEG_Z,
    };
    if style == Style::Shelter {
        position.z = hi.z - 0.55;
    }
    let lens = style.visible_bulb().then(|| Arc::from(points));
    Some(Fixture {
        position,
        direction,
        style,
        street: true,
        fixed: false,
        lens,
        lens_half: Vec2::splat(0.17),
        glow_position: center,
        lantern_half_height: 0.0,
        glass: false,
    })
}

// A sign assembly can span several facades. Light the low edges of the
// actual panels. The middle of their combined bounds can be inside a building.
fn neon_edges(points: &[Vec3]) -> Vec<Fixture> {
    let bottom = points.iter().map(|p| p.z).fold(f32::INFINITY, f32::min);
    let mut lights: Vec<Fixture> = Vec::new();
    let (triangles, _) = points.as_chunks::<3>();
    for tri in triangles {
        let mut edge = tri.iter().filter(|p| p.z < bottom + 0.35);
        let (Some(a), Some(b)) = (edge.next(), edge.next()) else { continue };
        if a.distance_squared(*b) < 3.0 {
            continue;
        }
        let mid = (*a + *b) * 0.5;
        if lights.iter().any(|f| f.position.distance_squared(mid) < 36.0) {
            continue;
        }
        let Some(mut light) = source(Style::Neon, vec![*a, *b]) else { continue };
        let outward = mid.with_z(0.0).normalize_or_zero();
        light.position += outward * 0.55;
        lights.push(light);
        if lights.len() == 3 {
            break;
        }
    }
    lights
}

pub(super) fn fixtures(name: &str, solid: &Solid) -> Vec<Fixture> {
    let mut result = Vec::new();
    let mut panels = Vec::new();
    for group in &solid.groups {
        let Some(texture) = group.diffuse_texture(solid) else { continue };
        let Some(style) = section(name, texture) else { continue };
        let Some(indices) = group_indices(solid, group) else { continue };
        // A combined cage mesh stores multiple complete light housings.
        let stride = match (style, name.contains("_DEINST"), texture) {
            (Style::Cage, true, 2747057174) => 156,
            (Style::Cage, true, _) => 30,
            _ => indices.len().max(1),
        };
        for part in indices.chunks_exact(stride) {
            let Some(points) = panes(solid, group.base_vertex as usize, part, style, texture) else { continue };
            if style == Style::Neon {
                panels.extend(points);
                continue;
            }
            let Some(fixture) = source(style, points) else { continue };
            result.push(fixture);
        }
        if !result.is_empty() {
            break;
        }
    }
    if !panels.is_empty() {
        return neon_edges(&panels);
    }
    result
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn glass_filters_exclude_the_cap_pole_and_banners() {
        let panel = |lo, hi| Face { p: [Vec3::Z * lo, Vec3::Z * hi, Vec3::X + Vec3::Z * hi], uv: [Vec2::ZERO; 3] };
        assert!(panel(7.004, 7.258).pane(Style::Banner, LANTERN_TEXTURE));
        assert!(!panel(7.258, 7.330).pane(Style::Banner, LANTERN_TEXTURE));
        assert!(panel(6.771, 7.011).pane(Style::Cluster, LANTERN_TEXTURE));
        assert!(!panel(7.011, 7.136).pane(Style::Cluster, LANTERN_TEXTURE));
        assert!(!panel(0.39, 4.305).pane(Style::Globe, 1296694084));
        assert_eq!(section("XO_STREETLIGHTM_1B_DW_00", 532543054), None);
        assert_eq!(section("XO_STREETLIGHTJ_1B_00", LANTERN_TEXTURE), None);
        assert_eq!(sign("XS_LATESHOW_1B_00", 1377655153), None);
        assert_eq!(sign("XS_LATESHOW_1B_00", 3427921675), Some(Style::Theater));
    }

    #[test]
    fn neon_pools_follow_low_edges_and_bound_the_light_count() {
        let mut panels = Vec::new();
        for i in 0..8 {
            let a = Vec3::new(i as f32 * 9.0, 10.0, 4.0);
            panels.extend([a, a + Vec3::X * 7.0, a + Vec3::Z * 6.0]);
        }
        let lights = neon_edges(&panels);
        assert_eq!(lights.len(), 3);
        assert!(lights.iter().all(|f| f.position.y > 10.0 && f.position.z < 4.0 && f.lens.is_none()));
    }

    #[test]
    #[ignore = "requires installed scenery"]
    fn installed_city_fixture_coverage() {
        use game_install::GameDir;
        use nfsmw_data::world::{WorldIndex, load_section};
        let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
        let idx = WorldIndex::open(&dir, "L2RA").unwrap();
        let mut stream = dir.open_file(&idx.stream_file).unwrap();
        let mut found = std::collections::BTreeMap::new();
        for (i, s) in idx.sections.iter().enumerate() {
            let data = load_section(&mut stream, i, s).unwrap();
            for solid in data.solids {
                let n = solid.name.to_ascii_uppercase();
                let lights = Fixture::read(&solid);
                for lamp in &lights {
                    if lamp.style == Style::Road {
                        continue;
                    }
                    let count = lamp.lens.as_ref().map_or(0, |p| p.len() / 3);
                    if n == "XO_FLOODLIGHTS_1A_AL_00" {
                        assert_eq!(count, 13 * 8, "all reflector cups");
                    }
                    assert!(lamp.position.is_finite() && lamp.direction.is_normalized());
                    if matches!(lamp.style, Style::Cluster | Style::Globe | Style::Banner) {
                        assert_eq!(lights.len(), 1, "{n}");
                        assert!(count >= 6, "{n}");
                    }
                    found.insert(n.clone(), (lamp.style, lights.len(), count));
                }
            }
        }
        for (name, row) in &found {
            eprintln!("city fixture {name} {row:?}");
        }
        for prefix in ["XO_CP_STREETLIGHT_", "XO_STREETLIGHTM_", "XO_STREETLIGHTJ_", "XO_STREETLIGHTG_"] {
            assert_eq!(found.keys().filter(|n| n.starts_with(prefix)).count(), 3, "{prefix}");
        }
        for kind in [
            Style::Shelter,
            Style::Court,
            Style::Flood,
            Style::Tower,
            Style::Cage,
            Style::Sign,
            Style::Theater,
            Style::Neon,
            Style::Tube,
        ] {
            assert!(found.values().any(|row| row.0 == kind), "{kind:?}");
        }
    }
}
