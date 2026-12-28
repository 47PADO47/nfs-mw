//! The per-frame focus filter handed to the renderer: the speedbreaker vignette and the high-speed radial blur, and the
//! pursuit look's grade and flash (`pursuit_look.rs`).

use blackbox_gfx::RenderBackend;

use super::{View, WorldScene};

/// Wings, bumpers and a rider reach past the body's own box, metres.
const SHARP_MARGIN: glam::Vec3 = glam::Vec3::new(0.35, 0.25, 0.6);

impl WorldScene {
    /// Says once, at init, when the renderer does not draw the high-speed radial blur.
    pub(super) fn note_radial_blur_support(renderer: &dyn RenderBackend) {
        if !renderer.capabilities().radial_blur {
            log::info!("the high-speed radial blur is not drawn by the {} renderer", renderer.capabilities().renderer);
        }
    }

    /// The screen effects of a mod's nitrous variant, added to the filter: its vignette, radial blur and grade follow the
    /// burn with the profile's fades (the camera takes the same level, `camera_choice.rs`). The radial blur is the motion
    /// blur setting's too: off draws none, and the strength scales it. Without a variant the filter is left as it is.
    fn add_nitrous_screen(&mut self, focus: &mut blackbox_gfx::FocusFilter, sim_dt: f32) {
        let screen = self.nitrous_fx.as_deref().and_then(|profile| profile.screen);
        let burning = self.players.lead().is_some_and(|drive| drive.nitrous_burning());
        let level = self.nitrous_screen.step(screen, burning, sim_dt);
        let Some(screen) = screen else { return };
        focus.vignette = focus.vignette.max(screen.vignette * level);
        focus.radial_blur = focus.radial_blur.max(self.tuning.motion_blur.radial_blur(screen.radial_blur * level));
        focus.grade = super::nitrous_screen::grade_for(&screen, level);
    }

    /// Builds this frame's focus filter and gives it to the renderer, with the pursuit look. `sim_dt` is the world's
    /// step, `real_dt` the frame's.
    pub(super) fn feed_focus(&mut self, renderer: &mut dyn RenderBackend, sim_dt: f32, real_dt: f32) {
        let slow = self.sound_speedbreaker_active || self.moment_shots.cams.slow_look();
        let mut focus = match self.scripted_camera() {
            true => self.breaker_visuals.clear(),
            false => self.breaker_visuals.update(slow, sim_dt),
        };
        let (speed, burning) = self.players.lead().map_or((0.0, false), |drive| (drive.speed(), drive.nos_burning()));
        let curve = self.breaker_visuals.speed_blur(speed, burning, sim_dt);
        focus.radial_blur = self.tuning.motion_blur.radial_blur(curve);
        self.add_nitrous_screen(&mut focus, sim_dt);
        if let Some(look) = self.pursuit_look_frame(sim_dt, real_dt) {
            renderer.set_colour_look(look.look);
            if let Some(shot) = &mut self.photo_shot {
                shot.look = look.look;
            }
        }
        // A scene's `ENISMotionBlur` 0 holds the blur off until the scene ends (`docs/specs/nis-events.md` section 2.2).
        if self.nis.is_playing() && self.nis.screen().motion_blur_off() {
            focus.radial_blur = 0.0;
        }
        if self.tuning.scene_depth_of_field && self.nis.is_playing() {
            focus.depth_of_field = self.nis.depth_of_field();
        }
        renderer.set_focus_filter(focus);
        renderer.set_motion_blur(self.motion_blur_frame(sim_dt, real_dt));
    }

    /// The velocity blur of this frame, when the player chose it. The shutter only opens while a car is driven: menus,
    /// scenes with their own cameras, the free camera and a held world stay sharp.
    fn motion_blur_frame(&self, sim_dt: f32, real_dt: f32) -> Option<blackbox_gfx::MotionBlur> {
        let modern = self.tuning.motion_blur.modern?;
        let driven = self.view == View::Chase && !self.extra.freecam && !self.garage_open && sim_dt > 0.0;
        let open = driven && !self.nis.is_playing() && !self.story_movie.is_playing();
        let car = self.players.lead().map(|drive| {
            let pose = drive.pose();
            let (width, length) = drive.half_extents();
            blackbox_gfx::SharpCar {
                to_world: glam::Mat4::from_rotation_translation(pose.rotation, pose.position),
                half: glam::Vec3::new(length, width, drive.half_height()) * self.tuning.car_scale + SHARP_MARGIN,
            }
        });
        Some(blackbox_gfx::MotionBlur {
            exposure: match open {
                true => modern.exposure(),
                false => 0.0,
            },
            frame_time: real_dt,
            camera_turns: modern.camera_turns,
            car,
        })
    }

    /// Whether a scene or a pursuit breaker's cut has the camera: neither shows the driving camera's screen effects.
    fn scripted_camera(&self) -> bool {
        self.nis.is_playing() || self.moment.hides_hud()
    }

    /// A jump's chase started. The original starts it with the jump, inside the reset that never starts the look; the
    /// rewrite starts it once the car stands on its marker, so the look forgets what it knew and the next frame only
    /// records the chase (`docs/specs/pursuit-look.md`).
    pub(in crate::scenes::world) fn jump_chase_started(&mut self) {
        self.pursuit_look.reset();
    }

    /// This frame's pursuit look, from the driven car's heat and whether a chase runs. `None` while the garage shows
    /// its own look or no car is driven; the look then starts again.
    fn pursuit_look_frame(&mut self, sim_dt: f32, real_dt: f32) -> Option<super::pursuit_look::Frame> {
        if self.garage_backdrop.is_some() || self.players.lead().is_none() {
            self.pursuit_look.reset();
            return None;
        }
        if self.nis.arrest_playing() {
            return Some(self.pursuit_look.arrest());
        }
        if self.scripted_camera() {
            self.pursuit_look.hold();
        }
        let (heat, pursued) = self.traffic.as_ref().map_or((0.0, false), |t| (t.vehicle_heat(), t.is_pursuing()));
        let mut frame = self.pursuit_look.update(heat, pursued, sim_dt, real_dt);
        let flash = match self.nis.is_playing() {
            true => self.nis.screen().photo_age(),
            false => self.moment_shots.cams.flash_age(),
        };
        if let Some(age) = flash {
            frame.look.brightness += self.pursuit_look.photo_brightness(age) - 1.0;
        }
        // From inside a bike's helmet the start of a chase is shown at a fraction of its strength: the flash would hide the road,
        // and the other cameras keep it.
        Some(match self.bike_helmet_active() {
            true => frame.scaled(super::pursuit_look::HELMET_SHARE),
            false => frame,
        })
    }
}
