//! Starting the game, and saying what went wrong when it does not come up.

use crate::i18n::t;
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::{Path, PathBuf};
use std::process::{Child, Command, Stdio};
use std::time::{Duration, Instant};

use anyhow::{Context, Result, ensure};
use nfsmw_data::game::SPEC;

use crate::choices::Own;
use crate::config;
use crate::front;
use crate::paths::Paths;

/// A game that ends with an error this soon did not start.
const START: Duration = Duration::from_secs(60);
const SHOWN_LINES: usize = 60;
/// What the game writes to its output. Not a `.log`: the game clears those it does not know from this folder when it starts.
pub const OUTPUT: &str = "launcher-game.txt";

/// Only the last exit status, kept across launcher restarts alongside the captured output.
pub const EXIT: &str = "launcher-exit.txt";

/// Without this, Windows opens a terminal window for a program that writes text, since the launcher has none to share.
pub fn without_terminal(command: &mut Command) -> &mut Command {
    #[cfg(windows)]
    {
        const CREATE_NO_WINDOW: u32 = 0x0800_0000;
        std::os::windows::process::CommandExt::creation_flags(command, CREATE_NO_WINDOW);
    }
    command
}

/// The game while it runs.
pub struct Running {
    child: Child,
    since: Instant,
    output: PathBuf,
    log: PathBuf,
    /// The launcher waits for the game's window before it minimises.
    pub launcher_open: bool,
}

/// How a run ended badly.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Failure {
    starting: bool,
    code: Option<i32>,
    /// The end of what the game wrote.
    pub lines: Vec<String>,
    /// The folder with the whole log.
    pub folder: PathBuf,
}

impl Failure {
    pub fn told(&self) -> String {
        told(self.code, self.starting, &self.lines)
    }
}

/// The game's command line and surroundings. `rays`: ask for ray tracing whatever the settings file says.
/// `directx`: launch under DirectX 12 while keeping `backend = "auto"` in the config file.
fn command(paths: &Paths, own: &Own, game: Option<&Path>, rays: bool, directx: bool) -> Command {
    let mut command = Command::new(&paths.game);
    command.arg("play").current_dir(&paths.build);
    crate::vendor::configure(&mut command, &paths.build);
    if let Some(game) = game {
        // Over an older value in the player's environment or a `.env` file, which the game would follow before the config file.
        command.env(SPEC.env_var, game);
    }
    if let Some(mods) = &own.mods_dir {
        command.arg("--mods-dir").arg(mods);
    }
    if rays {
        command.env("BLACKBOX_RT_REFLECTIONS", "1").env("BLACKBOX_RT_SHADOWS", "1");
    }
    if directx {
        command.env("NFSMW_BACKEND", "dx12");
    }
    command
}

/// Start the game. `hidden` keeps it off the screen and silent, for a run that takes pictures of the launcher.
pub fn start(paths: &Paths, own: &Own, game: Option<&Path>, directx: bool, hidden: bool) -> Result<Running> {
    ensure!(paths.game.is_file(), t!("play-missing-exe", name = name(&paths.game)));
    std::fs::create_dir_all(&paths.logs).with_context(|| format!("making {}", paths.logs.display()))?;
    let output = paths.logs.join(OUTPUT);
    let file = File::create(&output).with_context(|| format!("writing {}", output.display()))?;
    let rays = config::read(&paths.config).is_ok_and(|config| own.asks_for_rays(&config));
    let mut command = command(paths, own, game, rays, directx);
    if hidden {
        // The game stays off the screen only for a run of a set length.
        command.args(["--offscreen", "--bench-seconds", "20", "--muted", "--no-discord"]);
    }
    command.stdin(Stdio::null()).stdout(file.try_clone()?).stderr(file);
    let child = without_terminal(&mut command).spawn().with_context(|| format!("starting {}", name(&paths.game)))?;
    let _ = std::fs::remove_file(paths.logs.join(EXIT));
    front::offer(child.id());
    Ok(Running { child, since: Instant::now(), output, log: paths.logs.join("nfsmw.log"), launcher_open: true })
}

fn name(path: &Path) -> String {
    path.file_name().unwrap_or_default().to_string_lossy().into_owned()
}

impl Running {
    /// `None` while the game runs; then whether it ended well.
    pub fn poll(&mut self) -> Option<Result<(), Failure>> {
        let status = self.child.try_wait().ok()??;
        if let Some(code) = status.code() {
            let _ = std::fs::write(self.output.with_file_name(EXIT), code.to_string());
        }
        if status.success() {
            return Some(Ok(()));
        }
        let mut lines = tail(&self.output);
        if lines.is_empty() {
            lines = tail(&self.log);
        }
        let starting = self.since.elapsed() < START;
        let folder = self.output.parent().map(Path::to_path_buf).unwrap_or_default();
        Some(Err(Failure { starting, code: status.code(), lines, folder }))
    }
}

/// The last lines of a log, without colour codes.
fn tail(path: &Path) -> Vec<String> {
    recent(path, SHOWN_LINES)
}

/// A long backtrace can push the panic itself off the short crash screen.
pub fn recent(path: &Path, count: usize) -> Vec<String> {
    let Ok(mut file) = File::open(path) else { return Vec::new() };
    let length = file.metadata().map_or(0, |m| m.len());
    let mut bytes = Vec::new();
    const LIMIT: u64 = 64 * 1024;
    if file.seek(SeekFrom::Start(length.saturating_sub(LIMIT))).is_err()
        || file.take(LIMIT).read_to_end(&mut bytes).is_err()
    {
        return Vec::new();
    }
    let text = String::from_utf8_lossy(&bytes);
    let lines: Vec<&str> = text.lines().filter(|line| !line.trim().is_empty()).collect();
    lines[lines.len().saturating_sub(count)..].iter().map(|line| plain(line)).collect()
}

fn plain(line: &str) -> String {
    let mut parts = line.split('\u{1b}');
    let first = parts.next().unwrap_or_default().to_owned();
    parts.fold(first, |line, part| line + part.split_once('m').map_or(part, |(_, rest)| rest))
}

/// What went wrong, in the game's own words when it gave any.
fn told(code: Option<i32>, starting: bool, lines: &[String]) -> String {
    let when = match starting {
        true => t!("play-did-not-start"),
        false => t!("play-stopped-with-error"),
    };
    let error = lines.iter().rev().find_map(|line| line.strip_prefix("Error: ").or(line.strip_prefix("error: ")));
    if let Some(error) = error {
        return t!("play-logged-error", when = when, error = error);
    }
    if lines.iter().any(|line| line.contains("panicked at")) {
        return t!("play-panic", when = when);
    }
    match code.map(|code| code as u32) {
        Some(0xC000_0135) => {
            t!("play-missing-dll", when = when)
        }
        Some(code) if code >= 0xC000_0000 => {
            t!("play-windows-error", when = when, code = format!("{code:#010X}"))
        }
        Some(code) => t!("play-exit-code", when = when, code = code.to_string()),
        None => when,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_failure_is_told_in_the_games_own_words_when_it_has_any() {
        let lines = |text: &str| text.lines().map(str::to_owned).collect::<Vec<_>>();
        let own = told(Some(1), true, &lines("INFO x\nError: the install is gone\n\nCaused by:\n    0: x"));
        assert_eq!(own, "The game did not start. It says: the install is gone");
        assert!(told(Some(2), true, &lines("error: unexpected argument")).ends_with("It says: unexpected argument"));
        assert!(told(Some(101), false, &lines("thread 'main' panicked at x.rs:1")).contains("fault in the game"));
        assert!(told(Some(0xC000_0135_u32 as i32), true, &[]).contains("DLL"));
        assert!(told(Some(0xC000_0005_u32 as i32), true, &[]).contains("0xC0000005"));
    }

    #[test]
    fn colour_codes_are_taken_out() {
        assert_eq!(plain("\u{1b}[33mWARN\u{1b}[0m text"), "WARN text");
    }

    #[test]
    fn the_players_choices_are_on_the_command_line() {
        let paths = Paths {
            config: "c/config.toml".into(),
            launcher: "c/launcher.toml".into(),
            logs: "logs".into(),
            game: "b/nfsmw.exe".into(),
            build: "b".into(),
        };
        let mut own = Own::read(&toml::Table::new(), &crate::updates::Build::default());
        assert_eq!(command(&paths, &own, None, false, false).get_args().collect::<Vec<_>>(), ["play"]);
        own.mods_dir = Some("my mods".into());
        let command = command(&paths, &own, Some(Path::new("chosen")), true, true);
        let game = command.get_envs().find(|(name, _)| *name == SPEC.env_var).and_then(|(_, value)| value);
        let backend = command.get_envs().find(|(name, _)| *name == "NFSMW_BACKEND").and_then(|(_, value)| value);
        assert_eq!(game, Some("chosen".as_ref()), "the game follows the launcher's choice");
        assert_eq!(backend, Some("dx12".as_ref()), "Automatic launches under DirectX 12 when needed");
        assert_eq!(command.get_args().collect::<Vec<_>>(), ["play", "--mods-dir", "my mods"]);
        assert_eq!(command.get_envs().count(), 4);
    }
}
