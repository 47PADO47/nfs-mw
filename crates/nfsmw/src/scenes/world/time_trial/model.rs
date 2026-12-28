//! Skin-only playback. The common case borrows the player's uploaded meshes.
//! A different saved appearance owns a rig until the run ends.
use blackbox_gfx::{Instance, RenderBackend};
use nfsmw_data::car::{self, LoadOptions};

use super::super::{drive::CarRig, race::Stage};
use super::{Look, Sample, WorldScene, presets};

pub(in crate::scenes::world) struct Model {
    car: String,
    look: Look,
    rig: Option<CarRig>,
    parts: Vec<Instance>,
}

impl WorldScene {
    fn load_trial_rig(
        &mut self,
        renderer: &mut dyn RenderBackend,
        folder: &str,
        look: &Look,
    ) -> anyhow::Result<CarRig> {
        // The folder comes from disk, never let it redirect a load outside CARS.
        anyhow::ensure!(
            !folder.is_empty() && !folder.contains(['/', '\\', ':']) && !folder.trim_end_matches(['.', ' ']).is_empty(),
            "invalid ghost car"
        );
        let options = LoadOptions { lod: 'A', all_parts: false, preset: look.preset.clone() };
        let model = match look.preset {
            Some(_) => car::load_driving(&self.dir, folder, &options)?,
            None => {
                self.discover_garage_parts(folder)?;
                let saved = presets::restore(&look.setup, &self.garage)?.selection;
                anyhow::ensure!(saved.car.eq_ignore_ascii_case(folder), "recorded car unavailable");
                let mut model = car::load_customized_driving(&self.dir, folder, &options, &saved.parts)?;
                if let Some(rgb) = saved.color {
                    model.set_body_color(rgb)?;
                }
                model
            }
        };
        Ok(CarRig::upload_traffic(renderer, 0, model, self.car_shading, self.sun.to_sun()))
    }

    pub(in crate::scenes::world) fn clear_trial_model(&mut self, renderer: &mut dyn RenderBackend) {
        let Some(model) = self.trial_model.take() else { return };
        renderer.set_translucent_model(&[], 0.);
        if let Some(rig) = model.rig {
            rig.release(renderer);
        }
    }

    pub(in crate::scenes::world) fn update_trial_model(&mut self, renderer: &mut dyn RenderBackend) {
        let trial = self.race.as_ref().and_then(|s| s.trial.as_deref()).filter(|t| !t.playback.is_empty());
        let Some(trial) = trial else {
            if self.trial_model.is_some() {
                self.clear_trial_model(renderer);
            }
            return;
        };
        let Some(reference) = &trial.reference else { return };
        if self.trial_model.as_ref().is_none_or(|model| model.car != reference.key.car || model.look != reference.look)
        {
            let look = reference.look.clone();
            let car = reference.key.car.clone();
            let different = car != trial.record.key.car || look != trial.record.look;
            self.clear_trial_model(renderer);
            let rig = match different {
                true => self
                    .load_trial_rig(renderer, &car, &look)
                    .map_err(|why| log::warn!("time trial: using current car: {why:#}"))
                    .ok(),
                false => None,
            };
            self.trial_model = Some(Box::new(Model { car, look, rig, parts: Vec::new() }));
        }
        let Some(sample) = self.trial_pose() else {
            renderer.set_translucent_model(&[], 0.);
            return;
        };
        let camera = self.gameplay_lens(self.drawn_aspect.max(1.)).position;
        let Some(drive) = self.players.lead() else { return };
        let Some(model) = &mut self.trial_model else { return };
        let distance = sample.pose.position.distance(camera);
        let player = drive.render_pose();
        let offset = sample.pose.position - player.position;
        // A pass one lane over remains visible. Fade much earlier on the same line.
        let lateral = offset.dot(player.rotation * glam::Vec3::Y).abs();
        let fade = opacity(distance, offset.length(), lateral);
        if fade > 0. {
            model.parts.clear();
            let rig = model.rig.as_ref().unwrap_or(&drive.rig);
            rig.instances_detail(&sample.pose, None, &Default::default(), sample.draw(), &mut model.parts);
        }
        renderer.set_translucent_model(&model.parts, fade);
    }

    fn trial_pose(&self) -> Option<Sample> {
        let session = self.race.as_ref()?;
        if !matches!(session.stage, Stage::Running) {
            return None;
        }
        let trial = session.trial.as_ref()?;
        let clock = session.engine.as_ref()?.elapsed();
        let alpha = self.players.lead()?.alpha;
        Sample::at(&trial.playback, (clock - trial.step * (1. - alpha)).max(0.))
    }
}

fn opacity(distance: f32, separation: f32, lateral: f32) -> f32 {
    let ramp = |x: f32| {
        let t = x.clamp(0., 1.);
        t * t * (3. - 2. * t)
    };
    let beside = ramp((lateral - 0.5) / 1.5);
    let near = ramp((distance - 2.8) / (4. - 2. * beside));
    let overlap = ramp((separation - 0.8) / (2.6 - 1.6 * beside));
    0.65 * near * overlap * ramp((300. - distance) / 70.)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn fade_covers_both_camera_and_starting_grid() {
        assert_eq!(opacity(2., 6., 2.), 0.);
        assert_eq!(opacity(8., 0., 0.), 0.);
        assert!(opacity(4., 4., 0.) < opacity(8., 4., 0.));
        assert!(opacity(6., 2., 2.) > opacity(6., 2., 0.));
        assert!(opacity(12., 6., 0.) > 0.5);
    }
}
