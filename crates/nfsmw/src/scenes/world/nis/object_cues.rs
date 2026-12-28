//! A scene effect belongs to a particular vehicle channel, even while the world is paused.
//! See docs/specs/nis-handoffs.md and docs/specs/prop-particle-attributes.md.

use super::cars::Target;
use crate::scenes::world::{
    WorldScene,
    drive::{CarPose, CarSim},
    prop_effects::{Command, Source},
    space,
};
use blackbox_particles::Frame;
use glam::{Mat3, Mat4, Quat, Vec3};
use nfsmw_data::world::sequences::WorldEvent;

impl WorldScene {
    /// Resolve after this frame's channels have been linked, grounded and moved.
    pub(super) fn step_scene_objects(&mut self, dt: f32) {
        let (_, props) = self.residency.world_parts();
        self.object_fx.request(props.take_particle_commands());
        let Some(owner) = self.nis.effect_owner() else { return };
        let cues = std::mem::take(&mut self.nis.object_cues);
        let mut frame = |system, marker| {
            let (pose, sim) = match self.nis.actor_for(system)? {
                Target::Player => {
                    let drive = self.players.lead()?;
                    (drive.render_pose(), drive.sim()?)
                }
                Target::Traffic(index) | Target::Spawned(index) => {
                    let traffic = self.traffic.as_mut()?;
                    (traffic.car_render_pose(index)?, &*traffic.nis_sim(index)?)
                }
            };
            actor_frame(pose, sim, marker)
        };
        for (system, cue) in cues {
            let command = match cue {
                WorldEvent::ObjectEffect(effect) if effect.effect != 0 => {
                    let Some(mut at) = frame(system, effect.position) else { continue };
                    at.intensity = effect.intensity;
                    Command::Play(Source { id: system, owner: owner.clone(), effect, frame: at })
                }
                WorldEvent::StopObjectEffect(instance) if instance != 0 => {
                    Command::Stop { source: system, owner: owner.clone(), instance: Some(instance) }
                }
                _ => continue,
            };
            self.object_fx.request([command]);
        }
        self.object_fx.step_with(dt, |source| {
            if source.owner.ptr_eq(&owner) {
                return frame(source.id, source.effect.position);
            }
            props.effect_frame(source.id, source.effect.position)
        });
    }
}

/// Named points are collision children in physics axes. The parent is already in render space.
fn actor_frame(pose: CarPose, sim: &CarSim, marker: u32) -> Option<Frame> {
    let mut to_world = pose.transform();
    if marker != 0 {
        let bounds = &sim.geometry.as_ref()?.bounds;
        let node = bounds.children(bounds.root()).iter().find(|n| n.name_hash == marker)?;
        let local = Quat::from_array(node.orientation);
        if !local.is_finite() || local.length_squared() < 1e-6 {
            return None;
        }
        let axes = Mat3::from_quat(local.normalize());
        let rotation = Mat3::from_cols(
            space::to_render(axes.z_axis.to_array()),
            space::to_render((-axes.x_axis).to_array()),
            space::to_render(axes.y_axis.to_array()),
        );
        to_world *= Mat4::from_rotation_translation(Quat::from_mat3(&rotation), space::to_render(node.position));
    }
    Some(Frame { to_world, inherit_velocity: Vec3::ZERO, intensity: 1.0 })
}
