//! Apply each physical car's queued prop events to the shared world.

impl super::TrafficWorld {
    pub fn update_events(
        &mut self,
        props: &mut super::super::props::PropWorld,
        data: &nfsmw_data::car::physics::PhysicsData,
        view: glam::Vec3,
    ) {
        for car in &mut self.cars {
            car.update_events(props, data, view);
        }
    }

    /// During the opening only the temporary scene cars own a running damage sequencer.
    pub(in crate::scenes::world) fn update_scene_car_events(
        &mut self,
        index: usize,
        props: &mut super::super::props::PropWorld,
        data: &nfsmw_data::car::physics::PhysicsData,
        view: glam::Vec3,
    ) {
        if let Some(car) = self.cars.get_mut(index) {
            car.update_events(props, data, view);
        }
    }
}
