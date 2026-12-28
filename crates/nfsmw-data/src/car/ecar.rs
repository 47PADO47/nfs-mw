//! Wheel placement inputs from the car's `ecar` gameplay record
//! (docs/specs/car-assembly.md §3, docs/formats/cardata.md "AttribSys ecar").

use blackbox_attrib::{CollectionRef, Database};

/// Everything §3 reads from `ecar`. Wheel order: front left, front right, rear right, rear left.
#[derive(Debug, Clone, PartialEq)]
pub struct WheelSetup {
    /// x, y, z of each wheel centre (car space, metres) and the tyre radius.
    pub tire_offsets: [[f32; 4]; 4],
    /// Front-end suspension compression added to z: front, rear.
    pub fe_compressions: [f32; 2],
    /// Wanted tyre width per wheel.
    pub skid_width: [f32; 4],
    /// Width multiplier per body kit: x front, y rear.
    pub skid_width_kit_scale: Vec<[f32; 2]>,
    /// Extra track per body kit, millimetres: front, rear.
    pub kit_wheel_offset: [Vec<f32>; 2],
    /// Camber amount: front, rear (degrees = amount × 7).
    pub camber: [f32; 2],
    /// Negative: mirror the left wheels instead of rotating them (directional rims).
    pub spoke_count: i32,
    /// `Some` for a bike: it has two wheels, not four. Wheel 0 is the front wheel and wheel 2 the rear wheel, both on the
    /// car's centre line (`tire_offsets` has y = 0 for them); wheels 1 and 3 repeat them and are never drawn.
    pub bike: Option<BikeMount>,
    /// How fast the drawn front wheels turn towards the physical steering angle, degrees per second (`SteerSpeed`).
    /// `None` when the record has none: the drawn angle then follows the physical one at once.
    pub steer_speed: Option<f32>,
    /// The largest drawn front-wheel steering angle, degrees (`MaxTireSteer`); `None` leaves it unlimited.
    pub max_tire_steer: Option<f32>,
}

/// How the front wheel of a bike hangs on the frame (`docs/specs/vehicle-two-wheel-integration.md`).
#[derive(Debug, Clone, Copy, PartialEq)]
pub struct BikeMount {
    /// The steering-head angle from the vertical, rad, the top leaning back. The fork's compression moves the front hub up
    /// this axis and steering turns the wheel about it.
    pub rake: f32,
    /// Horizontal distance from the point where the steering axis meets the ground to the contact patch, m.
    pub trail: f32,
}

impl WheelSetup {
    /// The setup of the car `car`: a mod car's from its own stats (a bike's from its two-wheel data), any other car's from
    /// its `ecar` record.
    pub fn for_car(db: &Database, car: &blackbox_carparts::CarTypeInfo) -> Option<Self> {
        let layout = super::mods::wheel_layout::of(&car.type_name);
        if let Some(bike) = super::mods::bike::of(&car.type_name) {
            return Some(super::mods::bike::wheel_setup(&bike, layout.as_ref()));
        }
        match super::mods::stats(&car.type_name) {
            Some(stats) => Some(Self::from_layout(stats, layout.as_ref())),
            None => match super::mods::handling(&car.type_name) {
                Some(like) => Self::like(db, like, layout.as_ref()),
                None => Self::read(db, &car.base_model_name),
            },
        }
    }

    /// The setup of a mod car: where its model has its tyres when the car says so, else what its stats make of them.
    pub fn from_layout(stats: &super::mods::CarStats, layout: Option<&super::mods::wheel_layout::WheelLayout>) -> Self {
        let Some(layout) = layout else { return Self::from_stats(stats) };
        let tyre = |tyre: &super::mods::wheel_layout::Tyre, side: f32| [tyre.x, side * tyre.face, tyre.z, tyre.radius];
        let (front, rear) = (&layout.front, &layout.rear);
        Self {
            tire_offsets: [tyre(front, 1.0), tyre(front, -1.0), tyre(rear, -1.0), tyre(rear, 1.0)],
            skid_width: [front.width, front.width, rear.width, rear.width],
            ..Self::from_stats(stats)
        }
    }

    /// The setup of a mod car that drives like the installed car `like`: that car's, with each tyre where the mod's own model
    /// has it when the car says so. The body kits that move the installed car's wheels are not the mod car's.
    fn like(db: &Database, like: &str, layout: Option<&super::mods::wheel_layout::WheelLayout>) -> Option<Self> {
        let mut setup = Self::read(db, like)?;
        if let Some(layout) = layout {
            let own = Self::from_layout(&Default::default(), Some(layout));
            setup.tire_offsets = own.tire_offsets;
            setup.skid_width = own.skid_width;
            // The layout gives the hubs' height itself, not one below the raised front-end body.
            setup.fe_compressions = own.fe_compressions;
        }
        // The wheel solid is the mod's own, turned round for the left side like every mod car's.
        setup.spoke_count = 0;
        setup.skid_width_kit_scale.clear();
        setup.kit_wheel_offset = [Vec::new(), Vec::new()];
        Some(setup)
    }

    /// The setup of a car with its own stats: the hubs sit at plus and minus half the wheelbase (the model is centred on
    /// its wheelbase), a tyre's centre as high as its radius, and the wheel's outer face half a tyre width beyond the
    /// hub. No body kit moves them, and the wheels have no camber.
    pub fn from_stats(stats: &super::mods::CarStats) -> Self {
        let half = stats.wheelbase_m / 2.0;
        let hub = |axle: usize, x: f32, side: f32| {
            [
                x,
                side * (stats.track_m[axle] + stats.tire_width_m[axle]) / 2.0,
                stats.tire_radius_m[axle],
                stats.tire_radius_m[axle],
            ]
        };
        Self {
            tire_offsets: [hub(0, half, 1.0), hub(0, half, -1.0), hub(1, -half, -1.0), hub(1, -half, 1.0)],
            fe_compressions: [0.0; 2],
            skid_width: [stats.tire_width_m[0], stats.tire_width_m[0], stats.tire_width_m[1], stats.tire_width_m[1]],
            skid_width_kit_scale: Vec::new(),
            kit_wheel_offset: [Vec::new(), Vec::new()],
            camber: [0.0; 2],
            spoke_count: 0,
            bike: None,
            steer_speed: None,
            max_tire_steer: None,
        }
    }

    /// The setup of the car whose base model name is `base_model_name` (e.g. `BMWM3GTR`).
    pub fn read(db: &Database, base_model_name: &str) -> Option<Self> {
        let car = db.collection("ecar", &base_model_name.to_ascii_lowercase())?;
        let f = |field: &str, i: usize| car.get_at(field, i).and_then(|v| v.as_f32()).unwrap_or(0.0);
        Some(Self {
            tire_offsets: std::array::from_fn(|i| {
                car.get_at("TireOffsets", i).and_then(|v| v.as_vector4()).unwrap_or_default()
            }),
            fe_compressions: [f("FECompressions", 0), f("FECompressions", 1)],
            skid_width: std::array::from_fn(|i| f("TireSkidWidth", i)),
            skid_width_kit_scale: items(&car, "TireSkidWidthKitScale", |v| v.as_vector2()),
            kit_wheel_offset: [
                items(&car, "KitWheelOffsetFront", |v| v.as_i64().map(|n| n as f32)),
                items(&car, "KitWheelOffsetRear", |v| v.as_i64().map(|n| n as f32)),
            ],
            camber: [f("CamberFront", 0), f("CamberRear", 0)],
            spoke_count: car.get_i32("WheelSpokeCount").unwrap_or(0),
            bike: None,
            steer_speed: car.get_f32("SteerSpeed").filter(|v| v.is_finite() && *v > 0.0),
            max_tire_steer: car.get_f32("MaxTireSteer").filter(|v| v.is_finite() && *v > 0.0),
        })
    }

    /// Width scale of body kit `kit` for wheel `i`.
    pub fn kit_scale(&self, kit: usize, i: usize) -> f32 {
        self.skid_width_kit_scale.get(kit).map_or(1.0, |s| if is_front(i) { s[0] } else { s[1] })
    }

    /// Extra track of body kit `kit` for wheel `i`, metres.
    pub fn kit_offset(&self, kit: usize, i: usize) -> f32 {
        self.kit_wheel_offset[usize::from(!is_front(i))].get(kit).copied().unwrap_or(0.0) * 0.001
    }
}

pub fn is_front(wheel: usize) -> bool {
    wheel < 2
}

fn items<T>(car: &CollectionRef<'_>, field: &str, f: impl Fn(&blackbox_attrib::Value) -> Option<T>) -> Vec<T> {
    let Some(value) = car.get(field) else { return Vec::new() };
    match value.as_array() {
        Some(items) => items.iter().map_while(&f).collect(),
        None => f(value).into_iter().collect(),
    }
}
