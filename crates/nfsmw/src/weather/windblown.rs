//! Leaves and scraps of paper that a strong wind chases over the ground around the camera (`docs/weather-modes.md`). They
//! lie still between gusts, and a gust that comes over lifts and rolls them along.
use glam::{Quat, Vec3};

/// Most of them at once, in the strongest wind.
const MOST: usize = 620;
/// How far around the point ahead of the camera they are, and how far ahead that point is for each metre a second, metres.
const REACH: f32 = 34.0;
const AHEAD: f32 = 0.35;
const FURTHEST_AHEAD: f32 = 20.0;
/// New ones and looks at the ground below old ones in a step: each costs a ground query.
const PER_STEP: usize = 16;
/// How high above the point's height the ground is looked for, and how far below, metres.
const LOOK: [f32; 2] = [4.0, 9.0];
/// The size of a gust, metres.
const GUST: f32 = 26.0;
/// A leaf that lies on the ground is this far above it, metres.
const LIFT: f32 = 0.025;
/// How fast a leaf falls in still air, metres a second.
const FALL: f32 = 1.3;
/// Seconds in which one comes into sight.
const APPEAR: f32 = 0.35;
/// The share that is paper.
const PAPER: f32 = 0.04;
/// The share that comes in through the air, off the trees, and how high above the ground at most, metres.
const ALOFT: f32 = 0.4;
const HIGHEST: f32 = 6.5;

#[derive(Clone, Copy, Debug)]
pub struct Scrap {
    pub at: Vec3,
    pub turn: Quat,
    /// Half its length, metres.
    pub size: f32,
    /// 0 to 1, its own for as long as it lives.
    pub own: f32,
    pub paper: bool,
    velocity: Vec3,
    axis: Vec3,
    ground: f32,
    age: f32,
}

impl Scrap {
    pub fn opacity(&self) -> f32 {
        (self.age / APPEAR).min(1.0)
    }

    fn lies(&self) -> bool {
        self.at.z <= self.ground + LIFT + 0.01
    }
}

#[derive(Clone, Debug)]
pub struct Windblown {
    scraps: Vec<Scrap>,
    /// How far the gusts have come, metres.
    blown: Vec3,
    /// The scrap whose ground is looked at next.
    next: usize,
    random: u32,
}

impl Default for Windblown {
    fn default() -> Self {
        Self { scraps: Vec::new(), blown: Vec3::ZERO, next: 0, random: 0x2f6e_2b1d }
    }
}

/// A smooth field of hills and hollows, from 0 to 1.
fn field(x: f32, y: f32) -> f32 {
    let hash = |x: f32, y: f32| {
        let mut n = (x as i32).wrapping_mul(374_761_393) ^ (y as i32).wrapping_mul(668_265_263);
        n = (n ^ (n >> 13)).wrapping_mul(1_274_126_177);
        ((n ^ (n >> 16)) & 0xffff) as f32 / 65535.0
    };
    let (cx, cy) = (x.floor(), y.floor());
    let ease = |t: f32| t * t * (3.0 - 2.0 * t);
    let (tx, ty) = (ease(x - cx), ease(y - cy));
    let low = hash(cx, cy) + (hash(cx + 1.0, cy) - hash(cx, cy)) * tx;
    let high = hash(cx, cy + 1.0) + (hash(cx + 1.0, cy + 1.0) - hash(cx, cy + 1.0)) * tx;
    low + (high - low) * ty
}

impl Windblown {
    pub fn scraps(&self) -> &[Scrap] {
        &self.scraps
    }

    pub fn clear(&mut self) {
        self.scraps.clear();
    }

    /// How hard the gust at `at` blows, 0 to 1. Gusts come over with the wind.
    fn gust(&self, at: Vec3) -> f32 {
        let from = (at - self.blown) / GUST;
        ((field(from.x, from.y) - 0.38) / 0.4).clamp(0.0, 1.0)
    }

    fn random(&mut self) -> f32 {
        self.random ^= self.random << 13;
        self.random ^= self.random >> 17;
        self.random ^= self.random << 5;
        (self.random >> 8) as f32 / (1u32 << 24) as f32
    }

    /// `amount` of leaves about, 0 to 1. `wind` in metres a second. `moving` is the camera's velocity. `ground` gives the height
    /// below a place in the open, from one height down to another, and nothing under cover.
    pub fn step(
        &mut self,
        dt: f32,
        (amount, wind): (f32, Vec3),
        (camera, moving): (Vec3, Vec3),
        ground: impl Fn(f32, f32, f32, f32) -> Option<f32>,
    ) {
        if !dt.is_finite() || dt <= 0.0 || !camera.is_finite() {
            return;
        }
        let dt = dt.min(0.1);
        self.blown += wind * dt;
        let ahead = (moving.with_z(0.0) * AHEAD).clamp_length_max(FURTHEST_AHEAD);
        let centre = camera + ahead;
        let near = |at: Vec3| (at - centre).truncate().length() < REACH && (at.z - camera.z).abs() < 14.0;
        self.scraps.retain(|scrap| near(scrap.at));
        let wanted = (MOST as f32 * amount.clamp(0.0, 1.0)) as usize;
        self.scraps.truncate(wanted.max(self.scraps.len().saturating_sub(2)));
        for _ in 0..PER_STEP.min(wanted.saturating_sub(self.scraps.len())) {
            self.add(wind, centre, camera.z, &ground);
        }
        for _ in 0..PER_STEP.min(self.scraps.len()) {
            self.next = (self.next + 1) % self.scraps.len();
            let scrap = &mut self.scraps[self.next];
            // A step up is a kerb it goes over, a wall it does not climb.
            if let Some(z) = ground(scrap.at.x, scrap.at.y, scrap.at.z + 0.6, scrap.at.z - LOOK[1]) {
                scrap.ground = z;
            }
        }
        for i in 0..self.scraps.len() {
            let gust = self.gust(self.scraps[i].at);
            let chance = self.random();
            blow(&mut self.scraps[i], dt, wind, gust, chance);
        }
    }

    fn add(&mut self, wind: Vec3, centre: Vec3, height: f32, ground: &impl Fn(f32, f32, f32, f32) -> Option<f32>) {
        let (angle, far) = (self.random() * std::f32::consts::TAU, self.random().sqrt() * REACH);
        let (x, y) = (centre.x + angle.cos() * far, centre.y + angle.sin() * far);
        let Some(z) = ground(x, y, height + LOOK[0], height - LOOK[1]) else { return };
        let (own, size, spin) = (self.random(), self.random(), self.random() * std::f32::consts::TAU);
        let paper = self.random() < PAPER;
        let aloft = self.random() < ALOFT && !paper;
        let up = if aloft { 0.5 + (HIGHEST - 0.5) * self.random() } else { 0.0 };
        self.scraps.push(Scrap {
            at: Vec3::new(x, y, z + LIFT + up),
            turn: Quat::from_rotation_z(spin),
            size: if paper { 0.10 + 0.05 * size } else { 0.06 + 0.07 * size },
            own,
            paper,
            velocity: if aloft { wind * 0.6 } else { Vec3::ZERO },
            axis: Vec3::new(spin.cos(), spin.sin(), 0.3),
            ground: z,
            age: 0.0,
        });
    }
}

fn blow(scrap: &mut Scrap, dt: f32, wind: Vec3, gust: f32, chance: f32) {
    scrap.age += dt;
    // Each has its own hold on the air: they do not go along in step.
    let catch = 0.55 + 0.5 * (scrap.own * 7.13).fract();
    let speed = wind.length();
    if scrap.lies() {
        let pull = wind * (catch * 0.55 * ((gust - 0.15) / 0.85).max(0.0));
        scrap.velocity += (pull - scrap.velocity) * (1.0 - (-5.0 * dt).exp());
        scrap.velocity.z = 0.0;
        // A hop: more often and higher the harder it blows.
        if chance < gust * gust * 3.2 * dt {
            scrap.velocity.z = (0.10 + 0.16 * (scrap.own * 3.7).fract()) * speed * (0.5 + 0.5 * gust);
            scrap.at.z += 0.02;
        }
    } else {
        let to = wind * catch * (0.35 + 0.75 * gust);
        let ease = 1.0 - (-2.2 * dt).exp();
        scrap.velocity.x += (to.x - scrap.velocity.x) * ease;
        scrap.velocity.y += (to.y - scrap.velocity.y) * ease;
        // It flutters down, now and then held up.
        let hold = (scrap.age * (2.0 + 3.0 * scrap.own) + scrap.own * 40.0).sin() * (0.5 + 0.9 * gust);
        scrap.velocity.z += (hold - FALL - scrap.velocity.z) * ease;
    }
    scrap.at += scrap.velocity * dt;
    let floor = scrap.ground + LIFT;
    let level = scrap.velocity.with_z(0.0).length();
    if scrap.at.z <= floor {
        // On its way it rolls over its edge; at rest it lies flat.
        scrap.at.z = floor;
        if level < 0.6 {
            let up = scrap.turn * Vec3::Z;
            let flat = Quat::from_rotation_arc(up, Vec3::Z * up.z.signum()) * scrap.turn;
            scrap.turn = scrap.turn.slerp(flat, 1.0 - (-9.0 * dt).exp()).normalize();
            return;
        }
        // Rolling, it stands on its edge now and then, and must not sink into the road.
        scrap.at.z += scrap.size * (1.0 - (scrap.turn * Vec3::Z).z.powi(2)).max(0.0).sqrt() * 0.8;
    }
    let roll = scrap.velocity.cross(Vec3::NEG_Z).normalize_or(Vec3::X);
    let axis = (roll + scrap.axis * 0.7).normalize_or(Vec3::X);
    scrap.turn = (Quat::from_axis_angle(axis, (1.5 + level * (1.1 + scrap.own)) * dt) * scrap.turn).normalize();
}

#[cfg(test)]
mod tests {
    use super::*;

    const WIND: Vec3 = Vec3::new(9.0, 0.0, 0.0);

    fn run(blown: &mut Windblown, seconds: f32, amount: f32, wind: Vec3) {
        for _ in 0..(seconds * 60.0) as usize {
            blown.step(1.0 / 60.0, (amount, wind), (Vec3::Z * 2.0, Vec3::ZERO), |_, _, _, _| Some(0.0));
        }
    }

    #[test]
    fn a_wind_fills_the_street_and_carries_leaves_along_low_over_the_ground() {
        let mut blown = Windblown::default();
        run(&mut blown, 8.0, 1.0, WIND);
        let scraps = blown.scraps();
        assert!(scraps.len() > MOST * 9 / 10, "{}", scraps.len());
        assert!(scraps.iter().all(|s| s.at.is_finite() && s.turn.is_normalized() && s.at.z > 0.0 && s.at.z < 9.0));
        let count = |of: &dyn Fn(&Scrap) -> bool| scraps.iter().filter(|s| of(s)).count();
        assert!(count(&|s| s.at.z > 0.3) > 8, "some fly: {}", count(&|s| s.at.z > 0.3));
        assert!(count(&|s| s.velocity.length() < 0.5) > 20, "some wait: {}", count(&|s| s.velocity.length() < 0.5));
        let mean = scraps.iter().map(|s| s.velocity.x).sum::<f32>() / scraps.len() as f32;
        // Between the gusts most of them lie.
        assert!(mean > 0.6 && count(&|s| s.velocity.x < -0.5) == 0, "{mean}");
    }

    #[test]
    fn without_wind_there_are_none_and_none_come_under_cover() {
        let mut blown = Windblown::default();
        run(&mut blown, 1.0, 0.0, Vec3::ZERO);
        assert!(blown.scraps().is_empty());
        for _ in 0..60 {
            blown.step(0.016, (1.0, WIND), (Vec3::ZERO, Vec3::ZERO), |_, _, _, _| None);
        }
        assert!(blown.scraps().is_empty());
        run(&mut blown, 3.0, 1.0, WIND);
        run(&mut blown, 6.0, 0.0, Vec3::ZERO);
        assert!(blown.scraps().is_empty(), "they go when the wind does");
    }

    #[test]
    fn they_keep_up_with_a_fast_camera() {
        let mut blown = Windblown::default();
        let moving = Vec3::new(0.0, 60.0, 0.0);
        for frame in 0..600 {
            let camera = moving * (frame as f32 / 60.0);
            blown.step(1.0 / 60.0, (1.0, WIND), (camera, moving), |_, _, _, _| Some(-1.5));
        }
        let ahead = blown.scraps().iter().filter(|s| s.at.y > 599.0 * 60.0 / 60.0).count();
        assert!(ahead > MOST / 2, "{ahead}");
    }
}
