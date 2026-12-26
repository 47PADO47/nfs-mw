//! Moving Carbon's data into this world: its sections take the numbers from [`JOINED`] on, and everything with a place in
//! the world moves by the offset of its [`Part`]: a section and all it holds with the part that lists it. Map space is (x, y, height); physics space is (-y, height, x).

use std::sync::LazyLock;

use blackbox_attrib::vlt_hash;
use blackbox_collision::CollisionPack;
use blackbox_scenery::{ObjectSpawner, ScenerySection};
use blackbox_streaming::visible::{Boundary, DrivableSection, JOINED, LoadingSection};
use blackbox_streaming::{StreamingSection, VisibleSections};

use super::part::{self, Part};
use super::walls;

/// Keeps Carbon's scenery overrides apart from this game's: both number them from 0 in 16 bits.
pub const OVERRIDES: u16 = 0x8000;
/// Keeps Carbon's placements apart from this game's: both number them from 0, and the world knows a prop by that number.
/// The bits above it are the world's own, for props without a placement and for pieces.
pub const PLACEMENTS: u32 = 0x4000_0000;
/// A scenery group nothing switches on, for the collision over Rockport.
pub const NO_GROUP: u16 = 0x7FFF;

pub fn moved(p: [f32; 3]) -> [f32; 3] {
    let by = Part::at([p[0], p[1]]).offset();
    [p[0] + by[0], p[1] + by[1], p[2] + by[2]]
}

/// A point of map space in physics space.
pub fn to_physics([x, y, height]: [f32; 3]) -> [f32; 3] {
    [-y, height, x]
}

/// A point of physics space in map space.
pub fn to_map([x, y, z]: [f32; 3]) -> [f32; 3] {
    [z, -x, y]
}

fn moved_flat(p: [f32; 2]) -> [f32; 2] {
    let [x, y, _] = moved([p[0], p[1], 0.0]);
    [x, y]
}

pub fn number(own: i16) -> i16 {
    own + JOINED
}

fn by(p: [f32; 3], part: Part) -> [f32; 3] {
    let by = part.offset();
    [p[0] + by[0], p[1] + by[1], p[2] + by[2]]
}

pub fn section(mut section: StreamingSection, part: Part) -> StreamingSection {
    section.number = number(section.number);
    section.name = format!("+{}", section.name);
    if section.is_spatial() {
        let [x, y, _] = by([section.center[0], section.center[1], 0.0], part);
        section.center = [x, y];
    }
    section
}

pub fn boundary(boundary: Boundary) -> Boundary {
    let mut points = boundary.points.into_iter().map(moved_flat).collect();
    if Part::at(boundary.centre) == Part::Canyon {
        part::cut_zone(&mut points);
    }
    let corner = |start: f32, pick: fn(f32, f32) -> f32| [0, 1].map(|i| points.iter().map(|p| p[i]).fold(start, pick));
    Boundary {
        section: number(boundary.section),
        panorama: boundary.panorama,
        bbox_min: corner(f32::INFINITY, f32::min),
        bbox_max: corner(f32::NEG_INFINITY, f32::max),
        centre: moved_flat(boundary.centre),
        points,
    }
}

fn numbers(own: Vec<i16>) -> Vec<i16> {
    own.into_iter().map(number).collect()
}

/// `visible` with this world's numbers and places.
pub fn zones(visible: VisibleSections) -> VisibleSections {
    VisibleSections {
        lod_offset: visible.lod_offset,
        region: numbers(visible.region),
        boundaries: visible.boundaries.into_iter().map(boundary).collect(),
        drivable: visible
            .drivable
            .into_iter()
            .map(|d| DrivableSection { section: number(d.section), visible: numbers(d.visible) })
            .collect(),
        loading: visible
            .loading
            .into_iter()
            .map(|l| LoadingSection { drivable: numbers(l.drivable), extra: numbers(l.extra), ..l })
            .collect(),
    }
}

/// The flag that keeps a placement out of every view (`docs/specs/scenery-visibility.md`).
pub const HIDDEN: u32 = 0x10;

/// Moves the scenery of a section that belongs to `part`. Much of it stands at the origin of the map, with its place in its
/// vertices.
pub fn scenery(section: &mut ScenerySection, part: Part) {
    section.section_number += JOINED as u32;
    let barrier: Vec<bool> = section.infos.iter().map(walls::is_barrier).collect();
    walls::rebuild(&mut section.infos);
    for instance in &mut section.instances {
        instance.position = by(instance.position, part);
        instance.bbox_min = by(instance.bbox_min, part);
        instance.bbox_max = by(instance.bbox_max, part);
        if usize::try_from(instance.info_index).is_ok_and(|info| barrier.get(info) == Some(&true)) {
            walls::hide(instance);
        }
    }
    for hook in &mut section.override_hooks {
        hook.override_index |= OVERRIDES;
    }
}

pub fn spawner(spawner: &mut ObjectSpawner, part: Part) {
    spawner.position = to_physics(by(to_map(spawner.position), part));
    spawner.override_index |= u32::from(OVERRIDES);
    spawner.unique_id |= PLACEMENTS;
}

/// Moves the collision of a section that belongs to `part`. Its hills go on over land that is Rockport's: only what stands
/// where the part is driven is felt.
pub fn collision(pack: &mut CollisionPack, part: Part) {
    pack.section += JOINED as u32;
    for instance in &mut pack.instances {
        // World to local: the moved world point is taken back before the transform.
        instance.translation = instance.to_local(to_physics(part.offset()).map(|v| -v));
        let [x, y, _] = to_map(instance.position());
        instance.group = match (part.is_felt_at([x, y]), instance.group) {
            (false, _) => NO_GROUP,
            (true, 0) => 0,
            (true, own) => walls::group(own),
        };
    }
    let surfaces = pack.articles.iter_mut().flat_map(|article| &mut article.surfaces);
    surfaces.for_each(|surface| *surface = known_surface(*surface));
}

/// Carbon's surfaces that this game has no rules for, and the ones of its own they drive like. A car on a surface the game
/// does not take for a road keeps the height of the last road it was on, and is put back when it is far below that.
/// The hash is that of a name that is not known: most of Palmont's streets.
static SURFACES: LazyLock<[[u32; 2]; 3]> = LazyLock::new(|| {
    let asphalt = vlt_hash("asphalt");
    [[vlt_hash("asphalt_drift"), asphalt], [vlt_hash("gravel_drift"), vlt_hash("gravel")], [0x3518_7254, asphalt]]
});

fn known_surface(own: u32) -> u32 {
    SURFACES.iter().find(|[theirs, _]| *theirs == own).map_or(own, |[_, ours]| *ours)
}

#[cfg(test)]
mod tests {
    use blackbox_collision::Instance;

    use super::*;

    /// An instance of no size at a place of Carbon's own map, not turned.
    fn standing(own: [f32; 3], group: u16) -> Instance {
        Instance {
            row_x: [1.0, 0.0, 0.0],
            half_width: 1.0,
            row_z: [0.0, 0.0, 1.0],
            half_length: 1.0,
            translation: to_physics(own).map(|v| -v),
            radius: 1.0,
            half_height: 1.0,
            iter_stamp: 0,
            flags: 0,
            group,
            article: 0,
        }
    }

    #[test]
    fn the_canyons_hills_over_rockport_are_not_felt() {
        // The bend where the exit comes in, and a hill that lies across Rockport's west highway.
        let instances = vec![standing([744.0, 11_721.0, 227.0], 0), standing([1414.0, 12_063.0, 197.0], 0)];
        let mut pack = CollisionPack { section: 1935, instances, articles: Vec::new(), objects: vec![] };
        collision(&mut pack, Part::Canyon);
        assert_eq!([pack.instances[0].group, pack.instances[1].group], [0, NO_GROUP]);
    }

    #[test]
    fn a_road_of_carbons_is_a_road_here() {
        assert_eq!(vlt_hash("asphalt_drift"), 0x6D30_229B);
        assert_eq!(known_surface(0x6D30_229B), vlt_hash("asphalt"));
        assert_eq!(known_surface(vlt_hash("concrete")), vlt_hash("concrete"));
    }

    #[test]
    fn a_moved_collision_instance_stands_at_its_offset() {
        let instance = Instance {
            row_x: [0.0, 0.0, 1.0],
            row_z: [-1.0, 0.0, 0.0],
            translation: [4.0, -2.0, 7.0],
            ..standing([0.0; 3], 3)
        };
        let before = instance.position();
        let mut pack = CollisionPack { section: 101, instances: vec![instance], articles: Vec::new(), objects: vec![] };
        collision(&mut pack, Part::City);
        let after = pack.instances[0].position();
        let offset = to_physics(Part::City.offset());
        for axis in 0..3 {
            assert!((after[axis] - before[axis] - offset[axis]).abs() < 1e-2, "{before:?} {after:?}");
        }
        assert_eq!((pack.section, pack.instances[0].group), (10_101, walls::group(3)));
    }
}
