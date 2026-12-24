//! The road between the two cities (`docs/specs/carbon-world.md`, "The road between the cities"): an exit from Rockport's
//! west highway that leads through a tunnel to the foot of one of Carbon's canyons, that canyon's own road, and a bridge from
//! its end to Palmont. The exit and the bridge are in neither game: their models, collision, zones and roads are made here.

mod clear;
mod cut;
mod cutting;
mod feet;
mod ground;
mod lamps;
mod line;
mod mesh;
mod model;
mod road;
mod routes;
mod shore;
mod traffic;
mod tunnel;
mod way;
mod zones;

use anyhow::Result;
use blackbox_collision::CollisionPack;
use blackbox_scenery::ScenerySection;
use blackbox_solid::Solid;
use blackbox_streaming::StreamingSection;

pub use clear::{clear, collision as clear_collision};
use routes::{bridge, exit, roads};
pub use traffic::join as join_roads;
pub use tunnel::track_zone;
pub use zones::{Numbers, join as join_zones};

/// Everything a section made here holds.
pub struct Bridge {
    pub section: StreamingSection,
    pub solids: Vec<Solid>,
    pub scenery: ScenerySection,
    pub collision: Option<CollisionPack>,
}

impl Bridge {
    /// The exit and the bridge as section `number`.
    pub fn build(number: i16) -> Result<Self> {
        let (solids, scenery) = model::build(number as u32);
        let line = &bridge().line;
        let middle = line.at(line.length / 2.0).position;
        let section = made("+BRIDGE", number, [middle[0], middle[1]], line.length / 2.0);
        Ok(Self { section, solids, scenery, collision: Some(ground::build(number as u32)?) })
    }

    /// The side of the canyon's last hill as section `number`: it is drawn where that hill is and nowhere else.
    pub fn hill(number: i16) -> Self {
        let (solids, scenery) = model::hill(number as u32);
        let section = made("+HILL", number, shore::HILL_MIDDLE, shore::HILL_RADIUS);
        Self { section, solids, scenery, collision: None }
    }
}

/// A section with no file behind it.
fn made(name: &str, number: i16, center: [f32; 2], radius: f32) -> StreamingSection {
    StreamingSection {
        name: name.into(),
        number,
        file_type: 0,
        file_offset: 0,
        size: 0,
        compressed_size: 0,
        perm_size: 0,
        priority: 0,
        center,
        radius,
        checksum: 0,
    }
}
