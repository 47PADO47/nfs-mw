//! Scene forwarding while menus conceal or pause the world.
use super::*;
use crate::extra_options::Action as ExtraAction;
use crate::viewer::Fullscreen;

impl Scene for Pausable {
    fn extra_options(&mut self) -> Option<&mut crate::extra_options::State> {
        self.inner.extra_options()
    }
    fn apply_extra_option(&mut self, renderer: &mut dyn RenderBackend, action: ExtraAction) -> Result<()> {
        self.inner.apply_extra_option(renderer, action)
    }
    fn screenshot_ui_hidden(&self) -> bool {
        self.inner.screenshot_ui_hidden()
    }
    fn close(&mut self, renderer: &mut dyn RenderBackend) {
        self.inner.close(renderer);
    }
    fn reattached(&mut self, renderer: &mut dyn RenderBackend) {
        self.inner.reattached(renderer);
    }
    fn garage(&mut self) -> Option<&mut crate::garage::Model> {
        self.inner.garage()
    }
    fn apply_garage(&mut self, renderer: &mut dyn RenderBackend, selection: crate::garage::Selection) -> Result<()> {
        self.inner.apply_garage(renderer, selection)
    }
    fn vehicle(&mut self) -> Option<&mut dyn crate::viewer::VehicleScene> {
        self.inner.vehicle()
    }
    fn set_garage_open(&mut self, open: bool) {
        self.inner.set_garage_open(open);
    }
    fn set_overlay_open(&mut self, open: bool) {
        self.inner.set_overlay_open(open);
    }
    fn begin_garage(&mut self, renderer: &mut dyn RenderBackend) -> Result<()> {
        self.inner.begin_garage(renderer)
    }
    fn begin_tuning(&mut self, renderer: &mut dyn RenderBackend) -> Result<()> {
        self.inner.begin_tuning(renderer)
    }
    fn tuning_available(&self) -> Option<bool> {
        self.inner.tuning_available()
    }
    fn confirm_tuning(&mut self, renderer: &mut dyn RenderBackend, selection: crate::garage::Selection) -> Result<()> {
        self.inner.confirm_tuning(renderer, selection)
    }
    fn garage_view(
        &mut self,
        renderer: &mut dyn RenderBackend,
        stage: crate::garage::View,
        camera: &'static str,
    ) -> Result<()> {
        self.inner.garage_view(renderer, stage, camera)
    }
    fn preview_garage(&mut self, renderer: &mut dyn RenderBackend, selection: crate::garage::Selection) -> Result<()> {
        self.inner.preview_garage(renderer, selection)
    }
    fn confirm_garage(&mut self, renderer: &mut dyn RenderBackend, selection: crate::garage::Selection) -> Result<()> {
        self.inner.confirm_garage(renderer, selection)
    }
    fn cancel_garage(&mut self, renderer: &mut dyn RenderBackend) -> Result<()> {
        self.inner.cancel_garage(renderer)
    }
    fn take_garage_request(&mut self) -> bool {
        self.inner.take_garage_request()
    }
    fn select_garage_slot(&mut self, renderer: &mut dyn RenderBackend, id: &str) -> Result<()> {
        self.inner.select_garage_slot(renderer, id)
    }
    fn add_garage_slot(&mut self, renderer: &mut dyn RenderBackend) -> Result<()> {
        self.inner.add_garage_slot(renderer)
    }
    fn delete_garage_slot(&mut self, renderer: &mut dyn RenderBackend) -> Result<()> {
        self.inner.delete_garage_slot(renderer)
    }
    fn title(&self) -> String {
        self.inner.title()
    }
    fn init(&mut self, renderer: &mut dyn RenderBackend) -> Result<()> {
        self.inner.init(renderer)
    }
    fn update(&mut self, renderer: &mut dyn RenderBackend, input: &ActionState, dt: f32) {
        self.advance_scene(renderer, input, dt);
    }
    fn frame(&mut self, aspect: f32) -> (FrameParams, &[Instance]) {
        self.scene_frame(aspect)
    }

    // The rear-view mirror is the driving scene's, so the wrapper must pass it on: without this the HUD mirror
    // shows its bezel over a blank picture whenever the scene runs inside the front end (the play path).
    fn rear_view(&mut self, aspect: f32) -> Option<(FrameParams, &[Instance])> {
        if self.concealed() {
            return None;
        }
        self.inner.rear_view(aspect)
    }
    fn set_second_input(&mut self, input: &ActionState) {
        self.inner.set_second_input(input);
    }
    fn split_active(&self) -> bool {
        !self.concealed() && self.inner.split_active()
    }
    fn split_view(&mut self, player: usize, aspect: f32) -> Option<(FrameParams, &[Instance])> {
        if self.concealed() {
            return None;
        }
        self.inner.split_view(player, aspect)
    }
    fn split_hud_state(&self, player: usize) -> Option<crate::hud::HudState> {
        self.inner.split_hud_state(player)
    }

    // A menu over the world takes the devices back, as it does for a split-screen race.
    fn coop_second_device(&self) -> Option<crate::input::CoopDevice> {
        if self.concealed() {
            return None;
        }
        self.inner.coop_second_device()
    }

    // The pause menu's End Co-op reaches the world under the menu.
    fn end_coop(&mut self) {
        self.inner.end_coop();
    }
    fn coop_end_locked(&self) -> bool {
        self.inner.coop_end_locked()
    }

    // Like the rear view, speed streaks belong to the driving scene; forward them so the play path draws them.
    fn speed_streaks(&self) -> f32 {
        self.inner.speed_streaks()
    }
    fn ready(&self) -> bool {
        self.inner.ready()
    }
    fn world_camera_optics(&self) -> bool {
        !self.paused.get() && !self.concealed() && self.inner.world_camera_optics()
    }
    fn menu_frame(&self) -> bool {
        self.still_frame()
    }
    fn race_staging(&self) -> bool {
        self.inner.race_staging()
    }
    fn benchmark_ready(&self) -> bool {
        self.inner.benchmark_ready()
    }
    fn captures_mouse(&self) -> bool {
        !self.paused.get() && !self.concealed() && self.inner.captures_mouse()
    }
    fn status(&self) -> Option<String> {
        self.inner.status()
    }
    fn readout(&self, level: crate::devtools::ShowReadout) -> Option<String> {
        self.inner.readout(level)
    }
    fn set_transmission(&mut self, transmission: crate::settings::Transmission) {
        self.inner.set_transmission(transmission);
    }
    fn environment(&self) -> Option<crate::viewer::Environment> {
        self.inner.environment()
    }
    fn career_clock(&self) -> Option<crate::scenes::world::DayClock> {
        self.inner.career_clock()
    }
    fn resume_career_roaming(&mut self) {
        self.inner.resume_career_roaming();
    }
    fn traffic_status(&self) -> Option<String> {
        self.inner.traffic_status()
    }

    fn set_environment(&mut self, value: crate::viewer::Environment) {
        self.inner.set_environment(value);
        self.effects_dirty = true;
    }

    fn time_held(&self) -> bool {
        self.inner.time_held()
    }

    fn set_time_held(&mut self, held: bool) {
        self.inner.set_time_held(held);
    }
    fn set_mod_blips(&mut self, blips: &[crate::hud::MapBlip]) {
        self.inner.set_mod_blips(blips);
    }
    fn set_effect_variants(&mut self, variants: &crate::effect_variants::EffectVariants) {
        self.inner.set_effect_variants(variants);
    }
    fn engine_readout(&mut self) -> Option<crate::engine_switch::EngineReadout> {
        self.inner.engine_readout()
    }
    fn engine_command(&mut self, command: crate::engine_switch::EngineCommand) {
        self.inner.engine_command(command);
    }

    fn set_waypoint(&mut self, target: Option<[f32; 2]>) -> bool {
        self.inner.set_waypoint(target)
    }

    fn player_car(&mut self) -> Option<crate::viewer::PlayerCar> {
        self.inner.player_car()
    }

    fn camera_readout(&self) -> Option<crate::viewer::CameraReadout> {
        self.inner.camera_readout()
    }

    fn world_info(&self) -> Option<crate::viewer::WorldInfo> {
        self.inner.world_info()
    }

    fn move_player(&mut self, at: [f32; 2], heading: f32) -> bool {
        self.inner.move_player(at, heading)
    }

    fn repair_player(&mut self) -> bool {
        self.inner.repair_player()
    }

    fn add_player_nitrous(&mut self, amount: f32) -> bool {
        self.inner.add_player_nitrous(amount)
    }

    fn set_player_drift_assist(&mut self, on: bool) {
        self.inner.set_player_drift_assist(on);
    }
    fn handling_feed(&mut self, makers: &crate::viewer::HandlingMakers<'_>, out: &mut crate::viewer::HandlingFeed) {
        self.inner.handling_feed(makers, out);
    }
    fn set_traffic_density(&mut self, cars: u32, cop_share: u8) {
        self.inner.set_traffic_density(cars, cop_share);
    }

    fn spawn_traffic_at(&mut self, at: [f32; 2], heading: f32) -> bool {
        self.inner.spawn_traffic_at(at, heading)
    }

    fn set_rain(&mut self, always: bool, amount: f32) {
        self.inner.set_rain(always, amount);
        self.effects_dirty = true;
    }
    fn set_tail_preview(&mut self, preview: Option<crate::settings::TailPreview>) {
        self.inner.set_tail_preview(preview);
    }
    fn set_world_tuning(&mut self, tuning: crate::settings::WorldTuning) {
        self.inner.set_world_tuning(tuning);
    }
    fn set_camera_mode(&mut self, mode: crate::settings::CameraMode) {
        self.inner.set_camera_mode(mode);
    }
    fn next_camera_mode(&self, current: crate::settings::CameraMode) -> crate::settings::CameraMode {
        self.inner.next_camera_mode(current)
    }

    fn takes_camera_setting(&self) -> bool {
        self.inner.takes_camera_setting()
    }

    fn set_wheel_options(&mut self, wheel: crate::settings::WheelOptions) {
        self.inner.set_wheel_options(wheel);
    }

    fn set_traffic(&mut self, traffic: crate::settings::TrafficSettings) {
        self.inner.set_traffic(traffic);
    }
    fn prepare_frame(&mut self, renderer: &mut dyn RenderBackend, aspect: f32) {
        self.inner.prepare_frame(renderer, aspect);
    }
    fn set_road_reflections(
        &mut self,
        quality: crate::settings::RoadReflections,
        resolution: crate::settings::RoadReflectionResolution,
    ) {
        self.inner.set_road_reflections(quality, resolution);
    }
    fn world_map_state(&self) -> Option<crate::hud::HudState> {
        self.inner.world_map_state()
    }
    fn hud_state(&self) -> Option<crate::hud::HudState> {
        self.scene_hud_state()
    }

    fn car_sound(&mut self) -> Option<crate::audio::CarSoundState> {
        self.paused_car_sound()
    }
    fn nis_audio(&self) -> Option<&crate::audio::nis::NisAudioRequest> {
        self.visible_nis_audio()
    }
    fn owns_soundtrack(&self) -> bool {
        !self.concealed() && self.inner.owns_soundtrack()
    }
    fn holds_radio(&self) -> bool {
        !self.concealed() && self.inner.holds_radio()
    }
    fn note_nis_audio(&mut self, playing: bool) {
        self.inner.note_nis_audio(playing);
    }
    fn radio_on_menus(&self) -> bool {
        self.inner.radio_on_menus()
    }

    fn menu_room(&self) -> crate::audio::MenuRoom {
        self.inner.menu_room()
    }

    fn second_car_sound(&mut self) -> Option<crate::audio::CarSoundState> {
        self.paused_second_car_sound()
    }
    fn note_car_visual_rpm(&mut self, player: usize, fraction: Option<f32>) {
        self.paused_note_car_visual_rpm(player, fraction);
    }

    fn take_common_sounds(&mut self) -> Vec<crate::audio::CommonEvent> {
        self.paused_take_common_sounds()
    }

    fn pursuit_feed(&self) -> Option<crate::audio::PursuitFeed> {
        self.paused_pursuit_feed()
    }

    fn roam_feed(&mut self) -> Option<crate::audio::RoamFeed> {
        self.paused_roam_feed()
    }

    fn start_911_call(&mut self, secs: f32) {
        self.inner.start_911_call(secs);
    }

    fn note_speech(&mut self, phase: Option<blackbox_pursuit::siren::Phase>, phone_call: bool) {
        self.inner.note_speech(phase, phone_call);
    }
    fn pursuit_ended(&self) -> blackbox_pursuit::EndReason {
        if self.concealed() {
            return blackbox_pursuit::EndReason::None;
        }
        self.inner.pursuit_ended()
    }
    fn take_bust_ticket(&mut self) -> Option<Vec<(blackbox_pursuit::Infraction, u32)>> {
        self.visible_scene()?.take_bust_ticket()
    }
    fn take_race_report(&mut self) -> Option<crate::viewer::RaceReport> {
        self.scene_race_report()
    }
    fn take_trap_photo(&mut self) -> Option<crate::viewer::PhotoReport> {
        self.visible_scene()?.take_trap_photo()
    }
    fn photo_moment(&mut self, moment: crate::viewer::PhotoMoment) {
        self.inner.photo_moment(moment);
    }
    fn take_rewards_report(&mut self) -> Option<crate::viewer::RewardsReport> {
        self.visible_scene()?.take_rewards_report()
    }
    fn race_active(&self) -> bool {
        self.inner.race_active()
    }
    fn final_pursuit_active(&self) -> bool {
        self.inner.final_pursuit_active()
    }
    fn prepare_safe_house(&mut self) -> bool {
        self.inner.prepare_safe_house()
    }
    fn jump_player(&mut self, point: crate::career::JumpPoint) -> bool {
        self.inner.jump_player(point)
    }
    fn accept_race_marker(&mut self, zone: &str) {
        self.inner.accept_race_marker(zone);
    }
    fn start_career_event(&mut self, event: &str) -> bool {
        self.inner.start_career_event(event)
    }

    fn restart_race(&mut self) -> bool {
        self.inner.restart_race()
    }

    fn answer_race(&mut self, answer: crate::viewer::RaceAnswer) -> bool {
        self.inner.answer_race(answer)
    }

    fn pay_bust(&mut self, marker: bool) -> bool {
        self.inner.pay_bust(marker)
    }

    fn take_career_request(&mut self) -> Option<crate::career::CareerRequest> {
        self.visible_scene()?.take_career_request()
    }

    fn paused(&self) -> bool {
        self.paused.get() || self.inner.paused()
    }

    #[cfg(feature = "multiplayer")]
    fn attach_net_client(&mut self, client: &crate::net::ClientHandle) -> bool {
        self.inner.attach_net_client(client)
    }

    fn runs_while_paused(&self) -> bool {
        self.inner.runs_while_paused()
    }

    fn set_tire_effects(&mut self, smoke: bool, marks: bool) {
        self.inner.set_tire_effects(smoke, marks);
        self.effects_dirty = true;
    }

    fn set_smoke_quality(&mut self, quality: crate::settings::SmokeQuality) {
        self.inner.set_smoke_quality(quality);
        self.effects_dirty = true;
    }

    fn set_detail(&mut self, detail: crate::settings::DetailSettings) {
        self.inner.set_detail(detail);
    }
    fn set_car_shading(&mut self, shading: crate::settings::CarShading) {
        self.inner.set_car_shading(shading);
        self.effects_dirty = true;
    }

    fn set_vehicle_effects(&mut self, sparks: bool, trails: bool) {
        self.inner.set_vehicle_effects(sparks, trails);
        self.effects_dirty = true;
    }

    fn set_speed_trail_style(&mut self, style: crate::settings::SpeedTrailStyle) {
        self.inner.set_speed_trail_style(style);
    }

    fn set_spark_style(&mut self, style: crate::settings::SparkStyle) {
        self.inner.set_spark_style(style);
        self.effects_dirty = true;
    }

    fn set_exhaust_flames(&mut self, on: bool) {
        self.inner.set_exhaust_flames(on);
        self.effects_dirty = true;
    }

    fn note_sputters(&mut self, pops: u32) {
        self.inner.note_sputters(pops);
    }
    fn fullscreen(&mut self) -> Option<Fullscreen> {
        self.inner.fullscreen()
    }
    fn take_clip(&mut self) -> Option<crate::viewer::Clip> {
        self.inner.take_clip()
    }
    fn covers_world_audio(&self) -> bool {
        self.concealed() || self.inner.covers_world_audio()
    }
    fn clip_playing(&self) -> bool {
        self.inner.clip_playing()
    }

    fn take_traffic_sounds(&mut self) -> Vec<crate::audio::traffic::TrafficSound> {
        self.paused_take_traffic_sounds()
    }

    fn rotor_frame(&mut self, dt: f32) -> Option<crate::audio::HeliFrame> {
        self.paused_rotor_frame(dt)
    }

    fn siren_frame(&mut self, dt: f32) -> Option<crate::audio::SirenFrame> {
        self.paused_siren_frame(dt)
    }
    fn take_explosions(&mut self) -> Vec<glam::Vec3> {
        self.inner.take_explosions()
    }
    fn take_world_effect_audio(&mut self) -> Vec<crate::audio::WorldEffectAudio> {
        self.inner.take_world_effect_audio()
    }
    fn finished(&self) -> bool {
        self.inner.finished()
    }

    /// The world's panels (the entry, race and end-of-pursuit cards), unless the loading screen hides the world.
    fn ui(&mut self, ctx: &egui::Context) -> f32 {
        if self.concealed() {
            return 0.0;
        }
        self.inner.ui(ctx)
    }
    fn wants_ui(&self) -> bool {
        !self.concealed() && self.inner.wants_ui()
    }
    fn commands(&self) -> &'static [(&'static str, &'static str)] {
        self.inner.commands()
    }
    fn command(
        &mut self,
        renderer: &mut dyn RenderBackend,
        name: &str,
        args: &[&str],
    ) -> Option<Result<String, String>> {
        self.inner.command(renderer, name, args)
    }
}
