//! Rain on the player's car: how much of it arrives, and the light it shows in.
use blackbox_gfx::{EffectVertex, SurfaceWater};
use glam::{Mat4, Vec3};

use super::super::WorldScene;
use super::super::vehicle_effects::body_rain::{BodyRain, RainOnCar};
use super::rain::lamp_light;
use crate::audio::environment_context::EnvironmentMap;
use crate::scenes::world::space;

/// The drops still on a car just after the rain.
const FRESH_DROPS: f32 = 0.75;

/// The light on water in the air around a car.
pub(super) struct WaterLight<'a> {
    pub ambient: Vec3,
    /// The colour of the air at the horizon.
    pub haze: Vec3,
    /// 0 by day, 1 at night.
    pub night: f32,
    pub lamps: &'a [super::super::local_lights::StreetGlow],
}

impl WaterLight<'_> {
    /// `haze` is the colour of the air at the horizon.
    pub fn new(haze: [f32; 3], night: f32, lamps: &[super::super::local_lights::StreetGlow]) -> WaterLight<'_> {
        let haze = Vec3::from_array(haze);
        let grey = Vec3::splat(haze.element_sum() / 3.0);
        // Broken water scatters the whole sky and stands out white, also against light paint and a grey day.
        let day = haze.lerp(grey, 0.7) * 0.35 + Vec3::splat(0.66);
        WaterLight { ambient: day.lerp(Vec3::new(0.30, 0.34, 0.42), night), haze, night, lamps }
    }

    /// The light in the air away from any lamp.
    pub fn air(&self) -> Vec3 {
        self.ambient * (1.0 - 0.6 * self.night)
    }

    fn at(&self, local: Vec3, world: Vec3, braking: bool) -> Vec3 {
        if self.night <= 0.0 {
            return self.ambient;
        }
        // Behind the rear lamps the spray glows red; they sit at the sides.
        let beside = ((local.y.abs() - 0.15) / 0.5).clamp(0.0, 1.0);
        let rear = ((-1.7 - local.x) / 0.8).clamp(0.0, 1.0) * beside * if braking { 0.50 } else { 0.16 };
        let red = Vec3::new(1.0, 0.10, 0.06) * rear;
        self.ambient + (lamp_light(world, self.lamps) * 0.7 + red) * self.night
    }

    pub fn draw(&self, rain: &BodyRain, car: Mat4, braking: bool, camera: Vec3, out: &mut Vec<EffectVertex>) {
        rain.draw(car, camera, |local, world| self.at(local, world, braking), out);
    }
}

fn open_sky(map: Option<&EnvironmentMap>, at: Vec3) -> f32 {
    let Some(map) = map else {
        return 1.0;
    };
    let over = map.at(Vec3::from_array(space::to_physics(at)));
    f32::from(u8::from(!(over.tunnel || over.overpass || over.garage || over.dynamic)))
}

impl WorldScene {
    /// The water on the road and on the cars. Every car near the camera shares what falls on the player's.
    pub(in crate::scenes::world) fn surface_water(&self) -> SurfaceWater {
        let road = self.wet_road.water();
        if !self.tuning.weather.car_rain {
            // Without rain that lands on them, cars are as wet as the road.
            return SurfaceWater { car_wet: road.dampness, ..road };
        }
        match self.players.lead() {
            Some(drive) => {
                let water = drive.vehicle_effects.body_rain.water();
                SurfaceWater {
                    car_rain: water.rain,
                    car_wet: water.wet.max(self.wet_road.held()),
                    car_flow: water.flow,
                    ..road
                }
            }
            None => SurfaceWater { car_rain: self.rain.visible_intensity(), car_wet: road.dampness, ..road },
        }
    }

    pub(in crate::scenes::world) fn step_body_rain(&mut self, enhanced: bool, dt: f32) {
        let rain = self.rain.visible_intensity();
        let kept = FRESH_DROPS * self.wet_road.fresh;
        let Some(drive) = self.players.lead_mut() else {
            return;
        };
        if !enhanced || !self.tuning.weather.car_rain {
            drive.vehicle_effects.body_rain.clear();
            return;
        }
        let car = drive.render_pose().transform();
        let map = self.audio_environment.as_ref();
        // The rain itself stops at the same authored zones.
        let open = [-1.6, 0.0, 1.6].map(|x| open_sky(map, car.transform_point3(Vec3::new(x, 0.0, 1.0))));
        let on = RainOnCar { rain, kept, speed: drive.speed(), open };
        drive.step_body_rain(on, dt);
    }
}
