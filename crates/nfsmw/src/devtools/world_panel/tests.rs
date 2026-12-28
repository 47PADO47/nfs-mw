//! The World panel through real egui passes: what its pages change, ask and keep.
use std::sync::atomic::{AtomicU32, Ordering};

use super::*;
use crate::devtools::kit::driver;
use crate::settings::{DEFAULT_TRAFFIC, Partial, PopulationPreset, TrafficPreset};

struct Bench {
    ctx: egui::Context,
    file: std::path::PathBuf,
    page: usize,
    state: Option<State>,
    lab: GraphicsLab,
    settings: Settings,
    prefs: Prefs,
    spawner: Spawner,
    asks: Vec<Ask>,
}

impl Drop for Bench {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.file);
    }
}

impl Bench {
    fn new(page: &str) -> Self {
        static NEXT: AtomicU32 = AtomicU32::new(0);
        let name = format!("nfsmw-world-{}-{}.toml", std::process::id(), NEXT.fetch_add(1, Ordering::Relaxed));
        let file = std::env::temp_dir().join(name);
        Self {
            ctx: egui::Context::default(),
            page: page_named(page).unwrap(),
            state: Some(State { local_allowed: true, ..Default::default() }),
            lab: GraphicsLab::saving_to(file.clone()),
            settings: Settings::from(Partial::default()),
            prefs: Prefs::default(),
            spawner: Spawner::default(),
            asks: Vec::new(),
            file,
        }
    }

    fn pass(&mut self, events: Vec<egui::Event>) -> Vec<egui::epaint::ClippedShape> {
        let ctx = self.ctx.clone();
        driver::pass(&ctx, events, |ctx| {
            let view = View {
                state: self.state.as_mut(),
                lab: &mut self.lab,
                settings: &mut self.settings,
                prefs: &mut self.prefs,
                spawner: &mut self.spawner,
                shot: &Shot::default(),
                traffic: None,
                status: String::new(),
            };
            self.asks.extend(show(ctx, &mut self.page, view));
        })
    }

    fn click(&mut self, label: &str) {
        driver::click(&mut |events| self.pass(events), label);
    }

    fn choose(&mut self, label: &str, choice: &str) {
        driver::choose(&mut |events| self.pass(events), label, choice);
    }

    fn slide(&mut self, label: &str, place: f32) {
        driver::slide(&mut |events| self.pass(events), label, place);
    }

    /// What was asked of the console since the last call.
    fn commands(&mut self) -> Vec<String> {
        let asked = std::mem::take(&mut self.asks).into_iter();
        asked.filter_map(|ask| if let Ask::Command(line) = ask { Some(line) } else { None }).collect()
    }

    fn kept(&self) -> String {
        std::fs::read_to_string(&self.file).unwrap_or_default()
    }
}

#[test]
fn the_range_and_the_amount_of_traffic_are_set_apart_and_kept_at_once() {
    let mut bench = Bench::new("traffic");
    bench.settings.traffic = 28;
    bench.choose("Traffic range", "Extended");
    assert_eq!(bench.settings.traffic_policy.spawn_min, 450);
    assert_eq!(bench.settings.traffic, 28);
    let kept = bench.kept();
    assert!(kept.contains("traffic_tuning") && !kept.contains("traffic ="), "only what was changed: {kept}");
    bench.slide("Traffic density", 0.3);
    assert_eq!(bench.settings.traffic_policy.density_percent, 30);
    bench.choose("Traffic range", "Reference");
    assert_eq!(bench.settings.traffic_policy.density_percent, 30);
    bench.choose("Traffic amount", "Very High");
    assert_eq!(bench.settings.population_preset(), PopulationPreset::VeryHigh);
    assert_eq!(bench.settings.traffic_preset(), TrafficPreset::Reference);
    bench.choose("Traffic amount", "High");
    assert_eq!(bench.settings.population_preset(), PopulationPreset::High);
    bench.click("All of the above");
    assert_eq!(bench.settings.traffic, DEFAULT_TRAFFIC);
    assert_eq!(bench.settings.traffic_policy, crate::settings::TrafficPolicy::default());
}

#[test]
fn the_numbers_of_the_police_can_be_set_without_a_world() {
    let mut bench = Bench::new("police");
    bench.state = None;
    assert!(!bench.settings.pursuit_options.enhanced);
    bench.click("Bigger pursuits");
    assert!(bench.settings.pursuit_options.enhanced);
    assert!(bench.kept().contains("pursuit_options"));
}

#[test]
fn a_car_of_the_list_comes_as_the_rows_above_it_say() {
    let mut bench = Bench::new("spawn");
    bench.spawner = Spawner::listing(&[("VAN1", "Van (cream)"), ("VAN2", "Van (red)"), ("CAB", "Cab")]);
    bench.click("Van");
    assert_eq!(bench.commands(), ["traffic spawn VAN1 10 parked"]);
    bench.click("›");
    assert!(bench.commands().is_empty(), "another color is only chosen");
    bench.choose("The car", "Drives");
    bench.choose("Faces", "Me");
    bench.click("Van");
    assert_eq!(bench.commands(), ["traffic spawn VAN2 40 oncoming"]);
    bench.click("All");
    assert!(bench.commands().is_empty(), "there is nothing to remove");
    bench.state.as_mut().unwrap().placed_cars = 2;
    bench.click("All");
    assert_eq!(bench.commands(), ["traffic remove all"]);
}

#[test]
fn every_page_can_be_picked_from_at_once() {
    let mut bench = Bench::new("camera");
    bench.settings.traffic_lights = false;
    bench.click("Changed");
    let shapes = bench.pass(Vec::new());
    let texts = driver::texts(&shapes);
    assert!(texts.contains(&"Traffic lights") && !texts.contains(&"Maximum traffic cars"), "{texts:?}");
}
