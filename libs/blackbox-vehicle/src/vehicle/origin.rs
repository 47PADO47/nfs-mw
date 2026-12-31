//! Moving the world origin under a car, so `f32` coordinates stay small in large worlds.

use glam::Vec3;

use super::Vehicle;

impl Vehicle {
    /// Adds `delta` to every world position the car stores: the body, the tire patches and the ground and body contacts of
    /// the last step. Velocities, orientation and every other state are kept, so the car carries on as if nothing happened.
    ///
    /// For worlds too large for `f32`: keep the true origin in the host, move it when the car is far from it, shift the car
    /// by `old origin - new origin` and answer the next [`Ground`](crate::Ground) queries in the new coordinates. Call it
    /// between steps. A ground or tire model the host installed that remembers positions of its own must be moved by the
    /// host, as must anything it keeps beside the car (a ragdoll, say).
    pub fn shift_origin(&mut self, delta: Vec3) {
        self.body.position += delta;
        for patch in &mut self.patch_positions {
            *patch += delta;
        }
        for contact in self.contacts.iter_mut().flatten() {
            contact.point += delta;
        }
        for contact in &mut self.body_contacts {
            contact.point += delta;
        }
    }
}
