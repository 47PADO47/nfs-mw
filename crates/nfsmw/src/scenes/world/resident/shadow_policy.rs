//! Content categories independent of colour visibility and renderer material families.

/// Name prefixes of models that shade nothing: skylines and other stand-ins for what is far away, the sky and the
/// authored shadow cards. A stand-in stays loaded where the view does not draw it, and the real buildings cast already.
const NO_CASTERS: [&str; 6] = ["PAN_", "PANORAMA", "STADIUMLOD", "SKY", "SHD_", "SHADOW_"];

pub(super) fn casts_sun(name: &str) -> bool {
    let upper = name.to_ascii_uppercase();
    !NO_CASTERS.iter().any(|prefix| upper.starts_with(prefix))
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn background_art_is_not_a_physical_occluder() {
        for name in [
            "PAN_ISLAND_1A_08",
            "PAN_Island_1a_08",
            "PAN_CT_TERRAINA_02",
            "Panorama_City",
            "Panorama_TC_EastPark",
            "StadiumLOD_DEINST1_R97",
            "SKYDOME",
            "SHD_ROAD",
            "SHADOW_TUNNEL",
        ] {
            assert!(!casts_sun(name), "{name}");
        }
        for name in ["TRN_CT_ROAD", "TRN_CT_TERRAIN", "XT_CT_FALLTREES", "BLD_WAREHOUSE", "PROP_BIN"] {
            assert!(casts_sun(name), "{name}");
        }
    }
}
