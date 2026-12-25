//! Numbers spread over the ground: values on a coarse grid of places read evenly between them, and soft noise.

/// The values of a square grid of places, read evenly between the four nearest and as those of the edge past it.
pub struct Field {
    low: [f32; 2],
    step: f32,
    across: usize,
    values: Vec<f32>,
}

impl Field {
    /// What `of` gives the places every `step` metres from `low` to `high`.
    pub fn new([low, high]: [[f32; 2]; 2], step: f32, of: impl Fn([f32; 2]) -> f32) -> Self {
        let [across, down] = [0, 1].map(|axis| ((high[axis] - low[axis]) / step).ceil().max(1.0) as usize + 1);
        let place = |i: usize| [low[0] + (i % across) as f32 * step, low[1] + (i / across) as f32 * step];
        Self { low, step, across, values: (0..across * down).map(|i| of(place(i))).collect() }
    }

    pub fn at(&self, p: [f32; 2]) -> f32 {
        let last = [self.across - 1, self.values.len() / self.across - 1];
        let [(x, right), (y, up)] = [0, 1].map(|axis| {
            let along = ((p[axis] - self.low[axis]) / self.step).clamp(0.0, last[axis] as f32);
            let cell = (along as usize).min(last[axis].saturating_sub(1));
            (cell, along - cell as f32)
        });
        let value = |x: usize, y: usize| self.values[y.min(last[1]) * self.across + x.min(last[0])];
        let row = |y: usize| value(x, y) * (1.0 - right) + value(x + 1, y) * right;
        row(y) * (1.0 - up) + row(y + 1) * up
    }
}

/// A number of a cell of a grid, 0 to 1, that looks like chance.
pub fn chance([x, y]: [i32; 2]) -> f32 {
    let across = (x as u32).wrapping_mul(0x9E37_79B1);
    let mut mixed = (across ^ (across >> 16)).wrapping_add(y as u32).wrapping_mul(0x85EB_CA77);
    mixed = (mixed ^ (mixed >> 15)).wrapping_mul(0x2C1B_3C6D);
    mixed = (mixed ^ (mixed >> 12)).wrapping_mul(0x297A_2D39);
    (mixed ^ (mixed >> 15)) as f32 / u32::MAX as f32
}

/// Waves about `size` metres long, from -1 to 1.
pub fn waves(p: [f32; 2], size: f32) -> f32 {
    let cell = p.map(|v| (v / size).floor());
    let [right, up] = [0, 1].map(|axis| {
        let t = p[axis] / size - cell[axis];
        t * t * (3.0 - 2.0 * t)
    });
    // Another size is another pattern.
    let turn = size as i32 * 31;
    let value = |x: i32, y: i32| chance([cell[0] as i32 + x + turn, cell[1] as i32 + y - turn]) * 2.0 - 1.0;
    let row = |y: i32| value(0, y) * (1.0 - right) + value(1, y) * right;
    row(0) * (1.0 - up) + row(1) * up
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_field_is_even_between_its_places_and_flat_past_its_edge() {
        let field = Field::new([[-20.0, 0.0], [40.0, 30.0]], 10.0, |p| p[0] + 2.0 * p[1]);
        for p in [[-20.0, 0.0], [3.0, 7.0], [40.0, 30.0], [39.0, 1.0]] {
            assert!((field.at(p) - p[0] - 2.0 * p[1]).abs() < 1e-3, "{p:?}");
        }
        assert_eq!(field.at([-500.0, 10.0]), 0.0);
        assert_eq!(field.at([500.0, 300.0]), 100.0);
    }

    #[test]
    fn waves_are_soft_and_stay_in_their_range() {
        let mut last = waves([0.0, 5.0], 60.0);
        let mut reach = [last; 2];
        for step in 1..5000 {
            let next = waves([step as f32, 5.0], 60.0);
            assert!((next - last).abs() < 0.06 && next.abs() <= 1.0);
            reach = [reach[0].min(next), reach[1].max(next)];
            last = next;
        }
        assert!(reach[0] < -0.6 && reach[1] > 0.6, "{reach:?}");
    }
}
