//! Reading Carbon's sections as this world's.

use std::collections::{HashMap, HashSet};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;
use std::sync::{Arc, Mutex, PoisonError};

use anyhow::{Context, Result};
use blackbox_collision::CollisionPack;
use blackbox_roads::HeightField;
use blackbox_streaming::StreamingSection;

use super::bridge::{self, Bridge};
use super::part::Part;
use super::{backdrop, backs, breakers, heights, model, parked, place, props, walls};
use crate::world::SectionData;
use crate::world::section::{Format, parse_with};

/// The models of Carbon's sky, which would take the place of this game's in the shared sets, and those of the elevated
/// railway, which are not.
const SKY: &str = "SKY";
const RAILWAY: &str = "SKYTRAIN";

/// The sections Carbon adds to the world index, by index.
pub struct CarbonSections {
    /// Index of the first of them in `WorldIndex::sections`.
    first: usize,
    sections: Vec<StreamingSection>,
    /// The numbers of those that belong to the canyon.
    canyon: HashSet<i16>,
    collision: HashMap<i16, CollisionPack>,
    stream: PathBuf,
    /// Made here, not read: the last of them.
    made: Vec<Bridge>,
    /// The keys of the collections the placements of the breakers take (`breakers/`).
    breakers: HashSet<u32>,
    /// What stands in the sections read so far.
    heights: Arc<HeightField>,
    /// The sections in it.
    noted: Mutex<HashSet<usize>>,
}

impl CarbonSections {
    pub(super) fn new(
        first: usize,
        sections: Vec<StreamingSection>,
        canyon: HashSet<i16>,
        collision: HashMap<i16, CollisionPack>,
        stream: PathBuf,
        made: Vec<Bridge>,
    ) -> Self {
        let (heights, noted) = Default::default();
        Self { first, sections, canyon, collision, stream, made, breakers: HashSet::new(), heights, noted }
    }

    /// The same, with the placements of the breakers taking `adopted`, the keys of Carbon's own collections.
    pub(super) fn with_breakers(self, adopted: HashSet<u32>) -> Self {
        Self { breakers: adopted, ..self }
    }

    /// The floor of the police helicopter, which grows as sections are read.
    pub(super) fn heights(&self) -> Arc<HeightField> {
        self.heights.clone()
    }

    /// Whether section `index` of the world is Carbon's.
    pub fn holds(&self, index: usize) -> bool {
        index >= self.first
    }

    /// Makes room for the exit to Palmont in one of Rockport's sections.
    pub fn clear_rockport(&self, data: &mut SectionData) {
        bridge::clear(data);
        self.clear_collision(&mut data.collision);
    }

    /// The same for the collision of one of them alone.
    pub fn clear_collision(&self, packs: &mut [CollisionPack]) {
        for pack in packs {
            bridge::clear_collision(pack);
        }
    }

    fn section(&self, index: usize) -> Result<&StreamingSection> {
        index.checked_sub(self.first).and_then(|i| self.sections.get(i)).context("no such section of Carbon's")
    }

    /// The section made here with this index.
    fn made(&self, index: usize) -> Option<&Bridge> {
        self.made.get(index.checked_sub(self.first + self.sections.len())?)
    }

    /// The static collision of section `index`.
    pub fn collision(&self, index: usize) -> Result<Vec<CollisionPack>> {
        if let Some(made) = self.made(index) {
            return Ok(made.collision.clone().into_iter().collect());
        }
        Ok(self.collision.get(&self.section(index)?.number).cloned().into_iter().collect())
    }

    /// Reads and parses section `index`, moved into this world.
    pub fn load(&self, index: usize) -> Result<SectionData> {
        if let Some(made) = self.made(index) {
            let data = whole(index, made);
            self.note(&data);
            return Ok(data);
        }
        let section = self.section(index)?;
        let mut bytes = vec![0; section.size as usize];
        let mut file = File::open(&self.stream).with_context(|| format!("opening {}", self.stream.display()))?;
        file.seek(SeekFrom::Start(u64::from(section.file_offset)))?;
        file.read_exact(&mut bytes).with_context(|| format!("reading section {}", section.name))?;
        let format = Format {
            solids: &blackbox_solid::layout::CARBON,
            scenery: &blackbox_scenery::layout::CARBON,
            emitters: false,
        };
        let mut data =
            parse_with(index, &bytes, &format).with_context(|| format!("parsing section {}", section.name))?;
        data.solids.retain(|solid| !solid.name.starts_with(SKY) || solid.name.starts_with(RAILWAY));
        data.solids.retain(|solid| !walls::is_model(&solid.name));
        data.textures.retain(|picture| !walls::PICTURES.contains(&picture.name_hash));
        let part = Part::of(section.number, &self.canyon);
        data.solids.iter_mut().for_each(|s| model::adapt(s, part));
        data.scenery.iter_mut().for_each(|s| place::scenery(s, part));
        data.scenery.iter_mut().for_each(parked::scenery);
        data.solids.iter_mut().for_each(parked::solid);
        data.spawners.iter_mut().for_each(|s| place::spawner(s, part));
        for spawner in &mut data.spawners {
            if !breakers::adopt(&self.breakers, spawner) {
                props::react(spawner);
            }
        }
        data.solids.iter_mut().for_each(|s| backdrop::cut(s, part));
        data.solids.iter_mut().for_each(|s| backs::close(s, part));
        bridge::clear(&mut data);
        data.collision = self.collision(index)?;
        if section.is_spatial() {
            self.note(&data);
        }
        Ok(data)
    }

    /// Adds what stands in a section to the helicopter's floor, the first time it is read.
    fn note(&self, data: &SectionData) {
        if self.noted.lock().unwrap_or_else(PoisonError::into_inner).insert(data.index) {
            self.heights.add(heights::of(data));
        }
    }
}

fn whole(index: usize, made: &Bridge) -> SectionData {
    SectionData {
        index,
        shared: false,
        solids: made.solids.clone(),
        textures: Vec::new(),
        decoded: Vec::new(),
        finer: Vec::new(),
        anims: Vec::new(),
        scrolls: Vec::new(),
        scenery: vec![made.scenery.clone()],
        spawners: Vec::new(),
        emitters: Vec::new(),
        collision: made.collision.clone().into_iter().collect(),
        prepared: None,
    }
}
