//! `nfsmw`: entry point of the NFS: Most Wanted rewrite.

#[cfg(feature = "mimalloc")]
#[global_allocator]
static GLOBAL: out_of_memory::Allocator = out_of_memory::Allocator;
#[cfg(all(feature = "mimalloc", windows, target_env = "gnu"))]
mod allocator;

mod app;
mod audio;
mod car_names;
mod carbon_city;
mod career;
mod cli;
mod commands;
mod devtools;
mod discord;
mod effect_variants;
mod engine_switch;
mod extra_options;
mod frontend;
mod garage;
mod grading;
mod gui;
mod hud;
mod i18n;
mod input;
#[cfg(feature = "mimalloc")]
mod memory_purge;
mod modding;
mod movie;
#[cfg(feature = "multiplayer")]
mod net;
mod notice;
mod out_of_memory;
mod palmont;
mod parity;
mod player_file;
mod preset_store;
mod save_format;
mod saves;
mod scenes;
mod settings;
mod traffic_requests;
mod ui;
mod viewer;
// The renderer does not call the weather model yet; it is tested on its own.
#[cfg_attr(not(test), allow(dead_code))]
mod weather;

use clap::Parser;

fn main() -> anyhow::Result<()> {
    if notice::run_if_asked() {
        return Ok(());
    }
    devtools::trace_from_start();
    #[cfg(feature = "mimalloc")]
    memory_purge::start();
    let cli = cli::Cli::parse();
    // A dedicated server logs as the server does (stderr and its config's log file, `net/dedicated.rs`).
    if !cli.is_dedicated() {
        devtools::install_logging();
    }
    out_of_memory::start();
    #[cfg(feature = "trace")]
    blackbox_bevy_render::init_tracing();
    commands::run(cli)
}
