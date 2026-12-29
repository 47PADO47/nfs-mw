//! Optional graphics downloads share one UI in first-run setup and Settings.
use super::{
    theme,
    widgets::{self, Mark, Tone},
};
use nfsmw_config::settings::card::Card;

use crate::{
    app::App,
    job::{Job, take},
    vendor::{self, Adapter, Kit, State},
};
use eframe::egui::{Context, Key, RichText, ScrollArea, Ui};
use std::path::Path;

#[derive(Clone, Copy)]
enum Action {
    Read,
    Install,
    Remove,
}
struct Outcome {
    state: State,
    /// The FSR 4 button also fetches the Direct3D 12 files.
    directx: State,
    result: anyhow::Result<Option<String>>,
}

pub struct GraphicsFiles {
    checking: Option<Job<(Adapter, State, State, State)>>,
    adapter: Adapter,
    nvidia: State,
    directx: State,
    amd: State,
    work: Option<(Kit, Action, Job<Outcome>)>,
    terms: Option<(Kit, String)>,
    message: Option<(Kit, Mark, String)>,
    closing: bool,
}

impl GraphicsFiles {
    pub fn new(ctx: &Context, root: &Path) -> Self {
        let root = root.to_owned();
        let checking = cfg!(windows).then(|| {
            Job::start(ctx, move |_| {
                (vendor::detect(), Kit::Nvidia.state(&root), Kit::DirectX.state(&root), Kit::Amd.state(&root))
            })
        });
        Self {
            checking,
            adapter: Adapter::Unknown,
            nvidia: State::Missing,
            directx: State::Missing,
            amd: State::Missing,
            work: None,
            terms: None,
            message: None,
            closing: false,
        }
    }

    /// The card that was found, for the settings that depend on it.
    pub fn card(&self) -> Card {
        match self.adapter {
            Adapter::Rtx => Card::Rtx,
            Adapter::Radeon => Card::Radeon,
            Adapter::Other | Adapter::Unknown => Card::Unsure,
        }
    }

    pub fn busy(&self) -> bool {
        self.checking.is_some() || self.work.is_some()
    }
    pub fn open(&self) -> bool {
        self.terms.is_some() || self.work.is_some()
    }

    pub fn collect(&mut self, ctx: &Context) {
        if let Some((adapter, nvidia, directx, amd)) = take(&mut self.checking) {
            self.adapter = adapter;
            self.nvidia = nvidia;
            self.directx = directx;
            self.amd = amd;
        }
        if self.work.is_some() && ctx.input(|i| i.viewport().close_requested()) {
            ctx.send_viewport_cmd(eframe::egui::ViewportCommand::CancelClose);
            self.closing = true;
            self.close();
        }
        if self.open() && ctx.input_mut(|i| i.consume_key(Default::default(), Key::Escape)) {
            self.close();
        }
        let Some(result) = self.work.as_ref().and_then(|(_, _, job)| job.poll()) else { return };
        let Some((kit, action, job)) = self.work.take() else { return };
        if self.closing {
            ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);
            return;
        }
        let Some(done) = result else {
            self.message = Some((kit, Mark::Caution, "Could not finish. Please try again.".into()));
            return;
        };
        self.directx = done.directx;
        match kit {
            Kit::Nvidia => self.nvidia = done.state,
            Kit::DirectX => self.directx = done.state,
            Kit::Amd => self.amd = done.state,
        }
        let (mark, text) = match done.result {
            Ok(Some(terms)) => {
                self.terms = Some((kit, terms));
                return;
            }
            Ok(None) if matches!(action, Action::Remove) => (Mark::Good, "Optional files removed."),
            Ok(None) if kit == Kit::Amd => (Mark::Good, "Ready. Choose FSR 4 under Advanced graphics, Upscaler."),
            Ok(None) => (Mark::Good, "Ready for the next game start."),
            Err(_) if job.progress.stopped() => (Mark::Off, "Cancelled. Nothing was installed."),
            Err(e) => {
                log::warn!("{}: {e:#}", kit.label());
                let message = match action {
                    Action::Read => "Could not load the terms. Read the license files on the vendor’s release page.",
                    Action::Install => {
                        "Could not download or verify the files. You can play without them and try again later."
                    }
                    Action::Remove => "Could not remove the files. Close the game and check the folder.",
                };
                (Mark::Caution, message)
            }
        };
        self.message = Some((kit, mark, text.to_owned()));
    }

    fn close(&mut self) {
        if let Some((_, action, job)) = &self.work
            && !matches!(action, Action::Remove)
        {
            job.progress.stop();
        }
        self.terms = None;
    }

    fn start(&mut self, ctx: &Context, root: &Path, kit: Kit, action: Action) {
        self.message = None;
        let root = root.to_owned();
        self.work = Some((
            kit,
            action,
            Job::start(ctx, move |p| {
                let kits = || kit.with_needed(Kit::DirectX.state(&root));
                let result = match action {
                    Action::Read => kits()
                        .into_iter()
                        .map(|kit| kit.terms(p))
                        .collect::<anyhow::Result<Vec<_>>>()
                        .map(|terms| Some(terms.concat())),
                    Action::Install => kits().into_iter().try_for_each(|kit| kit.install(&root, p)).map(|()| None),
                    Action::Remove => kit.remove(&root).map(|()| None),
                };
                Outcome { state: kit.state(&root), directx: Kit::DirectX.state(&root), result }
            }),
        ));
    }

    pub fn overlay(&mut self, ui: &mut Ui) {
        if let Some((kit, action, job)) = &self.work {
            widgets::title(ui, kit.label());
            if matches!(action, Action::Remove) {
                widgets::quiet(ui, "Removing files…");
                return;
            }
            let text = match job.progress.part() {
                Some(part) => format!("Downloading   /   {:.0}%", part * 100.),
                None if job.progress.phase() > 0 => "Checking files and signatures…".into(),
                None => "Preparing…".into(),
            };
            widgets::strong(ui, text);
            widgets::progress(ui, job.progress.part());
            if job.progress.stopped() {
                widgets::quiet(ui, "Cancelling…");
                return;
            }
            if widgets::button(ui, Tone::Plain, "Cancel").clicked() {
                self.close();
            }
            return;
        }
        if let Some((kit, text)) = &self.terms {
            widgets::title(ui, "License terms");
            widgets::strong(ui, kit.label());
            if widgets::button(ui, Tone::Plain, "Back").clicked() {
                self.close();
                return;
            }
            ScrollArea::vertical().id_salt("vendor-terms").show(ui, |ui| {
                ui.set_max_width(ui.available_width() - 18.);
                widgets::text(ui, text);
            });
        }
    }
}

fn download_size(kits: &[Kit]) -> String {
    format!("{:.1} MB", kits.iter().map(|kit| kit.bytes()).sum::<u64>() as f64 / 1e6)
}

impl App {
    pub(super) fn vendor_row(&mut self, ui: &mut Ui, kit: Kit) {
        let files = &mut self.graphics_files;
        let state = match kit {
            Kit::Nvidia => files.nvidia,
            Kit::DirectX => files.directx,
            Kit::Amd => files.amd,
        };
        let setup = self.setup.is_some();
        if setup
            && state == State::Installed
            && let Some((what, Mark::Good, _)) = &files.message
            && *what == kit
        {
            let ready = match kit {
                Kit::Amd => "AMD FSR 4 files are installed.",
                _ => "NVIDIA DLSS and NVIDIA Reflex are installed.",
            };
            widgets::marked(ui, Mark::Good, ready);
        }
        if files.checking.is_some() || !kit.offered(state, files.adapter, setup) {
            return;
        }
        widgets::section(ui, kit.label());
        if let Some((what, mark, message)) = &files.message
            && *what == kit
        {
            widgets::marked(ui, *mark, message);
        }
        if self.running.is_some() {
            widgets::quiet(ui, "Close the game to change these files.");
            return;
        }
        let mut action = None;
        match state {
            State::Installed | State::Damaged => {
                match state {
                    State::Installed => widgets::quiet(ui, "Installed for this copy of the game."),
                    _ => widgets::marked(ui, Mark::Caution, "The files are incomplete. Remove them to download again."),
                }
                if widgets::button_sized(ui, Tone::Plain, "Remove files", 15.).clicked() {
                    action = Some(Action::Remove);
                }
            }
            State::Missing => {
                if kit == Kit::Nvidia && files.adapter == Adapter::Unknown {
                    widgets::quiet(ui, "Requires an NVIDIA RTX card. We couldn’t check your graphics card.");
                }
                let kits = kit.with_needed(files.directx);
                let vendors = kits.iter().map(|kit| kit.vendor()).collect::<Vec<_>>().join(", ");
                let size = download_size(&kits);
                widgets::quiet(ui, format!("Optional   /   {size}   /   Downloaded from {vendors} on GitHub"));
                if kit == Kit::Amd {
                    widgets::quiet(ui, "For Radeon cards that support FSR 4. Without these files the game uses FSR 3.");
                }
                ui.horizontal_wrapped(|ui| {
                    if widgets::button_sized(ui, Tone::Main, "Accept licenses and download", 15.).clicked() {
                        action = Some(Action::Install);
                    }
                    if ui.link(RichText::new("Read license terms").font(theme::strong(15.))).clicked() {
                        action = Some(Action::Read);
                    }
                });
                if files.message.as_ref().is_some_and(|(k, mark, _)| *k == kit && matches!(mark, Mark::Caution)) {
                    ui.hyperlink_to("Vendor release and license files", kit.page());
                }
            }
            State::Supplied => return,
        }
        if let Some(action) = action {
            files.start(ui.ctx(), &self.paths.build, kit, action);
        }
        ui.add_space(6.);
    }
}
