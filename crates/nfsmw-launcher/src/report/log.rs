//! Logs can contain arbitrary mod output, command lines, player names and save data.
//! Retain only known levels, components and events. Never copy a substring of a line.
use crate::play;
use std::path::Path;

pub(super) fn last(folder: &Path) -> String {
    let status = folder.join(play::EXIT);
    let code = std::fs::metadata(&status)
        .ok()
        .filter(|m| m.len() <= 12)
        .and_then(|_| std::fs::read_to_string(status).ok()?.trim().parse::<i32>().ok());
    let exit = match code {
        Some(n) if n < 0 => format!("{n} ({:#010X})", n as u32),
        Some(n) => n.to_string(),
        None => "Unknown".into(),
    };
    let log = [folder.join("nfsmw.log"), folder.join(play::OUTPUT)]
        .into_iter()
        .filter_map(|path| {
            let meta = path.metadata().ok()?;
            (meta.len() > 0).then_some((meta.modified().ok()?, path))
        })
        .max_by_key(|(time, _)| *time);
    let lines = log.map(|(_, path)| play::tail(&path)).unwrap_or_default();
    let panic = lines.iter().any(|line| line.contains("panicked at"));
    let dump = dumps(folder)
        || std::env::var_os("LOCALAPPDATA").is_some_and(|root| dumps(&Path::new(&root).join("CrashDumps")));
    let data = match (panic, dump) {
        (true, true) => "Panic log and dump",
        (true, false) => "Panic log",
        (false, true) => "Dump found",
        _ => "None found",
    };
    format!("Last game exit code: {exit}\nCrash data: {data}\n\nLast log (filtered)\n{}", filtered(&lines))
}

fn dumps(dir: &Path) -> bool {
    std::fs::read_dir(dir).into_iter().flatten().flatten().any(|entry| {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        name.starts_with("nfsmw.") && name.ends_with(".dmp") && entry.file_type().is_ok_and(|t| t.is_file())
    })
}

pub(super) fn filtered(lines: &[String]) -> String {
    let mut events = Vec::new();
    for line in &lines[lines.len().saturating_sub(24)..] {
        let lower = line.to_ascii_lowercase();
        let event = describe(&lower);
        if events.last() != Some(&event) {
            events.push(event);
        }
    }
    if events.is_empty() {
        return "No log available".into();
    }
    events.join("\n")
}

fn describe(line: &str) -> String {
    let has = |needle: &&str| line.contains(*needle);
    let level =
        line.split(|c: char| !c.is_ascii_alphabetic()).filter(|word| !word.is_empty()).take(10).find_map(|word| {
            match word {
                "error" => Some("ERROR"),
                "warn" => Some("WARN"),
                "info" => Some("INFO"),
                "debug" => Some("DEBUG"),
                "trace" => Some("TRACE"),
                _ => None,
            }
        });
    let area = ["wgpu", "vulkan", "dx12", "dlss", "fsr", "renderer", "audio", "frontend", "world", "mods", "nfsmw"]
        .into_iter()
        .find(has);
    let event = [
        ("panicked at", "Panic"),
        ("access violation", "Access violation"),
        ("out of memory", "Out of memory"),
        ("outofmemory", "Out of memory"),
        ("device_lost", "Device lost"),
        ("device lost", "Device lost"),
        ("devicelost", "Device lost"),
        ("dxgi_error_device_removed", "Device removed"),
        ("dxgi_error_device_hung", "Device hung"),
        ("validation error", "Validation error"),
        ("shader", "Shader"),
        ("permission denied", "Permission denied"),
        ("access is denied", "Access denied"),
        ("not found", "Not found"),
        ("no such file", "Missing file"),
        ("cannot find", "Missing file"),
        ("timed out", "Timeout"),
        ("failed to load", "Load failed"),
        ("failed to open", "Open failed"),
        ("install:", "Install <game folder>"),
        ("log file:", "Log <log folder>"),
        ("adapter", "Graphics adapter"),
        ("pipeline", "Pipeline"),
        ("swapchain", "Swap chain"),
        ("loading", "Loading"),
        ("loaded", "Loaded"),
        ("starting", "Starting"),
        ("exiting", "Exiting"),
    ]
    .into_iter()
    .find_map(|(pattern, label)| line.contains(pattern).then_some(label));
    [level, area, Some(event.unwrap_or("<text omitted>"))].into_iter().flatten().collect::<Vec<_>>().join("  ")
}
