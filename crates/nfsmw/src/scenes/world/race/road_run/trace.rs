//! Optional local diagnostics for comparing a driver's pace with actual player runs.
use super::*;
use std::io::Write;

pub(super) struct Trace {
    file: std::fs::File,
    next: f32,
    last: [usize; 2],
    speed: f32,
}

impl Trace {
    pub(super) fn result(&mut self, text: &str) {
        let _ = writeln!(self.file, "{}", serde_json::json!({"result":text}));
    }

    pub(super) fn open(scene: &WorldScene, spawn: &RoadOrder, start: &RoadOrder, length: f32) -> Option<Self> {
        let dir = std::env::var_os("NFSMW_ROAD_LOG_DIR").filter(|p| !p.is_empty())?;
        let car = scene.players.lead()?;
        let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis();
        std::fs::create_dir_all(&dir).ok()?;
        let path = std::path::PathBuf::from(dir).join(format!("run-{stamp}.jsonl"));
        let mut file = std::fs::File::create_new(path).ok()?;
        let info = serde_json::json!({
            "start": car.position().to_array(), "heading": car.heading(), "base_boost": start.base_boost,
            "event": start.title.text(), "catch_up": start.catch_up, "ease_off": start.ease_off, "opponent": spawn.car.text(), "skill": spawn.skill, "performance": spawn.performance,
            "car": car.car_name, "levels": car.performance.levels, "junkman": car.performance.junkman,
            "tuning": car.tuning.profiles.get(car.tuning.active as usize), "meters": length
        });
        writeln!(file, "{info}").ok()?;
        Some(Self { file, next: 0., last: [0; 2], speed: 0. })
    }

    pub(super) fn sample(
        &mut self,
        scene: &WorldScene,
        time: f32,
        state: &RoadState,
        finish: [Option<f32>; 2],
        leg: [usize; 2],
        crossed: bool,
    ) {
        let Some(t) = scene.traffic.as_ref() else { return };
        let Some((_, position, speed)) = t.racers().find(|r| r.0 == SLOT) else { return };
        let drop = self.speed - speed;
        self.speed = speed;
        let contact = t.race_contact(SLOT);
        if !crossed
            && leg == self.last
            && drop < 2.
            && time < self.next
            && contact.as_ref().is_none_or(|(_, dv)| *dv < 2.)
        {
            return;
        }
        let Some((_, ai)) = t.racers_driving().find(|r| r.0 == SLOT) else { return };
        self.last = leg;
        let [player, rival] = state.progress;
        let row = serde_json::json!({"seconds":time, "player_m":player,"opponent_m":rival,
            "leg":leg, "finish":scene.route_blip().map(|b| b.position), "deviation":state.deviation,
            "wrong_level":state.wrong_level,"player":scene.players.lead().map(|p|p.position().to_array()), "player_mps":state.speed,
            "opponent":space::to_render(position.to_array()).to_array(), "opponent_mps":speed,
            "brake":ai.brake,"gas":ai.throttle,"steering":ai.steering,"target_mps":ai.target_speed,
            "nos":ai.nitrous,"force":ai.catch_up_force,"stand_in":ai.stand_in,"contact":contact,
            "lead_m":player-rival,"player_finish":finish[0],"opponent_finish":finish[1]});
        let _ = writeln!(self.file, "{row}");
        self.next = time + 0.5;
    }
}
