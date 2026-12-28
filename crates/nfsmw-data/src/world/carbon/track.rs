//! Carbon's city from its track files: the tables of the zones the free roam city has, moved into this world.

use std::collections::{HashMap, HashSet};

use anyhow::{Context, Result};
use blackbox_collision::{CollisionPack, InstanceRef};
use blackbox_streaming::visible::Boundary;
use blackbox_streaming::{StreamingSection, VisibleSections};
use game_install::GameDir;
use glam::Vec3;

use super::breakers::Breakers;
use super::bridge::{self, Bridge};
use super::part::{self, Part};
use super::source::CarbonSections;
use super::{OFFSET, place};
use crate::world::WorldIndex;

const TRACK: &str = "L5RA";
/// The section with the collision of the whole track; this game keeps each tile's in the tile.
const COLLISION_SECTION: i16 = 2600;
/// The section with the ocean round the city. Few zones list it, as few see the water from the streets; here the sky below
/// the horizon would show instead.
const OCEAN_SECTION: i16 = 999;

/// Carbon's city, ready to join.
pub struct CarbonCity {
    /// In this world's numbers and places. The file ranges are those of Carbon's stream file.
    pub sections: Vec<StreamingSection>,
    pub visible: VisibleSections,
    /// The numbers of the sections that belong to the canyon.
    pub canyon: HashSet<i16>,
    /// The network of each part.
    pub roads: Option<[blackbox_roads::RoadNetwork; Part::ALL.len()]>,
    pub prop_bounds: Vec<blackbox_collision::BoundsSet>,
    pub hierarchies: Vec<blackbox_scenery::ModelHierarchy>,
    /// The static collision by the number of the section it comes with.
    pub collision: HashMap<i16, CollisionPack>,
    pub stream: std::path::PathBuf,
    /// The walls of the city's races, off until one runs (`walls.rs`).
    pub walls: Vec<blackbox_scenery::SceneryGroup>,
    /// The track path zones the police and the cameras read (`zones.rs`).
    pub zones: Vec<blackbox_roads::TrackZone>,
    /// The pursuit breakers' collections, engines and markers (`breakers/`).
    pub breakers: Breakers,
}

impl CarbonCity {
    pub fn load(dir: &GameDir) -> Result<Self> {
        let meta_file = format!("TRACKS/{TRACK}.BUN");
        let stream_file = format!("TRACKS/STREAM{TRACK}.BUN");
        let meta = crate::read_unwrapped(dir, &meta_file)?;
        let sections = blackbox_streaming::read_sections(&meta, &blackbox_streaming::layout::MOST_WANTED)
            .with_context(|| format!("reading the streaming index in {meta_file}"))?;
        let visible = blackbox_streaming::read_visible_sections(&meta, &blackbox_streaming::layout::CARBON_VISIBLE)
            .with_context(|| format!("reading the visible sections in {meta_file}"))?;
        let collision = match sections.iter().find(|s| s.number == COLLISION_SECTION) {
            Some(s) => {
                let bytes = dir.read_range(&stream_file, u64::from(s.file_offset), s.size as usize)?;
                blackbox_collision::read_collision_packs(&bytes).context("reading the collision of the city")?
            }
            None => Vec::new(),
        };
        let roads = blackbox_roads::RoadNetwork::read(&meta)
            .map_err(|e| anyhow::anyhow!("reading the road network in {meta_file}: {e}"))?;
        let prop_bounds = blackbox_collision::read_bounds_sets(&meta).unwrap_or_else(|e| {
            log::warn!("Carbon: its props have no shapes: {e}");
            Vec::new()
        });
        let hierarchies = blackbox_scenery::read_model_hierarchies(
            &meta,
            blackbox_chunk::ids::MODEL_HIERARCHY_TREE,
            blackbox_chunk::ids::MODEL_HIERARCHY,
        )
        .unwrap_or_else(|e| {
            log::warn!("Carbon: its props have no parts: {e}");
            Vec::new()
        })
        .into_iter()
        .map(super::pieces::hide)
        .collect();
        let canyon: HashSet<i16> = part::canyon_sections(&visible).into_iter().map(place::number).collect();
        let (visible, listed) = city_zones(visible);
        let elsewhere = |s: &StreamingSection| !listed.keep.contains(&s.number) && listed.all.contains(&s.number);
        let sections: Vec<_> = sections
            .into_iter()
            .filter(|s| match s.is_spatial() {
                true => listed.keep.contains(&s.number),
                // A shared set no zone lists is always loaded.
                false => s.number != COLLISION_SECTION && !elsewhere(s),
            })
            .map(|s| {
                let part = Part::of(place::number(s.number), &canyon);
                place::section(s, part)
            })
            .collect();
        let kept: HashSet<i16> = sections.iter().map(|s| s.number).collect();
        // A pack has the number of its zone; the tile that stands there has that of the zone's far section.
        let numbering = visible.numbering();
        let collision = collision
            .into_iter()
            .map(|mut pack| {
                let number = numbering.far_of(place::number(pack.section as i16));
                place::collision(&mut pack, Part::of(number, &canyon));
                (number, pack)
            })
            .filter(|(number, _)| kept.contains(number))
            .collect();
        let roads = roads.map(|net| {
            let offset = |part: Part| Vec3::from_array(place::to_physics(part.offset()));
            Part::ALL.map(|part| net.part(|p| part.drives([p.z, -p.x]), offset(part)))
        });
        let stream = dir.resolve(&stream_file).with_context(|| format!("{stream_file} is missing"))?.to_path_buf();
        let zones = super::zones::read(&meta);
        let walls = super::walls::read(&meta).unwrap_or_else(|e| {
            log::warn!("Carbon: its races have no walls: {e:#}");
            Vec::new()
        });
        let breakers = Breakers::load(dir, &meta).unwrap_or_else(|e| {
            log::warn!("Carbon: its pursuit breakers stay as its other props: {e:#}");
            Breakers::default()
        });
        let city = Self {
            sections,
            visible,
            canyon,
            roads,
            prop_bounds,
            hierarchies,
            collision,
            stream,
            walls,
            zones,
            breakers,
        };
        log::info!(
            "Carbon: {} sections, {} zones, {} collision packs, {} roads' segments, {} MB of shared sets",
            city.sections.len(),
            city.visible.drivable.len(),
            city.collision.len(),
            city.roads.iter().flatten().map(|net| net.segments.len()).sum::<usize>(),
            city.sections.iter().filter(|s| !s.is_spatial()).map(|s| u64::from(s.size)).sum::<u64>() >> 20,
        );
        Ok(city)
    }
}

/// The section numbers the zones name.
struct Listed {
    /// By any zone of the track.
    all: HashSet<i16>,
    /// By the zones that stay.
    keep: HashSet<i16>,
}

/// The zones of the city alone, moved into this world, and what they and the rest list in Carbon's own numbers.
fn city_zones(mut visible: VisibleSections) -> (VisibleSections, Listed) {
    let all = listed(&visible);
    let numbering = visible.numbering();
    let zone_in = |b: &Boundary| numbering.is_drivable(b.section) && part::joined(b.centre);
    let zones: HashSet<i16> = visible.boundaries.iter().filter(|b| zone_in(b)).map(|b| b.section).collect();
    visible.region.retain(|s| zones.contains(s));
    // Where Carbon's race in the canyon ends the list ends too. The game stays in the old zone where the new one is not in it.
    let canyon = visible.boundaries.iter().filter(|b| zone_in(b) && Part::Canyon.holds(b.centre)).map(|b| b.section);
    let unlisted: Vec<i16> = canyon.filter(|s| !visible.region.contains(s)).collect();
    log::info!("Carbon: zones of the canyon that its region left out: {unlisted:?}");
    visible.region.extend(unlisted);
    visible.drivable.retain(|d| zones.contains(&d.section));
    visible.loading.retain(|l| l.drivable.iter().any(|d| zones.contains(d)));
    let dry = visible.drivable.iter_mut().filter(|d| !d.visible.contains(&OCEAN_SECTION));
    let dry = dry.map(|d| d.visible.push(OCEAN_SECTION)).count();
    log::info!("Carbon: {dry} of {} zones did not list the ocean", zones.len());
    let keep = listed(&visible);
    visible.boundaries.retain(|b| keep.contains(&b.section));
    (place::zones(visible), Listed { all, keep })
}

fn listed(visible: &VisibleSections) -> HashSet<i16> {
    let numbering = visible.numbering();
    let zones = visible.drivable.iter().flat_map(|d| d.visible.iter().copied().chain([d.section]));
    let extra = visible.loading.iter().flat_map(|l| &l.extra).flat_map(|&s| match numbering.is_drivable(s) {
        true => vec![s, numbering.far_of(s)],
        false => vec![s],
    });
    zones.chain(extra).collect()
}

impl WorldIndex {
    /// Appends Carbon's city to this one's tables and returns what reads its sections. The indices, numbers and places of
    /// the city that is here do not change.
    pub fn join(&mut self, city: CarbonCity) -> Result<CarbonSections> {
        let first = self.sections.len();
        let own_segments = self.road_network.as_ref().map_or(0, |net| net.segments.len());
        let own_zones = self.track_zones.as_ref().map_or(0, |zones| zones.zones.len());
        if let Some(grid) = self.collision_grid.as_mut() {
            grow_grid(grid, &city.collision)?;
        }
        match (self.road_network.as_mut(), city.roads) {
            (Some(net), Some(parts)) => {
                for mut roads in parts {
                    super::roads::unnamed(&mut roads);
                    super::roads::close(&mut roads);
                    net.append(roads).map_err(|e| anyhow::anyhow!("joining the roads: {e}"))?;
                }
            }
            _ => log::warn!("Carbon: its roads are not joined"),
        }
        self.override_groups.extend(blackbox_scenery::override_group_numbers(&city.walls));
        self.scenery_groups.extend(city.walls);
        let adopted = city.breakers.adopted();
        super::breakers::join(self, city.breakers);
        let mut zones = city.zones;
        zones.extend(bridge::track_zones());
        super::zones::join(&mut self.track_zones, zones);
        self.visible.region.extend(city.visible.region);
        // First: the canyon lies in land that belongs to Rockport's zones too, and the first zone that holds a place has it.
        self.visible.boundaries.splice(0..0, city.visible.boundaries);
        self.visible.drivable.extend(city.visible.drivable);
        self.visible.loading.extend(city.visible.loading);
        // An object both games have keeps this game's shape and parts.
        let shapes: HashSet<u32> = self.prop_bounds.iter().map(|b| b.name_hash).collect();
        self.prop_bounds.extend(city.prop_bounds.into_iter().filter(|b| !shapes.contains(&b.name_hash)));
        let parts: HashSet<u32> = self.model_hierarchies.iter().map(|h| h.name_hash).collect();
        self.model_hierarchies.extend(city.hierarchies.into_iter().filter(|h| !parts.contains(&h.name_hash)));
        let mut collision = city.collision;
        for pack in collision.values_mut() {
            bridge::clear_collision(pack);
        }
        self.sections.extend(city.sections.iter().cloned());
        let numbers = bridge::Numbers::free(&self.visible, |n| self.sections.iter().any(|s| s.number == n))
            .context("no section numbers are left for the roads between the cities")?;
        let numbering = self.visible.numbering();
        let made = vec![
            Bridge::build(numbering.far_of(numbers.bridge))?,
            Bridge::hill(numbering.far_of(numbers.tunnel)),
            Bridge::crest(numbering.far_of(numbers.crest)),
            Bridge::shore(numbering.far_of(numbers.shore)),
        ];
        if let Some(grid) = self.collision_grid.as_mut() {
            let pack = |made: &Bridge| Some((made.section.number, made.collision.clone()?));
            let packs = made.iter().filter_map(pack).collect();
            grow_grid(grid, &packs)?;
        }
        bridge::join_zones(&mut self.visible, numbers);
        if let Some(net) = self.road_network.as_mut() {
            bridge::join_roads(net)?;
        }
        if let (Some(net), Some(zones)) = (&self.road_network, &self.track_zones) {
            self.sheltered_roads = super::shelter::roads(net, own_segments, &zones.zones[own_zones..]);
        }
        self.sections.extend(made.iter().map(|made| made.section.clone()));
        log::info!("Carbon: joined at ({:.0}, {:.0}), sections from {first}", OFFSET[0], OFFSET[1]);
        let sections = CarbonSections::new(first, city.sections, city.canyon, collision, city.stream, made);
        self.joined_heights = Some(sections.heights());
        Ok(sections.with_breakers(adopted))
    }
}

/// Grows the grid over `packs` and lists their instances in it. Carbon's own grid file is not read: it lists only a few
/// instances, and each pack says where its instances are. What nothing switches on stays out.
fn grow_grid(grid: &mut blackbox_collision::Grid, packs: &HashMap<i16, CollisionPack>) -> Result<()> {
    let boxes: Vec<_> = packs
        .values()
        .flat_map(|pack| {
            pack.instances.iter().enumerate().filter(|(_, i)| i.group != place::NO_GROUP).filter_map(
                |(index, instance)| {
                    let at = InstanceRef::new(u16::try_from(pack.section).ok()?, u16::try_from(index).ok()?);
                    let (c, r) = (instance.position(), instance.broad_radius());
                    Some((at, [c[0] - r, c[2] - r], [c[0] + r, c[2] + r]))
                },
            )
        })
        .collect();
    let low = boxes.iter().fold([f32::INFINITY; 2], |l, b| [l[0].min(b.1[0]), l[1].min(b.1[1])]);
    let high = boxes.iter().fold([f32::NEG_INFINITY; 2], |h, b| [h[0].max(b.2[0]), h[1].max(b.2[1])]);
    if low[0] > high[0] {
        return Ok(());
    }
    *grid = grid.grown(low, high).with_context(|| format!("no collision grid covers {low:?} to {high:?}"))?;
    for (at, low, high) in boxes {
        grid.add(at, low, high);
    }
    Ok(())
}
