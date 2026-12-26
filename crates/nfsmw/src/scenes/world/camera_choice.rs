//! Which camera a world frame is drawn from, as the camera setting picks it.

use crate::settings::CameraMode;
use crate::viewer::camera::{Camera, ChaseView, DynamicFov, Lens};

use super::drive::Drive;
use super::{View, ViewSource, WorldScene};

/// The aspect ratio of a player's view in a session: fixed, so no window size reaches the rules.
const SESSION_ASPECT: f32 = 16.0 / 9.0;

/// A player's view in a session: its car's chase camera on the physics body, at the fixed aspect and the camera's own
/// field of view, with no camera-mode setting, cut scene or field-of-view kick of this machine.
fn player_lens(drive: &Drive) -> Lens {
    let chase = drive.physics_camera();
    chase.lens_with_fov(SESSION_ASPECT, chase.fov_degrees())
}

impl WorldScene {
    /// The lens for this frame: an original view on the car, the chase camera (or its dynamic-FOV variant), or the
    /// free camera when there is no car to follow.
    pub(super) fn gameplay_lens(&self, aspect: f32) -> Lens {
        let _trace = blackbox_trace::scope("World: gameplay lens");
        if let Some(lens) = self.extra_lens(aspect) {
            return lens;
        }
        if let Some(lens) = self.garage_lens(aspect) {
            return lens;
        }
        if let Some(camera) = self.final_loss_camera() {
            return camera.lens(aspect);
        }
        if let Some(lens) = self.moment.lens(aspect) {
            return lens;
        }
        if let Some(lens) = self.moment_cams_lens(aspect) {
            return lens;
        }
        if let Some(mut lens) = self.nis.lens(aspect) {
            // Authored start cameras sit on a flat scene plane. The streamed road may slope through that plane.
            // Keep the near plane clear without selecting the deck of a bridge overhead.
            if self.nis.race_start_scene() {
                let collision = self.residency.collision();
                let at = lens.position;
                if let Some(ground) = super::space::ground_below(collision, at.x, at.y, at.z + 3.0, at.z - 20.0) {
                    let near = match lens.projection {
                        blackbox_gfx::Projection::PerspectiveInfiniteReverse { near, .. } => near,
                        _ => 0.0,
                    };
                    let lift = (ground + near - at.z).max(0.0);
                    let shift = glam::Vec3::Z * lift;
                    lens.position += shift;
                    lens.view *= glam::Mat4::from_translation(-shift);
                }
            }
            return lens;
        }
        if let Some(lens) = self.photo_lens(aspect) {
            return lens;
        }
        if let Some(lens) = self.extra_view_lens(aspect) {
            return lens;
        }
        let Some(drive) = self.players.lead().filter(|_| self.view == View::Chase) else {
            return self.camera.lens(aspect);
        };
        // A bike's bumper and hood views are the cameras mounted on it (`camera_bike.rs`), not the original ones. They give way to
        // the chase camera on the rider while he is thrown, handing over smoothly as the follower's share moves.
        if let Some(lens) = self.bike_lens(drive, aspect, true) {
            let lens = match drive.rider_followed() {
                true => lens.mix(&self.outside_lens(drive, aspect, true), drive.rider_follow()),
                false => lens,
            };
            return self.nitrous_screen.camera().apply(lens, aspect, false);
        }
        let lens = self.outside_lens(drive, aspect, true);
        // The nitrous variant's camera (`nitrous_screen.rs`): the field of view and the shake on every camera, the pull-back
        // on the chase camera only. The rules' lens below is not touched: the nudge is for the picture.
        let nudge = self.nitrous_screen.camera();
        nudge.apply(lens, aspect, crate::viewer::camera::original::index_of(self.camera_mode).is_none())
    }

    /// The lens of the cameras outside the car (the original views and the custom chase camera, which keeps clear of the world),
    /// as the bike is drawn when `presented`, else as the physics has it this tick. On a bike it is also the camera on a thrown
    /// rider, whatever the setting says: the bike's mounted cameras give way to it.
    fn outside_lens(&self, drive: &Drive, aspect: f32, presented: bool) -> Lens {
        let lens = drive
            .original_body(presented)
            .and_then(|body| self.original_camera.lens(body, aspect, presented))
            .unwrap_or_else(|| match presented {
                true => self.car_lens(drive, drive.camera(), aspect),
                false => self.car_lens(drive, drive.physics_camera(), aspect),
            });
        match crate::viewer::camera::original::index_of(self.camera_mode) {
            None => self.constrain_custom_camera(lens, aspect, presented),
            Some(_) => lens,
        }
    }

    /// The selected retained shot on the physical body, independent of render interpolation.
    pub(super) fn simulation_lens(&self, aspect: f32) -> Lens {
        let _trace = blackbox_trace::scope("World: simulation lens");
        if let Some(camera) = self.final_loss_camera() {
            return camera.lens(aspect);
        }
        if let Some(lens) = self.moment.lens(aspect) {
            return lens;
        }
        if let Some(lens) = self.moment_cams_lens(aspect) {
            return lens;
        }
        if let Some(lens) = self.nis.lens(aspect) {
            return lens;
        }
        if let Some(lens) = self.photo_lens(aspect) {
            return lens;
        }
        if let Some(lens) = self.extra_view_lens(aspect) {
            return lens;
        }
        let Some(drive) = self.players.lead().filter(|_| self.view == View::Chase) else {
            return self.camera.lens(aspect);
        };
        if let Some(lens) = self.bike_lens(drive, aspect, false) {
            return match drive.rider_followed() {
                true => lens.mix(&self.outside_lens(drive, aspect, false), drive.rider_follow()),
                false => lens,
            };
        }
        self.outside_lens(drive, aspect, false)
    }

    /// The lead's view as the gameplay rules read it (`session_rules.rs`): this machine's simulation lens in single
    /// player, the lead car's own chase camera in a session.
    pub(super) fn rules_lens(&self, aspect: f32) -> Lens {
        if self.rules.views == ViewSource::LocalCamera {
            return self.simulation_lens(aspect);
        }
        let Some(drive) = self.players.lead().filter(|_| self.view == View::Chase) else {
            return self.simulation_lens(aspect);
        };
        player_lens(drive)
    }

    /// A co-op guest's view as the gameplay rules read it: the guest's camera as this machine shows it in single player,
    /// its car's own chase camera in a session.
    pub(super) fn guest_rules_lens(&self, drive: &Drive) -> Lens {
        match self.rules.views {
            ViewSource::LocalCamera => self.car_lens(drive, drive.camera(), self.physics_aspect),
            ViewSource::PlayerCars => player_lens(drive),
        }
    }

    /// The view-projections of every other player's rules view (all but the car the police follow, as the traffic sees
    /// them); empty outside co-op and sessions.
    pub(super) fn guest_view_projs(&self) -> Vec<glam::Mat4> {
        if self.view != View::Chase {
            return Vec::new();
        }
        let primary = self.chase_primary();
        let guests = self.players.iter().filter(|guest| guest.id != primary && guest.drive.has_sim());
        guests.map(|guest| self.guest_rules_lens(&guest.drive).view_proj()).collect()
    }

    pub(super) fn change_camera_mode(&mut self, mode: CameraMode) {
        if self.camera_mode != mode {
            let old = crate::viewer::camera::original::index_of(self.camera_mode);
            let new = crate::viewer::camera::original::index_of(mode);
            if old.is_none() || new.is_none() {
                self.original_camera.reset();
                self.original_player_step = None;
            }
            if !matches!((old, new), (Some(2..=6), Some(2..=6))) {
                self.cut.arm();
            }
        }
        self.camera_mode = mode;
    }

    /// The camera of the frame for the HUD's world-space markers: the lens the world is drawn from, at the aspect of the
    /// last frame drawn. The viewport is the HUD plugin's to fill (`hud/plugin.rs`).
    ///
    /// The lens includes the camera shake. The chase camera shakes its view (`viewer/camera/chase/shake.rs`), and the
    /// original cameras bake theirs, with their noise, into the timeline's keys (`viewer/camera/original/timeline.rs`),
    /// which also take the custom shot with its shake as their input. A lens without the shake would need the timeline
    /// to keep a second, unshaken set of keys, so the HUD gets the drawn lens: its markers stay on their places in the
    /// world, and the drawing smooths what it places on the screen.
    pub(super) fn hud_camera(&self) -> Option<crate::hud::HudCamera> {
        if self.view == View::Fly {
            return None;
        }
        let lens = self.gameplay_lens(self.drawn_aspect);
        Some(crate::hud::HudCamera {
            view_proj: lens.view_proj().to_cols_array_2d(),
            viewport: [0.0, 0.0],
            bend: Default::default(),
        })
    }

    /// Raw custom intent. Speedbreaker optics belong to the real-time camera timeline.
    pub(super) fn car_lens(&self, drive: &Drive, chase: ChaseView, aspect: f32) -> Lens {
        debug_assert!(chase.selectable());
        let kick = self.traffic.as_ref().map_or(0.0, |traffic| traffic.fov_kick());
        if self.camera_mode == CameraMode::DynamicFov && self.extra.camera.speed_zoom {
            let offset = self.extra.camera.fov - 60.0;
            let intensity = self.tuning.fov_intensity;
            let mut lens =
                DynamicFov { chase: &chase, speed: drive.speed().abs(), kick: kick + offset, intensity }.lens(aspect);
            lens.fov_y_degrees = lens.fov_y_degrees.clamp(20.0, 150.0);
            lens.projection = crate::viewer::camera::projection(lens.fov_y_degrees, aspect, 0.3);
            return lens;
        }
        chase.lens_with_fov(aspect, chase.fov_degrees() + kick)
    }
}
