//! Optional local diagnostics for comparing a driver's pace with actual player runs.
use super::*;
use std::io::Write;

pub(super) struct Trace {
    file: std::fs::File,
    next: f32,
}

impl Trace {
    pub(super) fn open(scene: &WorldScene, spawn: &RoadOrder, start: &RoadOrder, length: f32) -> Option<Self> {
        let dir = std::env::var_os("NFSMW_ROAD_LOG_DIR").filter(|p| !p.is_empty())?;
        let car = scene.players.lead()?;
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis();
        std::fs::create_dir_all(&dir).ok()?;
        let path = std::path::PathBuf::from(dir).join(format!("run-{stamp}.jsonl"));
        let mut file = std::fs::File::create_new(path).ok()?;
        let info = serde_json::json!({
            "event": start.title.text(), "catch_up": start.catch_up, "ease_off": start.ease_off, "opponent": spawn.car.text(), "skill": spawn.skill, "performance": spawn.performance,
            "car": car.car_name, "levels": car.performance.levels, "junkman": car.performance.junkman,
            "tuning": car.tuning.profiles.get(car.tuning.active as usize), "meters": length
        });
        writeln!(file, "{info}").ok()?;
        Some(Self { file, next: 0. })
    }

    pub(super) fn sample(&mut self, time: f32, state: &RoadState, finish: [Option<f32>; 2], crossed: bool) {
        if !crossed && time < self.next {
            return;
        }
        let [player, rival] = state.progress;
        let row = serde_json::json!({"seconds":time, "player_m":player,"opponent_m":rival,
            "lead_m":player-rival,"player_finish":finish[0],"opponent_finish":finish[1]});
        let _ = writeln!(self.file, "{row}");
        self.next = time + 5.;
    }
}
