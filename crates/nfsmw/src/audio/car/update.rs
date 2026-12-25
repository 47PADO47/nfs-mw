//! Ordered controller updates and the shared ownership router.
use super::*;

/// Miles per hour in one metre per second.
const METRES_PER_SECOND_TO_MPH: f32 = 2.236_94;

impl Audio {
    pub(super) fn advance_car(&mut self, car: &mut CarAudio, frame: &DriveFrame<'_>) {
        let view = super::super::AudioView {
            environment: frame.telemetry.environment.unwrap_or(frame.view.environment),
            ..self.mix_view(*frame.view)
        };
        car.event_delay = frame.delay;
        let sample_available = car.aems.as_ref().is_some_and(AemsLayer::engine_available);
        if car.sample_available && !sample_available {
            log::warn!("{}: engine sample layer failed; Ginsu remains audible at the limiter", car.car);
        }
        car.sample_available = sample_available;
        car.engine.set_redline_sample_available(sample_available);
        // Keep the recording-range ratio separate from the dynamic mixer's pitch.
        let input = CarInput { pitch_multiplier: 1.0, ..*frame.input };
        // A mod has stopped the engine: it takes no throttle and no nitrous.
        let input = match frame.engine_stopped {
            true => CarInput { throttle: 0.0, nos_active: false, ..input },
            false => input,
        };
        let out = car.engine.update(frame.dt, &input);
        let mut commands = std::mem::take(&mut car.commands);
        commands.clear();
        let landing = car.effects.update(frame.dt, &input, &out, &mut commands);
        if let Some(sfx) = car.own_sfx.as_mut() {
            let sfx_frame = own_sfx::SfxFrame {
                throttle: input.throttle,
                rpm_pct: input.rpm_pct,
                lift_off: out.events.engine_off_sweetener,
                dt: frame.dt,
                delay: frame.delay,
                gear: input.gear,
                pop: input.exhaust_pop && !frame.engine_stopped,
            };
            sfx.drive(self, &sfx_frame, &mut commands);
        }
        if let Some(mixer) = car.mixer.as_mut() {
            mixer.set_view(view);
            mixer.set_landing(landing);
            let sparks = car.aems.as_ref().is_some_and(AemsLayer::sparks);
            car.levels = mixer.update(
                frame.dt,
                &Frame {
                    input: &input,
                    engine: &out,
                    effects: car.effects.signals(),
                    master_volume: car.master_volume,
                    sparks,
                },
            );
        }
        let wet_supported = self.update_wet(car.levels.environment.requested_patch);
        car.levels.environment.wet_supported = wet_supported;
        if let Some(handle) = car.handle.as_ref() {
            handle.set_wet_gain(car.levels.environment.ginsu_wet as f32 / 32767.0);
        }
        if frame.engine_stopped {
            // ...and it is silent: the engine voices, the sample layer, the sparks and the turbo.
            let levels = &mut car.levels;
            levels.engine_volume = 0.0;
            levels.engine_samples = 0.0;
            levels.sparks = 0.0;
            levels.turbo_spool = 0.0;
            levels.turbo_blowoff_first = 0.0;
            levels.turbo_blowoff_other = 0.0;
        }
        let levels = car.levels;
        if let Some(own_engine) = car.own_engine.as_mut() {
            let inputs = own_engine::EngineInputs {
                rpm: input.rpm_pct,
                load: input.throttle,
                speed_mph: input.speed.abs() * METRES_PER_SECOND_TO_MPH,
            };
            own_engine.update_inputs(&inputs, levels.engine_volume);
        }
        if let Some(handle) = car.handle.as_ref() {
            handle.set_tick(
                EngineMix {
                    accel: LoopMix {
                        frequency: out.accel_loop.frequency,
                        volume: out.accel_volume * levels.engine_volume,
                        pitch: out.accel_loop.playback_rate * levels.engine_pitch,
                    },
                    decel: LoopMix {
                        frequency: out.decel_loop.frequency,
                        volume: out.decel_volume * levels.engine_volume,
                        pitch: out.decel_loop.playback_rate * levels.engine_pitch,
                    },
                    low_pass_hz: out.low_pass_hz.min(levels.engine_low_pass_hz),
                    azimuth: levels.engine_azimuth as u16,
                    dry: (levels.environment.ginsu_dry.clamp(0, 32767) >> 8) as f32 / 127.0,
                },
                out.tick_revision,
                frame.delay == 0.0,
            );
        }
        if out.redlining != car.redlining {
            car.redlining = out.redlining;
            log::debug!("{}: engine limiter {}", car.car, if out.redlining { "starts" } else { "ends" });
        }
        if let Some(layer) = car.aems.as_mut() {
            let below_min = if out.accel_loop.frequency > 0.0 {
                (out.ginsu_frequency / out.accel_loop.frequency).min(1.0)
            } else {
                1.0
            };
            // The feedback belongs to the last synthesized tick. Later
            // ticks in a batch have no corresponding audio samples yet.
            let frequency = car.handle.as_ref().and_then(|h| h.previous_frequency(out.tick_revision));
            layer.set_synth_frequency(frequency.unwrap_or_default() * below_min);
            let feed = Feed { engine: &out, levels: &levels };
            match frame.delay > 0.0 {
                true => layer.update(
                    &mut super::super::aems::DelayedSampler(self, super::super::Group::Engine, frame.delay),
                    frame.dt,
                    &feed,
                ),
                false => layer.update(&mut KiraSampler(self), frame.dt, &feed),
            }
        }
        car.contacts.set_own_scrape(car.own_sfx.as_ref().is_some_and(own_sfx::OwnSfx::has_shared_scrapes));
        car.impacts.advance_time(frame.sim_dt);
        let hits = car.contacts.observe(self, &car.sound, car.mixer.as_ref(), frame.contacts, frame.sim_dt, &view);
        for event in hits.iter().chain(frame.events) {
            // A body hit the car has its own recording for is played from it, not from the game's collision banks.
            if car.own_sfx.as_mut().is_some_and(|sfx| sfx.shared_impact(self, event, frame.delay)) {
                continue;
            }
            self.play_impact(car, event, &input, &view);
        }
        let scrape = car.contacts.take_scrape_level();
        if let Some(sfx) = car.own_sfx.as_mut() {
            sfx.shared_scrape(self, scrape, frame.dt, frame.delay);
        }
        if let Some(landing) = landing {
            self.play_landing(car, landing);
        }
        let landing_level = car.mixer.as_ref().map_or((1.0, 0), CarMixer::landing_level);
        car.impacts.update(self, frame.dt, frame.delay, &input, &view, landing_level);
        car.contacts.update(self, frame.dt, &input, &view);
        let tyre_frame = tyres::TyreFrame {
            understeer: frame.telemetry.understeer,
            oversteer: frame.telemetry.oversteer,
            side_surface: [[0, 3], [1, 2]]
                .map(|side| side.into_iter().map(|i| i32::from(input.wheels[i].skid_surface)).max().unwrap_or(0)),
            skid_type: 0,
        };
        let tyres_owned =
            car.tyres.update(self, &car.sound, &input, tyre_frame, car.mixer.as_ref().map(CarMixer::tyres), frame.dt);
        car.transmission.update(
            self,
            &car.sound,
            transmission::TransmissionFrame {
                forward_speed: frame.telemetry.forward_speed,
                shifting: out.shift_state != blackbox_carsound::ShiftState::None,
            },
            car.mixer.as_ref().map(CarMixer::transmission),
            frame.dt,
        );
        let ambient_levels = car.mixer.as_ref().map_or_else(Default::default, CarMixer::ambient);
        car.ambient.update_rain(self, view, ambient_levels.rain, frame.dt);
        // A mod's wind variant plays its own loops; the game's wind module then plays no left, right or rumble sound.
        let mut wind_levels = car.mixer.as_ref().map_or_else(Default::default, CarMixer::ambient);
        if car.wind.update(self, frame.wind_fx, input.speed) {
            let [left_azimuth, right_azimuth, _, _, _, pitch] = wind_levels.wind;
            wind_levels.wind = [left_azimuth, right_azimuth, 0, 0, 0, pitch];
        }
        car.ambient.update_with_context(self, &input, &commands, wind_levels, frame.dt, frame.telemetry.road.as_ref());
        let power_levels = car.mixer.as_ref().map(CarMixer::power);
        let power_frame = power_effects::PowerFrame {
            physics_rpm: out.physics_rpm,
            rpm_at_shift: out.rpm_at_shift,
            camera_pov_zero: view.view_value == 0,
            engine_torque: out.eng_torque,
            physics_torque: out.physics_torque,
            shifting: out.shift_state != blackbox_carsound::ShiftState::None,
            max_physics_rpm: frame.telemetry.max_physics_rpm,
            exhaust_rotation: levels.engine_azimuth,
        };
        let routed: Vec<bool> = commands
            .iter()
            .map(|command| match *command {
                SoundCommand::Play { sound, .. } => car.power.play(self, &car.sound, power_frame, power_levels, sound),
                _ => false,
            })
            .collect();
        // A mod's nitrous variant plays its own sounds; the game's nitrous sound is silent while they do.
        let replaced = car.nitrous.update(self, frame.nitrous_fx, input.nos_active);
        car.power.set_silence_nitrous(replaced);
        car.power.update(self, &car.sound, &input, power_frame, power_levels, frame.dt);
        for (command, power_event) in commands.drain(..).zip(routed) {
            routing::dispatch(self, car, command, tyres_owned, power_event);
        }
        if self.trace.enabled() {
            self.trace.note(
                "engine_revision",
                &format!(
                    "car={} requested={} consumed={:?} frequency={}",
                    car.car,
                    out.tick_revision,
                    car.handle.as_ref().and_then(EngineHandle::consumed_revision),
                    car.handle.as_ref().map_or(0.0, EngineHandle::current_frequency)
                ),
            );
        }
        car.commands = commands;
    }
}
