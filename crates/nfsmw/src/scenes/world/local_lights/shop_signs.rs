//! Rockport's shop signs and billboards, by the names of their textures. Palmont's carry a flag of their own.
use blackbox_hash::bstring_hash;
use std::collections::HashMap;
use std::sync::LazyLock;

/// How a sign is lit at night.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub(in crate::scenes::world) enum Lighting {
    /// Lit from within: it also lights the street before it.
    Within,
    /// A high billboard with lamps on it, too far up to light the street.
    Lamps,
}

const SHOPS: &[&str] = &[
    "SGN_ARTS_CENTER",
    "SGN_BAITANDTACKLE_JF",
    "SGN_BAKERY_JF",
    "SGN_BANKOFROCKPORT_EA",
    "SGN_BNB_EA",
    "SGN_BOBSLOBSTER_",
    "SGN_BOOKSTORE_JF",
    "SGN_BURGERKING_A_RB",
    "SGN_CAMDENCHOWDER",
    "SGN_CITYEAST_CAFE2",
    "SGN_CITYEAST_RISTORANTE",
    "SGN_COFFEESHOPBRAZIL_JF",
    "SGN_CREATIX",
    "SGN_CT_ANTIQUE",
    "SGN_CT_CARWASH",
    "SGN_CT_MAMADINNER",
    "SGN_CT_SEW",
    "SGN_ETHNIC_HOTEL_RJ",
    "SGN_ETHNIC_PAWNSHOP_RJ",
    "SGN_ETNIC_ALFONSO_RJ",
    "SGN_GROCERYSTORE_JF",
    "SGN_HOSPITALROOFTOP_VC",
    "SGN_HOSPITALROSE02_BS",
    "SGN_HOSPITALROSE_VC",
    "SGN_JILBERSON'S_RJ",
    "SGN_LAKESIDELODGE_EA",
    "SGN_MANNSIGN",
    "SGN_MARKET_A",
    "SGN_MOTEL_A_EA",
    "SGN_MW_BANK_EA",
    "SGN_MW_LITALY_AGOSTINIDELI_EA",
    "SGN_MW_LITALY_BRICKPIZZA_EA",
    "SGN_MW_LITALY_SUPINO_EA",
    "SGN_PARKA_LL",
    "SGN_PARK_ENTER",
    "SGN_POLICE",
    "SGN_PRECINCTSIGN_EA",
    "SGN_RADIOSTATION",
    "SGN_ROSEWOODCENTER",
    "SGN_SANDWICHES_JF",
    "SGN_SEAFOODA",
    "SGN_SHOPPING_EA",
    "SGN_SOLOPETSTUFF",
    "SGN_SPORTSCENTRE_VC",
    "SGN_STADIUMTEXT",
    "SGN_STEAKHOUSE_JF",
    "SGN_TC_STADIUMSIGN",
    "SGN_TRUCKSALEA_LL",
    "SGN_WATERPARK_A_BK",
];

const BILLBOARDS: &[&str] = &[
    "ADS_AUTOZONE_BB_A_EA",
    "ADS_AUTOZONE_BB_B_EA",
    "ADS_AXEB_BB_A_EA",
    "ADS_AXE_BB_A_EA",
    "ADS_BKING_BB_A",
    "ADS_BKING_BB_B",
    "ADS_CASTROL_BB_B",
    "ADS_CINGULAR_BB_A_EA",
    "ADS_CINGULAR_BB_B_EA",
    "ADS_CINGULAR_BB_C_EA",
    "ADS_CINGULAR_BB_D_EA",
    "ADS_CINGULAR_BB_E_EA",
    "ADS_EDGE_BB_A_EA",
    "ADS_EVOSPORT_BB_EA",
    "ADS_FITNESSB_BB_EA",
    "ADS_KNFSA_BB_EA",
    "ADS_LOTTOB_BB_EA",
    "ADS_TOROGASB_BB_EA",
    "ADS_TUNERTRANS",
];

pub(in crate::scenes::world) fn sign(texture: u32) -> Option<Lighting> {
    static SIGNS: LazyLock<HashMap<u32, Lighting>> = LazyLock::new(|| {
        let shops = SHOPS.iter().map(|name| (bstring_hash(name), Lighting::Within));
        shops.chain(BILLBOARDS.iter().map(|name| (bstring_hash(name), Lighting::Lamps))).collect()
    });
    SIGNS.get(&texture).copied()
}
