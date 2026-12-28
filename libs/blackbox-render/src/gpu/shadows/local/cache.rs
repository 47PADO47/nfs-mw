//! Kept depth of the casters that stand still, for the shadowed lights that stand still themselves.
//!
//! A street lamp's projection never changes, and most of what it lights does not move. Its unmoving casters are drawn
//! once into an image of their own; a frame then puts that image back into the lamp's atlas layer (`restore.rs`) and
//! draws only the moving casters over it, or leaves the layer alone when it shows them all already (`movers.rs`). A
//! light whose projection changed since the previous frame (a headlight) is drawn in full.
use super::movers::Mover;
use super::restore::{Image, Restore};
use blackbox_gfx::{Instance, InstanceKey, LocalLight};
use std::collections::HashMap;
use std::hash::BuildHasher;

type FastMap<K, V> = HashMap<K, V, foldhash::fast::FixedState>;

/// A light's projection matrix, bit for bit: the identity of a light that stands still.
pub(super) type Projection = [u32; 16];

#[derive(Default)]
pub(super) struct LampCache {
    entries: FastMap<Projection, Entry>,
    /// Images of lights that left the shadowed set, for the next one that enters it.
    free: Vec<Image>,
    /// What each atlas layer was last drawn for; `None` after a draw without a kept image.
    layers: Vec<Option<Drawn>>,
    /// The light each atlas layer was last given to.
    owners: Vec<Option<u64>>,
    frame: u64,
    /// Kept images drawn this frame.
    redraws: u32,
    /// The casters asked about in the previous frame and in this one, by key.
    previous: FastMap<InstanceKey, Tracked>,
    current: FastMap<InstanceKey, Tracked>,
    /// This frame's answer per caster: unknown, moving or resting.
    rest: Vec<u8>,
}

/// A layer drawn from a kept image.
pub(super) struct Drawn {
    light: Projection,
    fingerprint: u64,
    /// The moving casters drawn over the image.
    pub movers: Vec<Mover>,
}

/// Where a keyed caster was, and as which mesh.
#[derive(PartialEq, Eq, Hash, Clone, Copy)]
struct Stamp {
    mesh: usize,
    transform: [u32; 16],
}

/// A caster of the previous frame: its place, and the frames it still counts as moving after it last moved.
#[derive(Clone, Copy)]
struct Tracked {
    stamp: Stamp,
    unsettled: u8,
}

/// Frames a caster that moved must stand before a kept image takes it in. A swaying sign or a swinging signal pauses
/// at its turning points: each pause would redraw every image it falls in, once to add it and once to drop it.
const SETTLE: u8 = 120;

/// The nearest lights redraw their moving casters every frame, the others once in [`TURNS`] frames.
const EVERY_FRAME: usize = 16;
const TURNS: u64 = 4;

/// How many kept images a frame draws again before the others wait. Scenery that streams in is in reach of dozens of
/// lamps, and drawing all of their images at once made that frame a long one.
const REDRAWS: u32 = 3;
/// The nearest lights do not wait to lose the shadow of something that is gone.
const NEAREST: usize = 8;

const UNKNOWN: u8 = 0;
const MOVING: u8 = 1;
const RESTING: u8 = 2;

struct Entry {
    image: Option<Image>,
    fingerprint: u64,
    /// The hashes of the casters in the image, sorted.
    casters: Vec<u64>,
    seen: u64,
}

/// What a frame does with one still light's kept image.
pub(super) struct Kept {
    pub image: Image,
    /// The image does not hold these static casters yet and must be drawn.
    pub stale: bool,
}

impl LampCache {
    /// Starts a frame with `layers` atlas layers of `resolution` and `casters` casters.
    pub fn begin(&mut self, layers: usize, resolution: u32, casters: usize) {
        self.frame += 1;
        self.redraws = 0;
        std::mem::swap(&mut self.previous, &mut self.current);
        self.current.clear();
        self.rest.clear();
        self.rest.resize(casters, UNKNOWN);
        self.layers.resize_with(layers, || None);
        self.owners.resize(layers, None);
        if self.free.first().is_some_and(|image| image.view.texture().width() != resolution) {
            self.free.clear();
        }
    }

    /// The atlas layer of each of `lights`, at most as many as there are layers. A light keeps its layer while others
    /// come and go or pass it in the order of distance: with another layer its map would have to be made again.
    pub fn places<'a>(&mut self, lights: impl Iterator<Item = &'a LocalLight>) -> Vec<usize> {
        let build = foldhash::fast::FixedState::default();
        let keys: Vec<_> = lights
            .map(|l| {
                let [x, y, z] = l.position;
                let [a, b, c] = l.direction;
                build.hash_one([x, y, z, a, b, c, l.range, l.outer_cos].map(f32::to_bits))
            })
            .collect();
        let mut free: Vec<_> = (0..self.owners.len()).rev().collect();
        let mut places: Vec<_> = keys
            .iter()
            .map(|key| {
                let at = free.iter().position(|&layer| self.owners[layer] == Some(*key))?;
                Some(free.remove(at))
            })
            .collect();
        for (place, key) in places.iter_mut().zip(&keys).filter(|(place, _)| place.is_none()) {
            let layer = free.pop().expect("no more lights than layers");
            self.owners[layer] = Some(*key);
            *place = Some(layer);
        }
        places.into_iter().flatten().collect()
    }

    /// Whether the light with this projection had it in the previous frame too. Notes the light as seen.
    pub fn still(&mut self, projection: Projection) -> bool {
        let frame = self.frame;
        let entry = self.entries.entry(projection).or_insert(Entry {
            image: None,
            fingerprint: 0,
            casters: Vec::new(),
            seen: 0,
        });
        // Zero is "never": frames count from one.
        let still = entry.seen != 0 && entry.seen + 1 == frame;
        entry.seen = frame;
        still
    }

    /// Whether caster `index` is where a still light's frame found it in the previous frame, as the same mesh. Only
    /// the casters a still light selects are ever asked about, so one is first known to rest in the second frame
    /// that asks, and one that was seen moving after [`SETTLE`] frames. The answer only sorts casters into kept and redrawn; the kept image's fingerprint names what it
    /// holds exactly.
    pub fn resting(&mut self, index: usize, casters: &[Instance]) -> bool {
        if self.rest[index] != UNKNOWN {
            return self.rest[index] == RESTING;
        }
        let caster = &casters[index];
        let stamp = Stamp { mesh: caster.mesh.raw(), transform: caster.transform.to_cols_array().map(f32::to_bits) };
        let key = match caster.key.is_transient() {
            false => caster.key,
            true if caster.owner_key.is_transient() => {
                self.rest[index] = MOVING;
                return false;
            }
            // The parts of a prop share their placement's key: each is known by where it stands.
            true => InstanceKey(foldhash::fast::FixedState::default().hash_one((caster.owner_key, stamp))),
        };
        let previous = self.previous.get(&key);
        let unsettled = match previous {
            Some(tracked) if tracked.stamp == stamp => tracked.unsettled.saturating_sub(1),
            Some(_) => SETTLE,
            None => 0,
        };
        let resting = previous.is_some() && unsettled == 0;
        self.current.insert(key, Tracked { stamp, unsettled });
        self.rest[index] = match resting {
            true => RESTING,
            false => MOVING,
        };
        resting
    }

    /// The fingerprint of the kept image that the light in `slot` shows this frame: `fingerprint`, which names the
    /// resting casters `fixed`, or that of the image it has when others are drawn first. The casters that image lacks
    /// then go from `fixed` to `moving`, to be drawn over it; one that is gone stays in it until its turn.
    pub fn turn(
        &mut self,
        (slot, projection): (usize, Projection),
        fingerprint: u64,
        hash: impl Fn(usize) -> u64,
        fixed: &mut Vec<usize>,
        moving: &mut Vec<usize>,
    ) -> u64 {
        let Some(entry) = self.entries.get(&projection).filter(|e| e.image.is_some()) else { return fingerprint };
        if entry.fingerprint == fingerprint {
            return fingerprint;
        }
        let held = |index: &usize| entry.casters.binary_search(&hash(*index)).is_ok();
        let gone = fixed.iter().filter(|index| held(index)).count() < entry.casters.len();
        if self.redraws < REDRAWS || (gone && slot < NEAREST) {
            return fingerprint;
        }
        moving.extend(fixed.extract_if(.., |index| !held(index)));
        moving.sort_unstable();
        entry.fingerprint
    }

    /// The kept image of a still light for the static casters `fingerprint` names, whose hashes are `casters`.
    pub fn kept(
        &mut self,
        (device, restore): (&wgpu::Device, &Restore),
        resolution: u32,
        projection: Projection,
        fingerprint: u64,
        casters: impl Iterator<Item = u64>,
    ) -> Kept {
        let entry = self.entries.get_mut(&projection).expect("a still light was seen this frame");
        let sized = entry.image.as_ref().is_some_and(|image| image.view.texture().width() == resolution);
        if !sized {
            entry.image = Some(self.free.pop().unwrap_or_else(|| restore.image(device, resolution)));
        }
        let stale = !sized || entry.fingerprint != fingerprint;
        if stale {
            self.redraws += 1;
            entry.fingerprint = fingerprint;
            entry.casters.clear();
            entry.casters.extend(casters);
            entry.casters.sort_unstable();
        }
        Kept { image: entry.image.clone().expect("the image was just kept"), stale }
    }

    /// What atlas layer `layer` shows over this light's kept image, `None` when it was drawn for another light or
    /// other static casters.
    pub fn drawn(&self, layer: usize, projection: Projection, fingerprint: u64) -> Option<&Drawn> {
        self.layers[layer].as_ref().filter(|d| d.light == projection && d.fingerprint == fingerprint)
    }

    /// Whether the light in `slot`, beyond the nearest [`EVERY_FRAME`], waits with its moving casters: its layer shows
    /// the same light and static casters, and the frame is not its turn.
    pub fn waits(&self, (slot, layer): (usize, usize), projection: Projection, fingerprint: u64) -> bool {
        slot >= EVERY_FRAME
            && self.drawn(layer, projection, fingerprint).is_some()
            && !(self.frame + layer as u64).is_multiple_of(TURNS)
    }

    /// Records that `layer` now holds this light's kept image with `movers` drawn over it.
    pub fn set_drawn(&mut self, layer: usize, light: Projection, fingerprint: u64, movers: Vec<Mover>) {
        self.layers[layer] = Some(Drawn { light, fingerprint, movers });
    }

    /// Records that `layer` was drawn without a kept image.
    pub fn clear_drawn(&mut self, layer: usize) {
        self.layers[layer] = None;
    }

    /// Ends a frame: the images of the lights it did not see wait for the next light, at most one per layer.
    pub fn end(&mut self) {
        let frame = self.frame;
        let free = &mut self.free;
        let spare = self.layers.len();
        self.entries.retain(|_, entry| {
            if entry.seen == frame {
                return true;
            }
            if let Some(image) = entry.image.take().filter(|_| free.len() < spare) {
                free.push(image);
            }
            false
        });
    }

    /// Kept images drawn this frame.
    pub fn redraws(&self) -> u32 {
        self.redraws
    }

    /// Kept depth storage in MiB.
    pub fn mib(&self) -> u32 {
        let kept = self.entries.values().filter_map(|entry| entry.image.as_ref()).chain(&self.free);
        kept.map(|image| image.view.texture().width().pow(2) * 4 / (1024 * 1024)).sum()
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use blackbox_gfx::MeshHandle;
    use glam::{Mat4, Vec3};

    #[test]
    fn a_caster_that_moved_settles_before_it_rests() {
        let mut cache = LampCache::default();
        let mut ask = |x: f32| {
            let placed = Mat4::from_translation(Vec3::X * x);
            let caster = Instance { key: InstanceKey(7), ..Instance::new(MeshHandle::from_raw(1), placed) };
            cache.begin(1, 64, 1);
            cache.resting(0, &[caster])
        };
        assert!(!ask(0.0), "unknown at first");
        assert!(ask(0.0), "never seen moving: rests in the second frame");
        assert!(!ask(1.0), "moved");
        // A pause shorter than the settling time does not count as rest.
        assert!((0..SETTLE - 1).all(|_| !ask(1.0)));
        assert!(ask(1.0), "settled");
    }

    #[test]
    fn only_far_lights_wait_and_only_with_the_same_scene_in_their_layer() {
        let mut cache = LampCache::default();
        let light: Projection = [1; 16];
        let mut drawn = [0; 2];
        for _ in 0..16 {
            cache.begin(EVERY_FRAME + 1, 64, 0);
            for (count, layer) in drawn.iter_mut().zip([0, EVERY_FRAME]) {
                if !cache.waits((layer, layer), light, 5) {
                    cache.set_drawn(layer, light, 5, Vec::new());
                    *count += 1;
                }
            }
        }
        // The far light is drawn when it is new and then on its turns.
        assert!(drawn[0] == 16 && (4..=5).contains(&drawn[1]), "{drawn:?}");
        assert!((0..8).all(|_| {
            cache.begin(EVERY_FRAME + 1, 64, 0);
            !cache.waits((EVERY_FRAME, EVERY_FRAME), light, 6) && !cache.waits((EVERY_FRAME, EVERY_FRAME), [2; 16], 5)
        }));
    }

    #[test]
    fn a_light_keeps_its_layer_while_others_come_and_go() {
        let light = |x: f32| LocalLight {
            position: [x, 0.0, 5.0],
            range: 10.0,
            direction: [0.0, 0.0, -1.0],
            outer_cos: 0.2,
            inner_cos: 0.7,
            color: [1.0; 3],
            casts_shadow: true,
            shadow_exclude: None,
            upper_plane: None,
        };
        let mut cache = LampCache::default();
        cache.begin(3, 64, 0);
        let first = cache.places([light(1.0), light(2.0), light(3.0)].iter());
        let next = cache.places([light(3.0), light(4.0), light(1.0)].iter());
        assert_eq!([next[0], next[2]], [first[2], first[0]]);
        assert_eq!(next[1], first[1], "the light that left makes room");
        // Two lamps in one place still get a layer each.
        let twins = cache.places([light(3.0), light(3.0)].iter());
        assert_ne!(twins[0], twins[1]);
    }
}
