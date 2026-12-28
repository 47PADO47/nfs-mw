//! The entry control in HUD_SingleRace, and the phone's logo that takes its place for a while when a message arrives.
//! The enclosing ring is shared with infractions.
//! See docs/specs/world-markers.md section 4 and docs/specs/career-phone.md.

use blackbox_feng::{ObjectRef, PackageId, Runtime, fe_hash_upper};

const UP: u32 = 0x0A72_9B1B;
const RIGHT: u32 = 0xA206_A0B4;
const PHONE: u32 = 0xDA81_41D4;
const APPEAR: u32 = 0x5079_C8F8;
const LEAVE: u32 = 0x0331_13AC;

pub(super) struct Binding {
    icon: Option<ObjectRef>,
    up: Option<ObjectRef>,
    ring: Option<ObjectRef>,
    infraction: Option<ObjectRef>,
    phone: Option<ObjectRef>,
    right: Option<ObjectRef>,
    active: Option<u32>,
    phone_shown: bool,
}

impl Binding {
    pub fn new(rt: &Runtime, package: PackageId) -> Self {
        let find = |name| rt.find(package, fe_hash_upper(name));
        Self {
            icon: find("EventIcon"),
            up: rt.find(package, UP),
            ring: find("Engage_Mechanic"),
            infraction: find(super::infractions::ICON),
            phone: rt.find(package, PHONE),
            right: rt.find(package, RIGHT),
            active: None,
            phone_shown: false,
        }
    }

    /// `texture` is the entry control's icon while the car is in a zone; `message` holds while the logo of a message
    /// that has just arrived is due. The entry control comes first.
    pub fn apply(&mut self, rt: &mut Runtime, texture: Option<u32>, message: bool) {
        let message = message && texture.is_none();
        if !message {
            self.message(rt, false);
        }
        self.entry(rt, texture);
        if message {
            self.message(rt, true);
        }
        // Whichever of the two leaves tells the ring to leave as well, also when the other has just come up.
        if (message || texture.is_some())
            && let Some(ring) = self.ring.filter(|ring| rt.script_of(*ring) != Some(APPEAR))
        {
            rt.run_script(ring, APPEAR);
        }
    }

    fn message(&mut self, rt: &mut Runtime, shown: bool) {
        if self.phone_shown == shown {
            return;
        }
        self.phone_shown = shown;
        let script = if shown { APPEAR } else { LEAVE };
        for object in [self.phone, self.right].into_iter().flatten() {
            rt.run_script(object, script);
        }
    }

    fn entry(&mut self, rt: &mut Runtime, texture: Option<u32>) {
        if self.active == texture {
            return;
        }
        let was_up = self.active.is_some();
        self.active = texture;
        let Some(icon) = self.icon else { return };
        if let Some(texture) = texture {
            rt.set_texture(icon, texture);
            if was_up {
                return;
            }
        }
        let script = if texture.is_some() { APPEAR } else { LEAVE };
        rt.run_script(icon, script);
        if let Some(button) = self.up {
            rt.run_script(button, script);
        }
        if texture.is_none()
            && self.infraction.is_some_and(|mark| matches!(rt.script_of(mark), Some(APPEAR | 0x0382_6A28)))
        {
            return;
        }
        if let Some(ring) = self.ring {
            rt.run_script(ring, script);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::hud::{HudState, bind::HudBinding};
    use crate::ui::{Catalog, UiAssets};

    const PULSE: u32 = 0x0382_6a28;

    #[test]
    #[ignore = "requires installed HUD and textures"]
    fn installed_zone_badge_pulses_changes_texture_and_leaves() {
        let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
        let catalog = Catalog::load(&dir, &["GLOBAL/InGameB.bun", "GLOBAL/INGAMEC.BUN"]);
        let assets = UiAssets::load(&dir).unwrap();
        let mut rt = crate::ui::runtime();
        let id = rt.load(catalog.find("HUD_SingleRace.fng").unwrap().clone());
        let mut binding = HudBinding::new(&mut rt, id);
        let icon = rt.find(id, fe_hash_upper("EventIcon")).unwrap();
        let up = rt.find(id, UP).unwrap();
        let mut state = HudState::default();
        for texture in [None, Some(0x0ed3_9f69), Some(0x0cf0_7089), Some(0x4eae_e18b), Some(0xe963_8d3e), None] {
            state.context.engage_texture = texture;
            for _ in 0..40 {
                binding.apply(&mut rt, &state);
                rt.update(1.0 / 60.0);
                binding.finish_frame(&mut rt, &state);
            }
            let tree = rt.tree(id);
            let visible =
                |hash| tree.nodes.iter().any(|node| node.name_hash == hash && node.visible && node.world_colour[3] > 0);
            assert_eq!(visible(fe_hash_upper("EventIcon")), texture.is_some(), "{texture:?}");
            assert_eq!(visible(UP), texture.is_some(), "ring for {texture:?}");
            if let Some(texture) = texture {
                assert!(assets.texture(texture).is_some(), "missing {texture:#x}");
                assert_eq!(rt.object(icon).unwrap().texture, Some(texture));
                assert_eq!(rt.script_of(up), Some(PULSE));
            }
        }
    }

    #[test]
    #[ignore = "requires installed HUD and textures"]
    fn installed_phone_logo_comes_and_goes_and_makes_way_for_a_zone() {
        let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
        let catalog = Catalog::load(&dir, &["GLOBAL/InGameB.bun", "GLOBAL/INGAMEC.BUN"]);
        let mut rt = crate::ui::runtime();
        let id = rt.load(catalog.find("HUD_SingleRace.fng").unwrap().clone());
        let mut binding = HudBinding::new(&mut rt, id);
        let logo = rt.find(id, PHONE).expect("the logo");
        let right = rt.find(id, RIGHT).expect("the right button");
        let mut state = HudState::default();
        // (a message has arrived, in a zone) -> (the logo and the right button, the zone's icon)
        for (message, zone, shown) in [
            (false, false, false),
            (true, false, true),
            (true, true, false),
            (true, false, true),
            (false, false, false),
        ] {
            state.context.message_arrived = message;
            state.context.engage_texture = zone.then_some(0x0ed3_9f69);
            for _ in 0..60 {
                binding.apply(&mut rt, &state);
                rt.update(1.0 / 60.0);
                binding.finish_frame(&mut rt, &state);
            }
            let tree = rt.tree(id);
            let seen = |hash| tree.nodes.iter().any(|n| n.name_hash == hash && n.visible && n.world_colour[3] > 0);
            assert_eq!(seen(PHONE), shown, "message {message}, zone {zone}: {:?}", rt.script_of(logo));
            // A button at rest is a dim part of the ring; the one to press pulses.
            assert_eq!(rt.script_of(right) == Some(PULSE), shown, "message {message}, zone {zone}");
            assert_eq!(seen(RIGHT), message || zone, "the ring, message {message}, zone {zone}");
            assert_eq!(seen(fe_hash_upper("EventIcon")), zone, "message {message}, zone {zone}");
        }
    }
}
