//! Putting a car of choice on the road, parked or driving, and what can be done with the ones that are there.
use super::Ask;
use super::kit::{self, Asked, Entry, Fmt};
use crate::devtools::car_list::{Kind, kind_of};
use crate::extra_options::State;

/// Whether a folder holds parts that cars share: it has a model of its own but is no car.
fn is_part(folder: &str) -> bool {
    ["WHEELS", "BRAKES", "PLATES", "ROOF"].contains(&folder) || folder.starts_with("SPOILER")
}

/// Which cars the list shows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
enum Group {
    #[default]
    Traffic,
    Police,
    Player,
}

impl Group {
    const ALL: [Self; 3] = [Self::Traffic, Self::Police, Self::Player];

    fn name(self) -> &'static str {
        match self {
            Self::Traffic => "Traffic",
            Self::Police => "Police",
            Self::Player => "Racing",
        }
    }

    fn of(kind: &Kind) -> Self {
        match kind {
            Kind::Police | Kind::ModPolice(_) => Self::Police,
            Kind::Racing | Kind::ModPlayer | Kind::ModBoth(_) => Self::Player,
            Kind::Other | Kind::ModTraffic(_) => Self::Traffic,
        }
    }
}

/// One folder of a car: the same model in other colours is another folder.
#[derive(Clone, Debug, PartialEq)]
struct Version {
    folder: String,
    /// What sets it apart from the others of its model.
    word: String,
}

/// A car of the list, in all its colours.
#[derive(Clone, Debug, PartialEq)]
struct Model {
    group: Group,
    name: String,
    versions: Vec<Version>,
    chosen: usize,
}

impl Model {
    fn version(&self) -> &Version {
        &self.versions[self.chosen]
    }

    fn vary(&mut self, forward: bool) {
        let count = self.versions.len();
        self.chosen = match forward {
            true => self.chosen + 1,
            false => self.chosen + count - 1,
        } % count;
    }

    fn entry(&self) -> Entry {
        let detail = self.version().word.clone();
        let words = self.versions.iter().flat_map(|version| [version.word.as_str(), version.folder.as_str()]);
        Entry {
            name: self.name.clone(),
            detail: match detail == self.name {
                true => String::new(),
                false => detail,
            },
            varies: self.versions.len() > 1,
            words: words.collect::<Vec<_>>().join(" "),
            ..Default::default()
        }
    }
}

/// The cars by model: `850 GLT (cream)` and `850 GLT (red)` are one, in two colours. `cars`: the group, folder and name of each.
fn models(cars: Vec<(Group, String, String)>) -> Vec<Model> {
    let mut models: Vec<Model> = Vec::new();
    for (group, folder, name) in cars {
        let (model, word) = match name.strip_suffix(')').and_then(|name| name.rsplit_once(" (")) {
            Some((model, word)) => (model.to_owned(), word.to_owned()),
            None => (name.clone(), folder.clone()),
        };
        let version = Version { folder, word };
        match models.iter_mut().find(|other| other.group == group && other.name == model) {
            Some(other) => other.versions.push(version),
            None => models.push(Model { group, name: model, versions: vec![version], chosen: 0 }),
        }
    }
    models.sort_by_cached_key(|model| model.name.to_lowercase());
    for model in &mut models {
        model.versions.sort_by_cached_key(|version| version.word.to_lowercase());
    }
    models
}

/// How the list places a car, and the cars of the install, read once.
pub(in crate::devtools) struct Spawner {
    group: Group,
    parked: bool,
    towards: bool,
    /// How far ahead a parked car stands, and one that drives comes.
    metres: [f32; 2],
    colour: Option<[u8; 3]>,
    models: Option<Vec<Model>>,
}

impl Default for Spawner {
    fn default() -> Self {
        Self {
            group: Group::default(),
            parked: true,
            towards: false,
            metres: [PARKS, COMES],
            colour: None,
            models: None,
        }
    }
}

/// How far ahead a parked car stands, and one that drives comes, until it is changed.
const PARKS: f32 = 10.0;
const COMES: f32 = 40.0;

impl Spawner {
    /// One that lists these: the folder and the name of each traffic car.
    #[cfg(test)]
    pub(super) fn listing(cars: &[(&str, &str)]) -> Self {
        let cars = cars.iter().map(|(folder, name)| (Group::Traffic, (*folder).to_owned(), (*name).to_owned()));
        Self { models: Some(models(cars.collect())), ..Default::default() }
    }

    pub(in crate::devtools) fn loaded(&self) -> bool {
        self.models.is_some()
    }

    /// Read the cars of the install, the first time the panel is up. `names`: folders and what the game calls the car.
    pub(in crate::devtools) fn load(&mut self, dir: Option<&game_install::GameDir>, names: &[(String, String)]) {
        let Some(dir) = dir.filter(|_| self.models.is_none()) else { return };
        let tables = nfsmw_data::car::CarTables::load(dir).ok();
        let folders = nfsmw_data::car::list(dir).into_iter().filter(|folder| !is_part(folder));
        let cars = folders.map(|folder| {
            let named = names.iter().find(|(of, _)| *of == folder).map(|(_, name)| name.as_str());
            let name = named.or_else(|| nfsmw_data::car::mods::display_name(&folder)).unwrap_or(&folder).to_owned();
            (Group::of(&kind_of(&folder, tables.as_ref())), folder, name)
        });
        self.models = Some(models(cars.collect()));
    }

    /// A police car that drives comes from the pursuit, at the pursuit's own place.
    fn is_of_the_pursuit(&self) -> bool {
        self.group == Group::Police && !self.parked
    }

    /// The console line that puts `car` on the road.
    fn command(&self, car: &str) -> String {
        if self.is_of_the_pursuit() {
            return format!("pursuit cop {car}");
        }
        let mut line = format!("traffic spawn {car} {:.0}", self.metres[usize::from(!self.parked)]);
        if self.parked {
            line += " parked";
        }
        if self.towards {
            line += " oncoming";
        }
        if let Some([r, g, b]) = self.colour {
            line += &format!(" #{r:02X}{g:02X}{b:02X}");
        }
        line
    }
}

pub(super) fn show(ui: &mut egui::Ui, state: &mut State, spawner: &mut Spawner, asks: &mut Vec<Ask>) {
    placed(ui, state.placed_cars, asks);
    kit::heading(ui, "Put a car on the road");
    let does = |parked: &bool| match parked {
        true => "Parks".to_owned(),
        false => "Drives".to_owned(),
    };
    let help = "A parked car stands right in front of you. One that drives comes on the nearest lane.";
    kit::pick_named(ui, "The car", &mut spawner.parked, &[true, false], None, does, help);
    let why = "Police cars that drive come 40 m ahead of you, and join a running pursuit.";
    kit::needs(ui, !spawner.is_of_the_pursuit(), why, |ui| {
        let faces = |towards: &bool| match towards {
            true => "Me".to_owned(),
            false => "Away".to_owned(),
        };
        kit::pick_named(ui, "Faces", &mut spawner.towards, &[false, true], None, faces, "");
        let range = match spawner.parked {
            true => 5.0..=100.0,
            false => 10.0..=250.0,
        };
        let metres = &mut spawner.metres[usize::from(!spawner.parked)];
        let help = "A parked car moves on a little when its place is taken.";
        kit::slider(ui, "Ahead of me", metres, range, None, Fmt::unit(" m"), help);
        let help = "Paints the body. A car with a livery, such as most traffic cars mods add, keeps its own.";
        kit::colour_or(ui, "Color", &mut spawner.colour, ([150, 20, 24], "Its own"), help);
    });
    kit::pick_named(ui, "Cars", &mut spawner.group, &Group::ALL, None, |group| group.name().to_owned(), "");
    let command = |spawner: &Spawner, folder: &str| Ask::Command(spawner.command(folder));
    let Some(models) = &spawner.models else {
        kit::note(ui, "The cars of the install are not read yet.");
        return;
    };
    let shown: Vec<usize> = (0..models.len()).filter(|at| models[*at].group == spawner.group).collect();
    let entries: Vec<Entry> = shown.iter().map(|at| models[*at].entry()).collect();
    let help = "Enter puts it there; the first time it takes a few seconds to load. Left and right change its kind.";
    match kit::list(ui, "spawn", &entries, help) {
        Some(Asked::Take(at)) => asks.push(command(spawner, &models[shown[at]].version().folder)),
        Some(Asked::Vary { at, forward }) => {
            if let Some(models) = &mut spawner.models {
                models[shown[at]].vary(forward);
            }
        }
        Some(Asked::Remove(_)) | None => {}
    }
}

/// The cars that were put on the road before: stop them, let them go, take them away.
fn placed(ui: &mut egui::Ui, count: usize, asks: &mut Vec<Ask>) {
    kit::heading(ui, "Cars you put here");
    kit::stat(ui, "On the road", &count.to_string());
    kit::needs(ui, count > 0, "Put a car on the road first.", |ui| {
        let help = "Stop holds them where they are. Drive lets them join the traffic.";
        if let Some(at) = kit::buttons(ui, "Move", &["Stop", "Drive"], help) {
            asks.push(Ask::Command(["traffic hold", "traffic hold off"][at].to_owned()));
        }
        if let Some(at) = kit::buttons(ui, "Remove", &["The last", "All"], "") {
            asks.push(Ask::Command(["traffic remove", "traffic remove all"][at].to_owned()));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_police_car_that_drives_is_asked_of_the_pursuit_and_the_others_of_the_traffic() {
        let mut spawner = Spawner { metres: [8.0, 80.4], parked: false, towards: true, ..Default::default() };
        assert_eq!(spawner.command("VAN"), "traffic spawn VAN 80 oncoming");
        spawner.group = Group::Police;
        assert_eq!(spawner.command("COPSUV"), "pursuit cop COPSUV");
        spawner.parked = true;
        spawner.towards = false;
        spawner.colour = Some([255, 0, 16]);
        assert_eq!(spawner.command("COPSUV"), "traffic spawn COPSUV 8 parked #FF0010");
    }

    #[test]
    fn the_colours_of_a_model_are_one_row() {
        let car = |folder: &str, name: &str| (Group::Traffic, folder.to_owned(), name.to_owned());
        let cars = vec![car("VAN2", "Van (red)"), car("TAXI", "TAXI"), car("VAN1", "Van (cream)"), car("CAB", "Cab")];
        let mut models = models(cars);
        let rows: Vec<Entry> = models.iter().map(Model::entry).collect();
        let shown: Vec<_> = rows.iter().map(|row| (row.name.as_str(), row.detail.as_str(), row.varies)).collect();
        assert_eq!(shown, [("Cab", "CAB", false), ("TAXI", "", false), ("Van", "cream", true)]);
        assert!(rows[2].words.contains("VAN2"), "every folder is found");
        models[2].vary(false);
        assert_eq!(models[2].version().folder, "VAN2");
        models[2].vary(true);
        assert_eq!(models[2].version().folder, "VAN1");
    }

    #[test]
    fn cars_stand_under_what_they_do() {
        assert_eq!(Group::of(&Kind::ModPolice(String::new())), Group::Police);
        assert_eq!(Group::of(&Kind::ModBoth(String::new())), Group::Player);
        assert_eq!(Group::of(&Kind::Other), Group::Traffic);
    }
}
