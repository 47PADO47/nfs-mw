//! Allocation happens once per device update. A new source starts on the
//! bed and competes for the next update. A disappearing slot immediately
//! returns its source to the bed. Never change an object's owner mid-buffer.
use super::Placement;
use std::sync::atomic::{AtomicU64, Ordering};

pub(in crate::audio) const LIMIT: usize = 8;
pub(in crate::audio) const HEIGHT: usize = 8;
pub(in crate::audio) const DYNAMIC: usize = 12;
pub(in crate::audio) const WIDTH: usize = DYNAMIC + LIMIT;

pub(super) fn identity() -> u64 {
    static NEXT: AtomicU64 = AtomicU64::new(1);
    NEXT.fetch_add(1, Ordering::Relaxed)
}

#[derive(Default, Clone, Copy)]
struct Candidate {
    id: u64,
    priority: u8,
    peak: f32,
}

impl Candidate {
    fn outranks(self, other: Self) -> bool {
        self.priority > other.priority || (self.priority == other.priority && self.peak > other.peak)
    }
}

#[derive(Default)]
pub(in crate::audio) struct Objects {
    pub height: bool,
    count: usize,
    owners: [u64; LIMIT],
    candidates: [Candidate; LIMIT],
    pub positions: [[f32; 3]; LIMIT],
}

impl Objects {
    #[cfg(any(windows, test))]
    pub fn wanted(&self) -> usize {
        self.candidates.iter().filter(|c| c.id != 0).count()
    }

    #[cfg(any(windows, test))]
    pub fn begin(&mut self, count: usize, height: bool) {
        self.height = height;
        self.count = count.min(LIMIT);
        self.positions = [[0., 0., -1.]; LIMIT];
        // Keep a continuing source on its previous object whenever possible.
        let mut winners = std::mem::take(&mut self.candidates);
        winners.sort_unstable_by(|a, b| b.priority.cmp(&a.priority).then_with(|| b.peak.total_cmp(&a.peak)));
        let owners = &mut self.owners[..self.count];
        for id in owners.iter_mut() {
            if !winners[..self.count].iter().any(|w| w.id == *id) {
                *id = 0;
            }
        }
        for winner in &winners[..self.count] {
            if winner.id != 0
                && !owners.contains(&winner.id)
                && let Some(slot) = owners.iter_mut().find(|v| **v == 0)
            {
                *slot = winner.id;
            }
        }
        self.owners[self.count..].fill(0);
    }

    fn nominate(&mut self, item: Candidate) {
        if let Some(old) = self.candidates.iter_mut().find(|v| v.id == item.id) {
            old.peak = old.peak.max(item.peak);
            return;
        }
        let mut low = 0;
        for i in 1..LIMIT {
            if self.candidates[low].outranks(self.candidates[i]) {
                low = i;
            }
        }
        if item.outranks(self.candidates[low]) {
            self.candidates[low] = item;
        }
    }

    pub fn lane(&mut self, id: u64, place: Placement, angle: u16, frames: &[kira::Frame]) -> Option<usize> {
        let (priority, y) = match place {
            Placement::Rotor(y) => (5, y),
            Placement::Strike(y) => (4, y),
            Placement::Siren => (3, 0.),
            Placement::Vehicle => (2, 0.),
            Placement::Point => (1, 0.),
            _ => return None,
        };
        let slot = self.owners[..self.count].iter().position(|v| *v == id);
        let peak = frames.iter().map(|f| f.left.abs().max(f.right.abs())).fold(0., f32::max);
        if peak > 1e-6 {
            let item = Candidate { id, priority, peak: peak * if slot.is_some() { 1.2 } else { 1. } };
            self.nominate(item);
        }
        let slot = slot?;
        let (x, z) = (f32::from(angle) * std::f32::consts::TAU / 65536.).sin_cos();
        let y = y.clamp(-1., 1.);
        let radius = (1. - y * y).sqrt();
        self.positions[slot] = [x * radius, y, -z * radius];
        Some(DYNAMIC + slot)
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn scarce_objects_prioritise_height_then_sirens_then_level() {
        let mut objects = Objects::default();
        objects.begin(2, true);
        let voices = [Placement::Vehicle, Placement::Siren, Placement::Rotor(1.), Placement::Point];
        for (i, p) in voices.into_iter().enumerate() {
            assert_eq!(objects.lane(i as u64 + 1, p, 0, &[kira::Frame::from_mono(0.1)]), None);
        }
        objects.begin(2, true);
        assert!(objects.lane(1, Placement::Vehicle, 0, &[]).is_none());
        let siren = objects.lane(2, Placement::Siren, 16384, &[]).unwrap() - DYNAMIC;
        let rotor = objects.lane(3, Placement::Rotor(1.), 0, &[]).unwrap() - DYNAMIC;
        assert!(objects.positions[siren][0] > 0.999);
        assert_eq!(objects.positions[rotor][1], 1.);
        objects.begin(0, false);
        assert!(objects.lane(3, Placement::Rotor(1.), 0, &[]).is_none());
    }
}
