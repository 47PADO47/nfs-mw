//! What the roads made here are paved with: the surfaces of the roads they go on from, in their games' own textures.

/// The textures of a surface: its diffuse, normal and gloss map. Carbon's roads have their gloss in the diffuse.
pub type Textures = [&'static str; 3];

/// A strip of a surface along the right of a road's middle. The left has the same, mirrored.
pub struct Strip {
    /// Where it begins and ends, metres from the middle.
    pub across: [f32; 2],
    /// The places in the texture there.
    pub u: [f32; 2],
    pub textures: Textures,
}

pub struct Surface {
    pub strips: &'static [Strip],
    /// The metres one repeat of its textures takes along the road.
    pub repeat: f32,
}

const fn strip(across: [f32; 2], u: [f32; 2], textures: Textures) -> Strip {
    Strip { across, u, textures }
}

const fn asphalt(diffuse: &'static str) -> Textures {
    [diffuse, "TRNS_ALL_LB_PAVEMENTA_NL_01_NORMAL", "TRNS_ALL_LB_PAVEMENTA_NL_01_SPEC"]
}

const fn carbon(diffuse: &'static str, normal: &'static str) -> Textures {
    [diffuse, normal, diffuse]
}

// The line of every texture is on the side where its u is 0.
const PLAIN: Textures = asphalt("TRNS_ALL_LB_PAVEMENTA_NL_01");
const WHITE: Textures = asphalt("TRNS_ALL_LB_PAVEMENTA_WL_01");
const YELLOW: Textures = asphalt("TRNS_ALL_LA_PAVEMENTA_YL_01");
const CITY_YELLOW: Textures = carbon("TRN_PAVA_YL_01_D", "TRN_PAVA_YL_01_N");
const CITY_DASHED: Textures = carbon("TRN_PAVA_WD_01_D", "TRN_PAVA_WD_01_N");
const CITY_WHITE: Textures = carbon("TRN_PAVA_WL_01_D", "TRN_PAVA_WL_01_N");
const CONCRETE: Textures = carbon("TRN_CDCONCHORIZCUT_BYBL_01_D", "TRN_CDCONCHORIZCUT_BYBL_01_N");
/// A white line, concrete to about its middle, and gravel.
const VERGE: Textures = carbon("TRT_CONCRETEHORIZCUT_SHALE_02_D", "TRT_CONCRETEHORIZCUT_SHALE_02_N");

/// How far from the middle the line along the edge of a road from Rockport is.
const LINE: f32 = 6.4;

/// Rockport's highway asphalt without a line in the middle, for a road that is still beside the highway.
pub static SLIP_ROAD: Surface = Surface {
    strips: &[
        strip([0.0, 3.0], [0.0, 0.75], PLAIN),
        strip([3.0, LINE], [0.85, 0.0], WHITE),
        strip([LINE, 10.0], [0.0, 0.9], PLAIN),
    ],
    repeat: 42.0,
};

/// The same with a double yellow line in the middle.
pub static HIGHWAY: Surface = Surface {
    strips: &[
        strip([0.0, 3.0], [0.0, 0.75], YELLOW),
        strip([3.0, LINE], [0.85, 0.0], WHITE),
        strip([LINE, 10.0], [0.0, 0.9], PLAIN),
    ],
    repeat: 42.0,
};

/// Palmont's freeways: a double yellow line in the middle, two lanes to each side and a shoulder.
pub static PALMONT: Surface = Surface {
    strips: &[
        strip([0.0, 4.0], [0.0, 1.0], CITY_YELLOW),
        strip([4.0, 8.0], [0.0, 1.0], CITY_DASHED),
        strip([8.0, 12.0], [0.0, 1.0], CITY_WHITE),
    ],
    repeat: 30.0,
};

/// The canyon road, a lane to each side and a verge of gravel, which goes on to the wall where there is more room.
pub static CANYON: Surface = Surface {
    strips: &[
        strip([0.0, 5.0], [0.0, 1.0], CONCRETE),
        strip([5.0, 7.0], [0.0, 1.0], VERGE),
        strip([7.0, 10.0], [1.0, 0.55], VERGE),
    ],
    repeat: 40.0,
};

/// The same road on piers, where nothing grows.
pub static VIADUCT: Surface =
    Surface { strips: &[strip([0.0, 5.0], [0.0, 1.0], CONCRETE), strip([5.0, 7.0], [0.0, 0.45], VERGE)], repeat: 40.0 };
