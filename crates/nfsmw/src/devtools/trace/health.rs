//! Bounded process health history. OS queries run on a worker; the frame only sends small snapshots.
#[cfg(windows)]
mod windows;
use crate::app::Host;
use blackbox_gfx::{GpuMemoryReport, GpuMemoryReporter, RenderBackend};
use serde_json::{Value, json};
use std::collections::VecDeque;
use std::sync::{Arc, Mutex, OnceLock, mpsc};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

const HISTORY: usize = 600;
/// How often the worker asks what the GPU allocator holds. The walk holds the allocator's lock for part of its 2 ms,
/// and a frame that creates a buffer then waits for it.
const GPU_INTERVAL: Duration = Duration::from_secs(5);
static MONITOR: OnceLock<Option<Monitor>> = OnceLock::new();

#[derive(Clone)]
struct Resources {
    at: Instant,
    values: Value,
}
#[derive(Clone)]
struct Snapshot {
    at: Instant,
    unix_ms: u64,
    sample: u64,
    memory: Vec<(&'static str, f64)>,
    recording: bool,
    resources: Option<Resources>,
}
/// What the frame hands to the worker once a second.
struct Observed {
    resources: Resources,
    gpu: Option<GpuMemoryReporter>,
}
struct Monitor {
    send: mpsc::SyncSender<Observed>,
    history: Arc<Mutex<VecDeque<Snapshot>>>,
}

/// The process's CPU seconds so far and its memory counters (`working_set_bytes`, `peak_working_set_bytes` ...), for
/// `--bench-seconds`. `None` and an empty list where the OS gives none.
pub(crate) fn process_counters() -> (Option<f64>, Vec<(&'static str, f64)>) {
    #[cfg(windows)]
    return (windows::cpu_seconds(), windows::sample());
    #[cfg(not(windows))]
    (None, Vec::new())
}

pub(super) fn unix_ms() -> u64 {
    SystemTime::now().duration_since(UNIX_EPOCH).unwrap_or_default().as_millis() as u64
}
/// The GPU allocator's last report, renewed on the worker every [`GPU_INTERVAL`].
#[derive(Default)]
struct GpuMemory {
    last: Option<(Instant, Option<GpuMemoryReport>)>,
}
impl GpuMemory {
    fn add_to(&mut self, values: &mut Value, reporter: Option<GpuMemoryReporter>) {
        if self.last.as_ref().is_none_or(|(at, _)| at.elapsed() >= GPU_INTERVAL) {
            self.last = Some((Instant::now(), reporter.and_then(|report| report())));
        }
        let gpu = self.last.as_ref().and_then(|(_, report)| report.as_ref());
        values["gpu_allocated_bytes"] = json!(gpu.map(|m| m.allocated_bytes));
        values["gpu_reserved_bytes"] = json!(gpu.map(|m| m.reserved_bytes));
        values["gpu_blocks"] = json!(gpu.map(|m| m.blocks));
        values["gpu_allocations"] = json!(gpu.map(|m| m.allocations));
        values["gpu_largest"] = json!(gpu.map(|m| &m.largest));
    }
}
fn monitor() -> Option<&'static Monitor> {
    MONITOR
        .get_or_init(|| {
            let (send, receive) = mpsc::sync_channel(1);
            let history = Arc::new(Mutex::new(VecDeque::new()));
            let output = Arc::clone(&history);
            let mut log = log_file();
            std::thread::Builder::new()
                .name("performance-health".into())
                .spawn(move || {
                    let mut resources = None;
                    let mut gpu = GpuMemory::default();
                    let mut sample = 0;
                    let mut next = Instant::now() + Duration::from_secs(1);
                    loop {
                        match receive.recv_timeout(next.saturating_duration_since(Instant::now())) {
                            Ok(Observed { resources: mut seen, gpu: reporter }) => {
                                gpu.add_to(&mut seen.values, reporter);
                                resources = Some(seen);
                            }
                            Err(mpsc::RecvTimeoutError::Disconnected) => return,
                            Err(mpsc::RecvTimeoutError::Timeout) => {}
                        }
                        if Instant::now() < next {
                            continue;
                        }
                        next = Instant::now() + Duration::from_secs(1);
                        sample += 1;
                        #[cfg(windows)]
                        let memory = windows::sample();
                        #[cfg(not(windows))]
                        let memory = Vec::new();
                        let snapshot = Snapshot {
                            at: Instant::now(),
                            unix_ms: unix_ms(),
                            sample,
                            memory,
                            recording: blackbox_trace::global().recording(),
                            resources: resources.clone(),
                        };
                        if let Some(file) = &mut log {
                            write_line(file, &snapshot);
                        }
                        if let Ok(mut history) = output.lock() {
                            retain(&mut history, snapshot);
                        }
                    }
                })
                .ok()?;
            Some(Monitor { send, history })
        })
        .as_ref()
}
/// `NFSMW_HEALTH_LOG`: a JSON-lines file that gets every sample as it is taken, for unattended memory runs that cannot
/// press F9. Replaced at start.
fn log_file() -> Option<std::io::LineWriter<std::fs::File>> {
    let path = std::env::var_os("NFSMW_HEALTH_LOG").filter(|path| !path.is_empty())?;
    match std::fs::File::create(&path) {
        Ok(file) => Some(std::io::LineWriter::new(file)),
        Err(error) => {
            log::warn!("health log {}: {error}", std::path::Path::new(&path).display());
            None
        }
    }
}

fn write_line(file: &mut impl std::io::Write, s: &Snapshot) {
    let memory: serde_json::Map<_, _> = s.memory.iter().map(|(name, value)| ((*name).into(), json!(value))).collect();
    let line = json!({"unix_ms": s.unix_ms, "sample_id": s.sample, "memory": memory,
        "resources": s.resources.as_ref().map(|r| &r.values)});
    let _ = writeln!(file, "{line}");
}

fn retain(history: &mut VecDeque<Snapshot>, snapshot: Snapshot) {
    if history.len() == HISTORY {
        history.pop_front();
    }
    history.push_back(snapshot);
}

pub(super) fn observe(renderer: &dyn RenderBackend, host: &Host) {
    let Some(monitor) = monitor() else { return };
    let stats = renderer.stats();
    let shadows = renderer.experiment_stats();
    let camera = host.scene.camera_readout();
    let values = json!({
        "meshes": stats.meshes, "textures": stats.textures,
        "surface_effect_vertices": stats.effect_capacities[0],
        "particle_effect_vertices": stats.effect_capacities[1], "streak_vertices": stats.streak_capacity,
        "shadow_cascades": shadows.cascades,
        "shadow_draws": shadows.shadow_draws,
        "shadow_instances": shadows.shadow_instances,
        "shadow_cached_cascades": shadows.shadow_cached_cascades,
        "shadow_map_mib": shadows.map_mib,
        "scene_status": host.scene.status(),
        "camera_position": camera.as_ref().map(|v| v.position),
        "camera_forward": camera.as_ref().map(|v| v.forward),
        "scene_changes": host.scene_changes,
    });
    let resources = Resources { at: Instant::now(), values };
    let _ = monitor.send.try_send(Observed { resources, gpu: renderer.memory_reporter() });
}

pub(super) fn record(last: &mut u64) {
    let Some(monitor) = monitor() else { return };
    let Ok(history) = monitor.history.try_lock() else { return };
    let Some(sample) = history.back().filter(|s| s.sample != *last) else { return };
    *last = sample.sample;
    let trace = blackbox_trace::global();
    let mut memory = sample.memory.clone();
    memory.extend([("sample_id", sample.sample as f64), ("sample_age_ms", sample.at.elapsed().as_secs_f64() * 1000.0)]);
    trace.counter("Process memory (OS sample)", &memory);
    if let Some(resources) = &sample.resources {
        let mut values: Vec<_> = [
            "meshes",
            "textures",
            "surface_effect_vertices",
            "particle_effect_vertices",
            "streak_vertices",
            "shadow_cascades",
            "shadow_draws",
            "shadow_instances",
            "shadow_cached_cascades",
            "shadow_map_mib",
            "scene_changes",
            "gpu_allocated_bytes",
            "gpu_reserved_bytes",
            "gpu_blocks",
            "gpu_allocations",
        ]
        .into_iter()
        .filter_map(|name| Some((name, resources.values[name].as_f64()?)))
        .collect();
        values.push(("sample_age_ms", resources.at.elapsed().as_secs_f64() * 1000.0));
        trace.counter("Resident resources", &values);
        trace.note("Scene snapshot", &resources.values.to_string());
    }
}

/// Called only by the export worker. Relative time uses Instant; wall clock is for external correlation.
pub(super) fn history(start: Instant, end: Instant) -> Value {
    let Some(monitor) = MONITOR.get().and_then(Option::as_ref) else { return json!([]) };
    let Ok(history) = monitor.history.lock() else { return json!([]) };
    Value::Array(
        history
            .iter()
            .filter(|s| s.at <= end)
            .map(|s| {
                let seconds = match s.at >= start {
                    true => s.at.duration_since(start).as_secs_f64(),
                    false => -start.duration_since(s.at).as_secs_f64(),
                };
                let memory: serde_json::Map<_, _> =
                    s.memory.iter().map(|(name, value)| ((*name).into(), json!(value))).collect();
                json!({"relative_seconds": seconds, "unix_ms": s.unix_ms, "sample_id": s.sample,
            "memory": memory, "trace_recording": s.recording, "resources": s.resources.as_ref().map(|r| &r.values),
            "resource_age_ms": s.resources.as_ref().map(|r| s.at.saturating_duration_since(r.at).as_secs_f64()*1000.0)})
            })
            .collect(),
    )
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn worker_keeps_memory_history_when_resource_producer_stops() {
        let monitor = monitor().expect("health worker");
        assert!(
            monitor
                .send
                .try_send(Observed {
                    resources: Resources { at: Instant::now(), values: json!({"meshes": 123}) },
                    gpu: Some(Box::new(|| Some(GpuMemoryReport { allocated_bytes: 77, ..Default::default() }))),
                })
                .is_ok()
        );
        let until = Instant::now() + Duration::from_secs(6);
        loop {
            if monitor.history.lock().unwrap().len() >= 2 {
                break;
            }
            assert!(Instant::now() < until, "health samples continue without another frame");
            std::thread::sleep(Duration::from_millis(20));
        }
        let start = Instant::now();
        let samples = history(start, start);
        let samples = samples.as_array().unwrap();
        assert!(samples.len() >= 2);
        assert!(samples.iter().all(|s| s["relative_seconds"].as_f64().unwrap() <= 0.0));
        assert_eq!(samples.last().unwrap()["resources"]["meshes"], 123);
        assert_eq!(samples.last().unwrap()["resources"]["gpu_allocated_bytes"], 77);
        assert!(samples.last().unwrap()["resource_age_ms"].as_f64().unwrap() >= 1000.0);
        #[cfg(windows)]
        assert!(samples.last().unwrap()["memory"]["private_commit_bytes"].as_f64().unwrap() > 0.0);
    }
    #[test]
    fn a_health_log_line_holds_the_memory_counters_and_resources() {
        let snapshot = Snapshot {
            at: Instant::now(),
            unix_ms: 7,
            sample: 3,
            memory: vec![("private_commit_bytes", 2048.0)],
            recording: false,
            resources: Some(Resources { at: Instant::now(), values: json!({"gpu_allocated_bytes": 5}) }),
        };
        let mut out = Vec::new();
        write_line(&mut out, &snapshot);
        let text = String::from_utf8(out).unwrap();
        assert_eq!(text.lines().count(), 1);
        let line: Value = serde_json::from_str(&text).unwrap();
        assert_eq!(line["sample_id"], 3);
        assert_eq!(line["memory"]["private_commit_bytes"], 2048.0);
        assert_eq!(line["resources"]["gpu_allocated_bytes"], 5);
    }
    #[test]
    fn history_retains_only_the_latest_ten_minutes_of_samples() {
        let mut history = VecDeque::new();
        for sample in 0..HISTORY as u64 + 5 {
            retain(
                &mut history,
                Snapshot {
                    at: Instant::now(),
                    unix_ms: sample,
                    sample,
                    memory: vec![],
                    recording: false,
                    resources: None,
                },
            );
        }
        assert_eq!(history.len(), HISTORY);
        assert_eq!(history.front().unwrap().sample, 5);
        assert_eq!(history.back().unwrap().sample, HISTORY as u64 + 4);
    }
}
