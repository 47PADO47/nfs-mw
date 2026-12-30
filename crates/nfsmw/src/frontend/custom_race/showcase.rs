//! The Showcase (`Showcase.fng`, the original's `Showcase`): the picked car on the stage with nothing else on the screen. The
//! arrow keys turn the camera round it and tilt it, `9` and `0` zoom (the backdrop scene does that,
//! `garage_inspection.rs`); Accept or Back returns to the car select with the same car. Spec: `docs/specs/custom-race.md`
//! section 6.

use blackbox_feng::ids::{PAD_ACCEPT, PAD_BACK};

use super::car_list;
use super::car_select::progress;
use super::state;
use crate::frontend::car_card;
use crate::frontend::career_screens::car_lot_look::{pool_car, showcased};
use crate::frontend::ids::screen;
use crate::frontend::logic::{Args, Command, Cx, Footer, ListScreen, ScreenLogic};
use crate::frontend::look::{CarLook, Look};
use crate::frontend::quick_play::fill::logo_textures;
use crate::frontend::quick_play::pool;
use crate::ui::{UiAssets, theme::MenuList};

/// The manufacturer logo and the model-name picture, by name hash (the same objects as the car select's).
const MAKER_LOGO: u32 = 0x3E01_AD1D;
const MODEL_LOGO: u32 = 0xB05D_D708;
/// The group of the controller's hints (`Rotate`, `Zoom Out`, `Zoom In`), which the footer replaces with the keys.
const CONTROLLER_HINTS: u32 = 0xD86A_ACF8;

pub struct Showcase {
    /// The car shown, once the cars were read.
    car: Option<CarLook>,
    overlay: Option<MenuList>,
    /// The player whose car it is (split screen; 0 otherwise).
    player: u8,
    /// Opened by the car lot: the car is the lot's and the screen returns to the lot with these arguments.
    lot: Option<Args>,
    /// An owned slot above a retained career selector.
    owned: Option<u32>,
}

impl Showcase {
    pub fn new(args: Args) -> Self {
        Self {
            car: None,
            overlay: None,
            player: args.player,
            lot: args.safehouse.then_some(args),
            owned: args.showcase_handle,
        }
    }

    /// The car the car select left chosen: its look, and its logos on the package.
    fn take_car(&mut self, cx: &mut Cx) {
        if let Some(handle) = self.owned {
            let look = crate::career::CareerHandle::shared().with(|c| CarLook::of_handle(c, handle));
            if let Some(look) = look {
                self.bind_preview(cx, &look.car);
                self.car = Some(look);
            }
            return;
        }
        if self.lot.is_some() {
            return self.take_lot_car(cx);
        }
        let Some(pool) = pool::cars() else { return };
        let Some(name) = state::with(|s| s.pick(usize::from(self.player)).name.clone()) else { return };
        let progress = progress();
        let Some((list, at)) = car_list::find(&pool, &progress, &name) else { return };
        let Some(entry) = car_list::entries(list, &pool, &progress).get(at).cloned() else { return };
        self.bind(cx, &entry.car);
        self.car = Some(entry.look);
    }

    fn bind(&mut self, cx: &mut Cx, car: &pool::PoolCar) {
        let (maker, model) = logo_textures(cx.assets, car);
        for (hash, texture) in [(MAKER_LOGO, maker), (MODEL_LOGO, model)] {
            if let Some(o) = cx.object(hash) {
                cx.rt.set_texture(o, texture);
            }
        }
        if self.overlay.is_some() {
            self.overlay = Some(car_card::showcase(car_card::names(car)));
        }
    }

    /// The car the car lot sent: its look, and its logos on the package.
    fn take_lot_car(&mut self, cx: &mut Cx) {
        let Some(car) = showcased() else { return };
        self.bind_preview(cx, &car.name);
        self.car = Some(car.look);
    }

    fn bind_preview(&mut self, cx: &mut Cx, name: &str) {
        if let Some((item, _)) = pool_car(name) {
            self.bind(cx, &item);
        } else if self.overlay.is_some() {
            self.overlay = Some(car_card::showcase(car_card::names_of_collection(name)));
        }
    }
}

impl ScreenLogic for Showcase {
    fn covers_screens(&self) -> bool {
        self.owned.is_some()
    }

    fn start(&mut self, cx: &mut Cx) {
        if cx.screen_list_look(ListScreen::Cars) {
            self.overlay = Some(car_card::showcase(Default::default()));
        }
        cx.hide(CONTROLLER_HINTS, true);
        self.take_car(cx);
    }

    fn tick(&mut self, cx: &mut Cx, _dt: f32) {
        if self.car.is_none() {
            self.take_car(cx);
        }
    }

    fn message(&mut self, cx: &mut Cx, message: u32) {
        if matches!(message, PAD_ACCEPT | PAD_BACK) {
            if self.owned.is_some() {
                return cx.send(Command::Pop);
            }
            if let Some(args) = self.lot {
                return cx.send(Command::Switch(screen::CAR_SELECT.into(), args));
            }
            cx.send(Command::Switch(
                screen::CAR_SELECT.into(),
                Args { custom: true, player: self.player, ..Args::default() },
            ));
        }
    }

    fn list(&self, _: &UiAssets) -> Option<MenuList> {
        self.overlay.clone()
    }

    fn vertical(&self) -> bool {
        self.overlay.is_some()
    }

    fn footer(&self) -> Footer {
        Footer::Orbit
    }

    fn look(&self) -> Option<Look> {
        let look = self.car.clone()?;
        if self.owned.is_some() {
            return Some(Look::SafeHouseShowcase(look));
        }
        Some(if self.lot.is_some() { Look::LotShowcase(look) } else { Look::Showcase(look) })
    }
}
