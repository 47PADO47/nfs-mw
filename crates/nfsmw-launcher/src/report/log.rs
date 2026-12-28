//! Keep actionable diagnostics and a short trace from our crates. Every line
//! still passes through the privacy filter, including the text after a panic.
use super::privacy::Filter;
use crate::play;
use regex::Regex;
use std::path::Path;
use std::sync::LazyLock;

pub(super) fn last(folder: &Path, filter: Option<&Filter>) -> String {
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
    let lines = log.map(|(_, path)| play::recent(&path, 512)).unwrap_or_default();
    let panic = lines.iter().any(|line| line.contains("panicked at"));
    let dump = dumps(folder)
        || std::env::var_os("LOCALAPPDATA").is_some_and(|root| dumps(&Path::new(&root).join("CrashDumps")));
    let data = match (panic, dump) {
        (true, true) => "Panic log and dump",
        (true, false) => "Panic log",
        (false, true) => "Dump found",
        _ => "None found",
    };
    let text = filter.map_or_else(|| "Log omitted for privacy".to_owned(), |filter| filtered(&lines, filter));
    format!("Last game exit code: {exit}\nCrash data: {data}\n\nLast log (filtered)\n{text}")
}

fn dumps(dir: &Path) -> bool {
    std::fs::read_dir(dir).into_iter().flatten().flatten().any(|entry| {
        let name = entry.file_name().to_string_lossy().to_ascii_lowercase();
        name.starts_with("nfsmw.") && name.ends_with(".dmp") && entry.file_type().is_ok_and(|t| t.is_file())
    })
}

pub(super) fn filtered(lines: &[String], filter: &Filter) -> String {
    static HEADER: LazyLock<Regex> =
        LazyLock::new(|| Regex::new(r"(?i)^\[?(?:\d{4}-\d\d-\d\dT[\d:.+Z-]+\s+)?(warn|error|info)\b").unwrap());
    static FRAME: LazyLock<Regex> = LazyLock::new(|| {
        Regex::new(
            r"^\s*(\d+):\s+(?:0x[\da-fA-F]+\s+-\s+)?(<?(?:nfsmw\w*|blackbox_\w+|game_install|save_store|ea_\w+)::.+)",
        )
        .unwrap()
    });
    static NUMBERED: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^\s*\d+:\s").unwrap());
    static HASH: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"::h[0-9a-f]{16}$").unwrap());
    let mut events = Vec::new();
    let mut panic_text = 0;
    let mut in_trace = false;
    let mut frames = 0;
    let mut own_frame = false;
    for line in lines {
        let trimmed = line.trim();
        let lower = trimmed.to_ascii_lowercase();
        let level = HEADER.captures(&lower).and_then(|caps| caps.get(1)).map(|m| m.as_str());
        match level {
            _ if lower.contains("panicked at") || lower.starts_with("panic:") => {
                panic_text = 3;
                in_trace = false;
                frames = 0;
            }
            Some(level) => {
                panic_text = 0;
                in_trace = false;
                if level == "info" && !startup(&lower) {
                    continue;
                }
            }
            None if lower.starts_with("stack backtrace:") || lower.starts_with("backtrace:") => {
                in_trace = true;
                own_frame = false;
                panic_text = 0;
                continue;
            }
            None if in_trace => {
                if NUMBERED.is_match(line) {
                    own_frame = false;
                    if frames < 5
                        && let Some(frame) = FRAME.captures(line)
                    {
                        let symbol = HASH.replace(&frame[2], "");
                        if let Some(clean) = filter.clean(&format!("{}: {symbol}", &frame[1])) {
                            events.push(clean);
                            frames += 1;
                            own_frame = true;
                        }
                    }
                    continue;
                }
                if !own_frame || !lower.starts_with("at ") || !lower.contains(".rs:") {
                    continue;
                }
                own_frame = false;
            }
            None if panic_text > 0 && !lower.starts_with("note:") => panic_text -= 1,
            None => continue,
        }
        if let Some(clean) = filter.clean(trimmed)
            && events.last() != Some(&clean)
        {
            events.push(clean);
        }
    }
    if events.is_empty() {
        return "No log available".into();
    }
    events[events.len().saturating_sub(24)..].join("\n")
}

fn startup(line: &str) -> bool {
    ["install:", "log file:", "renderer:", "graphics:", "adapter", "backend:", "resolution:", "upscaler:", "window:"]
        .iter()
        .any(|key| line.contains(key))
}
