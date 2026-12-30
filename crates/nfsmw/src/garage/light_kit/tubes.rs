//! The lamps of a light kit as parts of the car: tubes or LED strips on brackets, fitted once per car to the underside
//! of its assembled body, so a body kit moves them along with it.
use super::{Catalog, Look, Mount, Strip, emit::Shine};
use blackbox_gfx::{EffectLayer, EffectVertex};
use glam::{Vec2, Vec3};
use nfsmw_data::car::{CarModel, damage::is_corner_overlay, slot};

const CELL: f32 = 0.025;
/// Outer radius of a tube's glass.
const RADIUS: f32 = 0.011;
/// The surface overlays carry a pattern across their width. It is opaque here.
const SOLID: f32 = 0.439_823;
const HOUSING: [u8; 4] = [16, 17, 19, 255];

#[derive(Debug, Clone, Copy, PartialEq)]
pub(crate) struct Lamp {
    strip: Strip,
    /// Both ends in the car's frame.
    ends: [Vec3; 2],
}

/// The lowest surface of the body over a grid of places below it.
struct Underside {
    from: Vec2,
    size: [usize; 2],
    low: Vec<f32>,
}

impl Underside {
    fn of(model: &CarModel, center: Vec2, half: Vec2) -> Self {
        let size = [half.x, half.y].map(|h| (2.0 * h / CELL).ceil() as usize + 1);
        let mut map = Self { from: center - half, size, low: vec![f32::INFINITY; size[0] * size[1]] };
        for placed in &model.placements {
            if placed.corner.is_some() || is_corner_overlay(placed.slot) || placed.slot == slot::DRIVER {
                continue;
            }
            let Some(solid) = model.solids.get(&placed.solid) else { continue };
            let points: Vec<Vec3> =
                solid.vertices.iter().map(|v| placed.transform.transform_point3(v.position.into())).collect();
            for group in &solid.groups {
                let first = group.first_index as usize;
                let Some(indices) = solid.indices.get(first..first + group.num_indices as usize) else { continue };
                for corner in indices.as_chunks::<3>().0 {
                    let at = |i: u16| points.get(group.base_vertex as usize + usize::from(i)).copied();
                    if let (Some(a), Some(b), Some(c)) = (at(corner[0]), at(corner[1]), at(corner[2])) {
                        map.cover([a, b, c]);
                    }
                }
            }
        }
        map
    }

    fn cell(&self, at: Vec2) -> Option<usize> {
        let [x, y] = ((at - self.from) / CELL).round().to_array();
        let inside = x >= 0.0 && y >= 0.0 && x < self.size[0] as f32 && y < self.size[1] as f32;
        inside.then(|| y as usize * self.size[0] + x as usize)
    }

    fn mark(&mut self, p: Vec3) {
        if let Some(cell) = self.cell(p.truncate()) {
            self.low[cell] = self.low[cell].min(p.z);
        }
    }

    fn cover(&mut self, [a, b, c]: [Vec3; 3]) {
        // The edges first: a panel seen edge-on covers no cell's middle.
        for (from, to) in [(a, b), (b, c), (c, a)] {
            let steps = ((to - from).truncate().length() / CELL).ceil().clamp(1.0, 400.0) as usize;
            (0..=steps).for_each(|i| self.mark(from.lerp(to, i as f32 / steps as f32)));
        }
        let (u, v) = ((b - a).truncate(), (c - a).truncate());
        let area = u.perp_dot(v);
        if area.abs() < 1e-7 {
            return;
        }
        let end = Vec2::new(self.size[0] as f32 - 1.0, self.size[1] as f32 - 1.0);
        let grid = |p: Vec2| ((p - self.from) / CELL).clamp(Vec2::ZERO, end);
        let low = grid(a.min(b).min(c).truncate()).floor();
        let high = grid(a.max(b).max(c).truncate()).ceil();
        for y in low.y as usize..=high.y as usize {
            for x in low.x as usize..=high.x as usize {
                let p = self.from + Vec2::new(x as f32, y as f32) * CELL - a.truncate();
                let (s, t) = (p.perp_dot(v) / area, u.perp_dot(p) / area);
                if s >= 0.0 && t >= 0.0 && s + t <= 1.0 {
                    let cell = &mut self.low[y * self.size[0] + x];
                    *cell = cell.min(a.z + s * (b.z - a.z) + t * (c.z - a.z));
                }
            }
        }
    }

    /// The lowest surface along a line with room around it; `None` where the line leaves the body.
    fn along(&self, a: Vec2, b: Vec2) -> Option<f32> {
        let side = (b - a).perp().normalize_or_zero() * CELL;
        let steps = ((b - a).length() / CELL).ceil() as usize;
        let mut low = f32::INFINITY;
        for i in 0..=steps {
            let at = a.lerp(b, i as f32 / steps as f32);
            for p in [at - side, at, at + side] {
                let z = self.low[self.cell(p)?];
                if !z.is_finite() {
                    return None;
                }
                low = low.min(z);
            }
        }
        Some(low)
    }

    /// The bottom edge that hides the line from outside: the usual lowest surface between it and the body's outline.
    fn edge(&self, a: Vec2, b: Vec2, out: Vec2) -> f32 {
        let mut lows: Vec<f32> = (0..=24)
            .map(|i| {
                let at = a.lerp(b, i as f32 / 24.0);
                (0..=(out.length() / CELL) as usize)
                    .filter_map(|j| self.cell(at + out.normalize_or_zero() * (j as f32 * CELL)))
                    .map(|cell| self.low[cell])
                    .fold(f32::INFINITY, f32::min)
            })
            .collect();
        lows.sort_by(f32::total_cmp);
        lows[lows.len() / 2]
    }
}

/// Places the lamps: as high behind the bottom edge as the underside allows, clear of the wheels and the exhaust.
pub(crate) fn fit(model: &CarModel) -> Vec<Lamp> {
    let Some(mount) = Mount::body(model, glam::Mat4::IDENTITY) else { return Vec::new() };
    let center = mount.center.truncate();
    let half = Vec2::from_array(mount.half);
    let map = Underside::of(model, center, half + Vec2::splat(0.1));
    let [front, rear] = mount.wheels;
    let tire = mount.wheel_radius;
    // One candidate: a line, the way out of the car from it, and what its place is worth in metres of height.
    let place = |a: Vec2, b: Vec2, out: Vec2, worth: f32| {
        let (a, b) = (center + a, center + b);
        let edge = map.edge(a, b, out);
        let height = (map.along(a, b)? - RADIUS - 0.006).min(edge + 0.05);
        // Below an overhang nothing hides the lamp from behind: go further in, to where the bottom edge does.
        let bare = (edge - height + 0.01).max(0.0);
        height.is_finite().then(|| (0.3 * height + worth - 4.0 * bare, [a.extend(height), b.extend(height)]))
    };
    let best = |list: Vec<(f32, [Vec3; 2])>| list.into_iter().max_by(|a, b| a.0.total_cmp(&b.0)).map(|(_, ends)| ends);
    let mut lamps = Vec::new();
    // Both sides hang alike, where the more crowded side has room.
    let (from, to) = (rear[0] + tire + 0.12, front[0] - tire - 0.12);
    let choices = (0..14).filter_map(|i| {
        let inset = 0.10 + 0.025 * i as f32;
        let y = half.y - inset;
        let at = |side: f32| {
            let y = side * y;
            place(Vec2::new(from, y), Vec2::new(to, y), Vec2::Y * side * inset, -0.30 * inset)
        };
        let (left, right) = (at(1.0)?, at(-1.0)?);
        let height = left.1[0].z.min(right.1[0].z);
        Some((left.0.min(right.0), left.1.map(|end| end.with_z(height))))
    });
    if let Some(ends) = best(choices.collect()) {
        let across = ends.map(|end| end.with_y(2.0 * center.y - end.y));
        lamps.extend([ends, across].map(|ends| Lamp { strip: Strip::Sides, ends }));
    }
    let floor = lamps.first().map_or(f32::INFINITY, |lamp: &Lamp| lamp.ends[0].z);
    for (strip, side, wheel) in [(Strip::Front, 1.0, front), (Strip::Rear, -1.0, [-rear[0], rear[1]])] {
        let mut choices = Vec::new();
        for i in 0..24 {
            let inset = 0.12 + 0.025 * i as f32;
            for length in [0.72, 0.60, 0.48, 0.36] {
                let (x, y) = (half.x - inset, half.y * length);
                // Beside a wheel only the space between the tires is free.
                if x < wheel[0] + tire + 0.06 && y > wheel[1].abs() - 0.36 {
                    continue;
                }
                let out = Vec2::X * side * inset;
                let line = place(Vec2::new(side * x, -y), Vec2::new(side * x, y), out, 0.08 * length - 0.30 * inset);
                // On the flat floor, not up in the bumper's arch between the exhausts.
                choices.extend(line.map(|(worth, ends)| (worth - 2.0 * (ends[0].z - floor - 0.05).max(0.0), ends)));
            }
        }
        lamps.extend(best(choices).map(|ends| Lamp { strip, ends }));
    }
    lamps
}

impl Catalog {
    /// Draws the lit lamps into `layer` for a camera that looks at the underside. From above the body hides them.
    pub fn draw_lamps(&self, shine: &Shine, lamps: &[Lamp], mount: &Mount, camera: Vec3, layer: &mut EffectLayer) {
        let eye = mount.transform.inverse().transform_point3(camera);
        for lamp in lamps {
            let gain = shine.gain(lamp.strip);
            let [a, b] = lamp.ends;
            let middle = 0.5 * (a + b);
            let below = (middle.z - eye.z) / eye.distance(middle).max(0.01);
            let shown = ((below + 0.01) / 0.05).clamp(0.0, 1.0);
            if gain <= 0.0 || shown <= 0.0 {
                continue;
            }
            let brush = Brush { mount, eye, shown };
            let color = |at: Vec3| shine.lamp(lamp.strip, (at - mount.center).truncate(), mount);
            match shine.look {
                Look::Tube => brush.tube([a, b], color, layer),
                Look::Led => brush.led([a, b], color, layer),
            }
        }
    }
}

struct Brush<'a> {
    mount: &'a Mount,
    eye: Vec3,
    shown: f32,
}

impl Brush<'_> {
    /// A flat band from `a` to `b` that turns its face to the eye, or down when `flat`.
    fn band(
        &self,
        out: &mut Vec<EffectVertex>,
        [a, b]: [Vec3; 2],
        half: f32,
        flat: bool,
        shade: impl Fn(Vec3) -> ([u8; 4], f32),
        solid: bool,
    ) {
        let axis = (b - a).normalize_or_zero();
        let toward = if flat { Vec3::NEG_Z } else { self.eye - 0.5 * (a + b) };
        let side = axis.cross(toward).normalize_or_zero() * half;
        let corner = |at: Vec3, u: f32, v: f32| {
            let (color, brightness) = shade(at);
            let u_drawn = if solid { SOLID } else { u };
            EffectVertex {
                position: self.mount.transform.transform_point3(at + side * (2.0 * u - 1.0)).to_array(),
                color,
                uv: [u_drawn, v],
                detail: if solid { [0.0; 2] } else { [brightness, -1.0] },
            }
        };
        let [p, q, r, s] = [corner(a, 0.0, 0.0), corner(a, 1.0, 0.0), corner(b, 1.0, 1.0), corner(b, 0.0, 1.0)];
        out.extend([p, q, r, p, r, s]);
    }

    fn housing(&self, layer: &mut EffectLayer, line: [Vec3; 2], half: f32, flat: bool) {
        let color = [HOUSING[0], HOUSING[1], HOUSING[2], (255.0 * self.shown) as u8];
        self.band(&mut layer.surfaces, line, half, flat, |_| (color, 0.0), true);
    }

    /// Glass between two end caps, held by clamps, with the white-hot gas as a line inside it.
    fn tube(&self, [a, b]: [Vec3; 2], color: impl Fn(Vec3) -> Vec3, layer: &mut EffectLayer) {
        let length = a.distance(b);
        let axis = (b - a) / length.max(0.01);
        let at = |x: f32| a + axis * x;
        let (cap, clamp) = (0.055, 0.012);
        let spans = (length / 0.55).round().max(1.0) as usize;
        let step = (length - 2.0 * cap) / spans as f32;
        for x in [0.0, length - cap] {
            self.housing(layer, [at(x), at(x + cap)], RADIUS * 1.35, false);
        }
        for span in 0..spans {
            let from = cap + step * span as f32 + if span == 0 { 0.0 } else { clamp };
            let to = cap + step * (span + 1) as f32 - if span + 1 == spans { 0.0 } else { clamp };
            // Short pieces, so that a moving light shows along the tube.
            for piece in 0..4 {
                let x = |i: usize| from + (to - from) * i as f32 / 4.0;
                let line = [at(x(piece)), at(x(piece + 1))];
                let glass = |p: Vec3| {
                    let lit = color(p) * 0.75 + Vec3::splat(0.03);
                    (bytes(lit.min(Vec3::ONE), self.shown), 0.0)
                };
                self.band(&mut layer.surfaces, line, RADIUS, false, glass, true);
                let gas = |p: Vec3| {
                    let lit = color(p);
                    let peak = lit.max_element().max(0.001);
                    (bytes((lit / peak).lerp(Vec3::ONE, 0.45), self.shown), 2.6 * peak)
                };
                self.band(&mut layer.streaks, line, RADIUS * 5.0, false, gas, false);
            }
            if span > 0 {
                let x = cap + step * span as f32;
                self.housing(layer, [at(x - clamp), at(x + clamp)], RADIUS * 1.5, false);
            }
        }
    }

    /// A flat strip with a row of separate diodes.
    fn led(&self, [a, b]: [Vec3; 2], color: impl Fn(Vec3) -> Vec3, layer: &mut EffectLayer) {
        self.housing(layer, [a, b], RADIUS * 0.9, true);
        let count = (a.distance(b) / 0.055).max(2.0) as usize;
        for i in 0..count {
            let at = a.lerp(b, (i as f32 + 0.5) / count as f32) - Vec3::Z * 0.003;
            let lit = color(at);
            let peak = lit.max_element().max(0.001);
            for (half, white, brightness) in [(0.011, 0.7, 4.5), (0.045, 0.1, 1.1)] {
                let toward = (self.eye - at).normalize_or_zero();
                let u = toward.any_orthonormal_vector() * half;
                let v = toward.cross(u);
                let tint = bytes((lit / peak).lerp(Vec3::ONE, white), self.shown);
                let corner = |x: f32, y: f32| EffectVertex {
                    position: self.mount.transform.transform_point3(at + u * x + v * y).to_array(),
                    color: tint,
                    uv: [0.5 + 0.5 * x, 0.5 + 0.5 * y],
                    detail: [brightness * peak, 0.0],
                };
                let [p, q, r, s] = [corner(-1.0, -1.0), corner(1.0, -1.0), corner(1.0, 1.0), corner(-1.0, 1.0)];
                layer.glows.extend([p, q, r, p, r, s]);
            }
        }
    }
}

fn bytes(color: Vec3, alpha: f32) -> [u8; 4] {
    let [r, g, b] = (color.clamp(Vec3::ZERO, Vec3::ONE) * 255.0).to_array().map(|c| c.round() as u8);
    [r, g, b, (alpha * 255.0) as u8]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    #[ignore = "requires installed car assemblies"]
    fn light_kit_lamps_fit_below_every_kind_of_body_and_clear_of_the_wheels() {
        use nfsmw_data::car::{
            LoadOptions,
            customization::{Catalog, Category, Selection},
            load_customized_driving,
        };
        let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
        let options = LoadOptions { lod: 'A', all_parts: false, preset: None };
        for name in ["SUPRA", "PUNTO", "CAMARO", "IMPREZAWRX", "RX7", "GALLARDO", "LANCEREVO8", "GTI"] {
            let catalog = Catalog::load(&dir, name).unwrap();
            let kits = &catalog.choices[Category::Body as usize];
            for kit in [None, kits.first().map(|k| k.hash), kits.last().map(|k| k.hash)] {
                let mut parts = Selection::default();
                parts.parts[Category::Body as usize] = kit;
                let model = load_customized_driving(&dir, name, &options, &parts).unwrap();
                let mount = Mount::body(&model, glam::Mat4::IDENTITY).unwrap();
                let lamps = fit(&model);
                for l in &lamps {
                    println!("{name} {kit:x?} half {:.2?} {:?} {:.3?}", mount.half, l.strip, l.ends[1]);
                }
                for strip in [Strip::Sides, Strip::Front, Strip::Rear] {
                    assert!(lamps.iter().any(|l| l.strip == strip), "{name} {kit:x?}: no {strip:?} lamp");
                }
                for end in lamps.iter().flat_map(|l| l.ends) {
                    let at = end - mount.center;
                    assert!(at.x.abs() < mount.half[0] && at.y.abs() < mount.half[1], "{name} pokes out: {at}");
                    // Clear of the road even below the lowest skirts, and near the body's bottom edge.
                    assert!(end.z + model.floor_height > 0.02, "{name} {kit:x?} scrapes: {end}");
                    assert!((-0.08..0.30).contains(&at.z), "{name} {kit:x?} floats: {at}");
                }
            }
        }
    }
}
