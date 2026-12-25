//! The layers of the mod settings. The keys and the lists themselves are in `nfsmw-config`, which the launcher reads too.

use super::mods::{ALLOWLIST_KEY, DISABLED_KEY, ModsSettings, read_list};
use super::{Partial, Settings, env, file};

/// Resolve the mod settings: `cli` over the environment over the config file over the defaults.
pub fn load(cli: Partial) -> ModsSettings {
    let env = env::read(|name| std::env::var(name).ok());
    let config = Settings::config_path();
    let file = config.as_deref().map(file::read).unwrap_or_default();
    // A stock run loads no mod (`parity/stock.rs`).
    let mode = crate::parity::stock::mods_mode(cli.or(env).or(file).mods.unwrap_or_default());
    let (allowlist, disabled) = match config.as_deref() {
        Some(path) => (read_list(path, ALLOWLIST_KEY), read_list(path, DISABLED_KEY)),
        None => (Vec::new(), Vec::new()),
    };
    ModsSettings { mode, allowlist, disabled }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::settings::mods::ModsMode;

    #[test]
    fn the_command_line_layer_wins_over_the_file() {
        let cli = Partial { mods: Some(ModsMode::Off), ..Partial::default() };
        assert_eq!(cli.or(Partial::default()).mods, Some(ModsMode::Off));
    }
}
