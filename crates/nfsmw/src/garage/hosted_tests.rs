//! The pages the vehicle panel hosts from the garage (tuning, saved setups, the appearance extras), driven with pointer events the
//! way the panel draws them: the draft starts as what is applied, and a changed draft is the request to apply.

use super::{Car, Model, Selection, hosted};
use crate::devtools::kit::driver;
use crate::settings::{Partial, Settings};
use nfsmw_data::car::customization::{Catalog, Category as Part, Choice};
use nfsmw_data::car::physics::PerformanceCatalog;
use nfsmw_data::car::physics::performance::CategoryOptions;
use nfsmw_data::car::physics::tuning::TuningCategory;

#[derive(Clone, Copy)]
enum Page {
    Setups,
    Tuning,
    Lights,
    Appearance,
}

struct Ui {
    ctx: egui::Context,
    model: Model,
    settings: Settings,
    page: Page,
}

fn fixture(page: Page) -> Ui {
    let categories = [CategoryOptions { max_level: 2, junkman: true, stock_present: true, ..Default::default() }; 7];
    let selection = Selection { car: "RACER".into(), ..Default::default() };
    Ui {
        ctx: egui::Context::default(),
        model: Model {
            cars: vec![Car {
                folder: "RACER".into(),
                name: "Racer".into(),
                paintable: true,
                performance: PerformanceCatalog { categories },
                ..Default::default()
            }],
            applied: selection.clone(),
            draft: selection,
            ..Default::default()
        },
        settings: Settings::from(Partial::default()),
        page,
    }
}

impl Ui {
    /// Run `act` on the page and hand back the request it made: one at most.
    fn drive(&mut self, act: impl FnOnce(driver::Pass<'_>)) -> Option<Selection> {
        let mut requests = Vec::new();
        let (ctx, model, settings, page) = (&self.ctx, &mut self.model, &mut self.settings, self.page);
        act(&mut |events| {
            let before = hosted::begin(model).expect("no shop");
            let shapes = driver::pass(ctx, events, |ctx| {
                egui::Window::new("hosted").default_size(egui::vec2(700.0, 1100.0)).show(ctx, |ui| match page {
                    Page::Setups => hosted::setups(ui, model),
                    Page::Tuning => hosted::tuning(ui, model),
                    Page::Lights => hosted::lights(ui, model),
                    Page::Appearance => hosted::appearance(ui, model, settings),
                });
            });
            requests.extend(hosted::changed(model, &before));
            shapes
        });
        assert!(requests.len() <= 1, "one change, one request");
        requests.pop()
    }

    fn click(&mut self, label: &str) -> Option<Selection> {
        self.drive(|pass| driver::click(pass, label))
    }

    fn choose(&mut self, row: &str, choice: &str) -> Option<Selection> {
        self.drive(|pass| driver::choose(pass, row, choice))
    }

    fn tune(&mut self, category: TuningCategory, positive: bool) -> Option<Selection> {
        let place = f32::from(u8::from(positive));
        self.drive(|pass| driver::slide(pass, category.label(), place))
    }
}

#[test]
fn vehicle_lighting_menu_applies_reloads_and_resets_the_current_car() {
    use super::vehicle_lighting::{Daytime, Optics, Overrides};
    let config = std::env::temp_dir().join(format!("f11-lamps-{}", std::process::id())).join("config.toml");
    let load = || Overrides::load(Some(&config));
    let mut ui = fixture(Page::Lights);
    ui.model.lighting = load();
    ui.choose("By day", "Off");
    assert_eq!(load().resolve("RACER").daytime, Daytime::Off);
    let mut fresh = fixture(Page::Lights);
    fresh.model.lighting = load();
    fresh.choose("Lamp type", "This car's own");
    assert_eq!(load().resolve("RACER"), Optics::factory("RACER"));
    std::fs::remove_file(config.with_file_name("vehicle-lighting.toml")).unwrap();
    std::fs::remove_file(config.with_file_name("vehicle-lighting.lock")).unwrap();
    std::fs::remove_dir(config.parent().unwrap()).unwrap();
}

#[test]
fn tuning_sliders_apply_live_keep_three_profiles_and_obey_equipment_gates() {
    let mut ui = fixture(Page::Tuning);
    assert!(ui.tune(TuningCategory::Steering, true).is_none(), "stock suspension locks editing");
    ui.model.applied.performance.levels = [2; 7];
    let request = ui.tune(TuningCategory::Steering, true).unwrap();
    assert_eq!(request.tuning.profiles[0][0], 5);
    assert_eq!(request.performance, ui.model.applied.performance);
    ui.model.applied = request;
    let request = ui.choose("Profile", "2").unwrap();
    assert_eq!(request.tuning.active, 1);
    assert_eq!(request.tuning.profiles[1], [0; 7]);
    ui.model.applied = request;
    let request = ui.tune(TuningCategory::Handling, false).unwrap();
    assert_eq!(request.tuning.profiles[1][1], -5);
    ui.model.applied = request;
    assert!(ui.tune(TuningCategory::Aerodynamics, true).is_none(), "performance does not install aero parts");
    let request = ui.click("This profile").unwrap();
    assert_eq!(request.tuning.profiles[1], [0; 7]);
    assert_eq!(request.tuning.profiles[0][0], 5);
    ui.model.applied = request;
    assert!(ui.click("This profile").is_none());
    ui.model.applied.tuning.active = 0;
    ui.model.applied.performance = Default::default();
    assert!(ui.tune(TuningCategory::Steering, false).is_none());
    assert_eq!(ui.model.draft.tuning.profiles[0][0], 5, "original profile values survive removing equipment");
}

#[test]
fn a_body_kit_or_spoiler_unlocks_the_aero_slider_and_factory_parts_lock_it_again() {
    let mut ui = fixture(Page::Tuning);
    ui.model.applied.performance.levels = [2; 7];
    let mut catalog = Catalog::default();
    for category in Part::MODELS {
        let choice = Choice { hash: 100 + category as u32, label: "x".into(), language_hash: None, carbon: false };
        catalog.choices[category as usize].push(choice);
    }
    ui.model.cars[0].parts = Some(catalog.into());
    ui.model.applied.parts.parts[Part::Hood as usize] = Some(100 + Part::Hood as u32);
    assert!(ui.tune(TuningCategory::Aerodynamics, true).is_none(), "a hood is not aerodynamic");
    ui.model.applied.parts.parts[Part::Spoiler as usize] = Some(100 + Part::Spoiler as u32);
    let request = ui.tune(TuningCategory::Aerodynamics, true).expect("a spoiler unlocks aero");
    assert_eq!(request.tuning.profiles[0][TuningCategory::Aerodynamics as usize], 5);
    ui.model.applied = request;
    ui.model.applied.parts = Default::default();
    assert!(ui.tune(TuningCategory::Aerodynamics, false).is_none(), "factory parts relock the slider");
}

#[test]
fn restoring_the_appearance_keeps_the_model_parts() {
    let mut ui = fixture(Page::Appearance);
    ui.model.cars[0].parts = Some(Catalog::default().into());
    ui.model.applied.parts.parts[Part::Body as usize] = Some(42);
    ui.model.applied.parts.parts[Part::Paint as usize] = Some(7);
    ui.model.applied.parts.parts[Part::WindowTint as usize] = Some(8);
    ui.model.applied.color = Some([10, 20, 30]);
    let restored = ui.click("Appearance").unwrap();
    assert!(restored.color.is_none());
    assert!(restored.parts.parts[Part::Paint as usize].is_none());
    assert!(restored.parts.parts[Part::WindowTint as usize].is_none());
    assert_eq!(restored.parts.parts[Part::Body as usize], Some(42));
}

#[test]
fn named_setups_save_reopen_and_load_through_the_hosted_buttons() {
    let mut ui = fixture(Page::Setups);
    ui.model.cars.push(Car { folder: "OTHER".into(), ..Default::default() });
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap().as_nanos();
    let path = std::env::temp_dir().join(format!("nfsmw-setups-{}-{stamp}.toml", std::process::id()));
    ui.model.preset_picker.path = Some(path.clone());
    ui.model.preset_picker.name = "Road setup".into();
    ui.model.applied.color = Some([20, 80, 210]);
    ui.model.applied.performance.levels = [2; 7];
    ui.model.applied.tuning.profiles[1] = [1, 2, 3, 4, 5, -1, -2];
    ui.model.applied.tuning.active = 1;
    let wanted = ui.model.applied.clone();
    assert!(ui.choose("Under this name", "Save").is_none());
    assert!(path.is_file());
    ui.model.applied = Selection { car: "OTHER".into(), ..Default::default() };
    ui.model.preset_picker = crate::preset_store::Picker::default();
    ui.model.preset_picker.path = Some(path.clone());
    let request = ui.click("Road setup").expect("loading emits a normal garage transaction");
    assert_eq!(request, wanted);
    assert_eq!(ui.model.applied.car, "OTHER", "the scene owns committing a successful transaction");
    std::fs::remove_file(path).unwrap();
}
