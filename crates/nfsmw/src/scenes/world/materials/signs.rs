//! Diffuse names on road sign faces. The SGN family also contains billboards, shops, lamps and backs.
//! Keep supports and mixed atlases (e.g. sawhorse timber and its striped board) out of the list.

use blackbox_gfx::Sheeting;

pub(super) fn sheeting(name: &str) -> Sheeting {
    let upper = name.to_ascii_uppercase();
    let name = upper.as_str();
    if name.ends_with("_RETRO_OLD") {
        return Sheeting::Weathered;
    }
    if name.ends_with("_RETRO") || matches!(name, "RPSIGN_CHEV" | "RPSIGN_FWYB") {
        return Sheeting::Standard;
    }
    // A replacement pack keeps the face names but clips them to the texture pack's name field.
    let name = name.strip_prefix("RPSIGN_").unwrap_or(name);
    let Some(face) = name.strip_prefix("SGN_") else { return Sheeting::None };
    let face = face.strip_suffix("_01_D").unwrap_or(face);
    let face = face.strip_prefix("R_").unwrap_or(face);
    if face.starts_with("FWY_") || destination(face) {
        return Sheeting::Standard;
    }
    match face {
        "CONSTRUCTION" | "CONSTRUCTIONDELAY" | "ROADCLOSED" | "CHEVRONPOST_A_BC" | "WARNFORKLIFTS" | "WARNFORKLIFT"
        | "WARNTRUCKSAHEAD" | "WARNTRUCKSAH" => Sheeting::Weathered,
        "BYSIGNWARN"
        | "CAUTIONAHEAD"
        | "CHEVRONMEDIAN"
        | "CHEVRONSQUARE"
        | "CHEVRONYELLOW"
        | "CLEARANCELOW"
        | "DANGER"
        | "DANGER_LOW_CLEARANC"
        | "DONOTENTER"
        | "DONOTPASS"
        | "FREEWAYENDS"
        | "MAXLIMIT16TONS"
        | "MEDIANPOLEWARN"
        | "MEDIANRIGHT"
        | "NOEXIT"
        | "NOMOTORVEHICLES"
        | "NOMOTORVEHIC"
        | "NOPARKANYTIME"
        | "NOPARKANYTIM"
        | "NOPARKING"
        | "RAILROAD"
        | "RAILWAYAHEAD"
        | "RESTSTOP"
        | "SHARPTURNLEFT"
        | "SHARPTURNRIGHT"
        | "SLOW"
        | "SLOWERTRAFFIC"
        | "SPEEDLIMIT35"
        | "SPEEDLIMIT45"
        | "SPEEDLIMIT50"
        | "SPEEDLIMIT55"
        | "SPEEDLIMIT60"
        | "SPEEDLIMIT75"
        | "STEEPHILLAHEAD"
        | "STOP"
        | "STWRTURN"
        | "TRAFLGTAHEAD"
        | "TURN"
        | "WARNCURVE"
        | "WARNDEER"
        | "WARNDOUBLEARR"
        | "WARNDOUBLEAR"
        | "WARNGRADCURVE"
        | "WARNGRADCURVEL"
        | "WARNGRADCURV"
        | "WARNHILL"
        | "WARNLANEENDS"
        | "WARNMERGER"
        | "WARNSIDEANGLE"
        | "WARNSIDERD"
        | "WARNTOLL"
        | "WARNWINDING"
        | "WARNYCROSS"
        | "YIELD" => Sheeting::Standard,
        _ => Sheeting::None,
    }
}

// Palmont mixes navigation panels and advertising under the same district prefixes.
fn destination(face: &str) -> bool {
    matches!(
        face,
        "HWARROWDOWNGREEN"
            | "HWARROWLEFTGREEN"
            | "HWARROWRIGHTGREEN"
            | "HWEXITARROWDOWNBLUE"
            | "HWEXITARROWSLEFT"
            | "HWEXITARROWSRIGHT"
            | "HWHALFMILEARROWDOWN"
            | "HWMORGANBEACHINTERCHANGEBLUE_0"
            | "HWNORTHBLUE"
            | "HWNORTHFORTUNAINTERCHANGEBLUE_"
            | "HWPETERSBURGBRIDGEBLUE"
            | "HWROUTE21EAST"
            | "HWROUTE21WEST"
            | "HWROUTE55EAST"
            | "HWROUTE55WEST"
            | "HWSOUTHBLUE"
            | "CTCANMOREDOWNS"
            | "CTDIAMONDHILLS"
            | "CTINFINITYPARK"
            | "CTNEONMILE"
            | "CTSILVERTONREFINERY"
            | "CTSILVERTONWAY"
            | "CTSTARLIGHTSTRIP"
            | "EXFORTUNAHEIGHTS"
            | "EXHILLSBOROUGHPARKWAY"
            | "EXHILLSBOROUGH"
            | "EXOCEANVIEW"
            | "EXPALMONTUNIVERSITY"
            | "EXSOUTHFORTUNA"
            | "MUBEACHFRONTAVE"
            | "MUBOWENAVE"
            | "MUESKURIPLAZA"
            | "MUKEMPTONHOLDINGS"
            | "MULEPUSST"
            | "MUMORGANBEACH"
            | "MUROBINSONBAYBRIDGE"
            | "MUTHEPROJECTS"
            | "TNBILLINGSDISTRICT"
            | "TNGARDENBLVD"
            | "TNHISTORICCHINATOWN"
            | "TNKINGSPARK"
            | "TNMASONDISTRICT"
            | "TNMASONSTBRIDGE"
            | "TNOLDQUARTER"
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::world::materials::variation::of_upload;
    use blackbox_gfx::BlendMode;

    #[test]
    fn only_the_face_carries_sheeting() {
        for name in [
            "SGN_FWY_CAMDENBEACH_EA",
            "SGN_HWROUTE55EAST_01_D",
            "SGN_TNOLDQUARTER_01_D",
            "SGN_R_STOP_01_D",
            "RPSIGN_SGN_WARNGRADCURV",
            "SGN_CHEVRONSQUARE",
            "exit_retro",
        ] {
            assert_eq!(of_upload(name, BlendMode::Opaque).unwrap().sheeting, Sheeting::Standard, "{name}");
        }
        for name in ["SGN_ROADCLOSED", "SGN_CONSTRUCTION_01_D", "panel_retro_old"] {
            assert_eq!(sheeting(name), Sheeting::Weathered);
        }
        for name in [
            "SGN_BACK_001",
            "SGN_BACKSIGN",
            "RPSIGN_PANEL",
            "RPSIGN_LAMP",
            "SGN_TRAFFICLIGHTS_POLE",
            "SGN_TNCINEMA_01_D",
            "SGN_TNINVEST_01_D",
            "SGN_CONSTRUCTIONA",
            "OBJ_SAWHORSE_LV",
            "ROAD_STUD_OPTICS",
            "ADS_BKING_BB_B",
            "wall",
            "exit_retro_frame",
        ] {
            assert_eq!(sheeting(name), Sheeting::None, "{name}");
        }
    }
}
