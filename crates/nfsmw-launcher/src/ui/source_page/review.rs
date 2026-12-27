use super::{App, Browser, Context, Job, Mark, ScrollArea, Tone, Ui, size, widgets};

impl Browser {
    pub(crate) fn review(&mut self, ui: &mut Ui) -> bool {
        if let Some((batch, job)) = &self.running {
            let at = batch.current();
            let item = &batch.requests[at].entry;
            let count = batch.requests.len();
            widgets::title(ui, "Installing mods");
            widgets::card(ui, |ui| {
                widgets::section(ui, &format!("Mod {} of {count}", at + 1));
                widgets::strong(ui, &item.name);
                let step = match job.progress.phase() {
                    0 => "Connecting",
                    1 => "Downloading",
                    2 => "Unpacking and checking",
                    _ => "Backing up",
                };
                widgets::quiet(ui, format!("{step}   /   v{}   /   {}", item.version, size(item.size)));
                widgets::progress(ui, job.progress.part());
                ui.add_space(12.);
                let total = batch.requests.iter().map(|r| r.entry.size).sum();
                widgets::strong(ui, format!("Overall progress   /   {} total", size(total)));
                widgets::progress(ui, Some(at as f32 / count as f32));
                widgets::quiet(ui, "Cancelling keeps the mods already installed.");
                if job.progress.stopped() {
                    widgets::quiet(ui, "Stopping…");
                    return;
                }
                if widgets::button_sized(ui, Tone::Plain, "Cancel", 16.).clicked() {
                    job.progress.stop();
                }
            });
            return true;
        }
        let Some(batch) = self.confirm.clone() else { return false };
        let Some(list) = self.listing.clone() else { return false };
        widgets::title(ui, "Review installation");
        let total = batch.requests.iter().map(|r| r.entry.size).sum();
        let count = batch.requests.len();
        let noun = match count {
            1 => "mod",
            _ => "mods",
        };
        widgets::strong(ui, format!("{count} {noun}   /   {}   /   {}", size(total), list.snapshot.repo.slug));
        if let Some(local) = &batch.local {
            widgets::strong(ui, format!("Then add {} v{} from your local copy.", local.name, local.version));
        }
        widgets::marked(ui, Mark::Caution, "Only install mods from authors you trust.");
        ui.horizontal(|ui| {
            let label = match self.setup {
                true => "Confirm and play",
                false => "Confirm",
            };
            if widgets::button_sized(ui, Tone::Main, label, 16.).clicked() {
                self.confirm = None;
                self.report = None;
                let work = batch.clone();
                self.running = Some((batch.clone(), Job::start(ui.ctx(), move |p| work.run(p))));
            }
            if widgets::button_sized(ui, Tone::Plain, "Cancel", 16.).clicked() {
                self.confirm = None;
            }
        });
        ScrollArea::vertical().id_salt("review").show(ui, |ui| {
            ui.set_max_width(ui.available_width() - 14.);
            for (at, request) in batch.requests.iter().enumerate() {
                let item = &request.entry;
                let n = self.marks.order[at];
                let needed = self
                    .marks
                    .needed_by
                    .get(&n)
                    .map(|&parent| format!("   /   Needed by {}", list.mods[parent].name))
                    .unwrap_or_default();
                widgets::text(
                    ui,
                    format!("{}. {}   /   v{}   /   {}{needed}", at + 1, item.name, item.version, size(item.size)),
                );
                if let Some((v, origin)) = &request.previous {
                    let from = origin.as_deref().unwrap_or("a local folder or ZIP");
                    widgets::marked(ui, Mark::Caution, &format!("Replaces v{v} from {from}. A backup will be kept."));
                }
                if let Some(old) = &request.alternative {
                    widgets::marked(ui, Mark::Caution, &old.notice());
                }
                ui.separator();
            }
        });
        true
    }
}

impl App {
    pub(super) fn collect_batch(&mut self, ctx: &Context) {
        let Some(result) = self.browser.running.as_ref().and_then(|(_, job)| job.poll()) else { return };
        let Some((batch, job)) = self.browser.running.take() else { return };
        if self.browser.closing {
            ctx.send_viewport_cmd(eframe::egui::ViewportCommand::Close);
            return;
        }
        let Some(report) = result else {
            self.message = Some((Mark::Bad, "Installation stopped. Check Installed mods.".into()));
            self.read_library(ctx);
            return;
        };
        let browser = &mut self.browser;
        if let Some(list) = &browser.listing {
            let remaining = |n: &usize| !report.installed.contains(&list.mods[*n].id);
            browser.marks.roots.retain(remaining);
            browser.marks.order.retain(remaining);
            browser.marks.needed_by.retain(|n, parent| remaining(n) && remaining(parent));
            if let Some(&first) = browser.marks.order.first() {
                browser.selected = first;
                browser.category = None;
                browser.search.clear();
                browser.status = Default::default();
            }
        }
        browser.skipped.clear();
        let success = report.failed.is_empty() && report.remaining == 0 && !job.progress.stopped();
        if success && let Some(found) = &batch.local {
            browser.back();
            self.add_mod(ctx, found.clone());
            return;
        }
        let play = browser.setup && success;
        browser.report = Some(report);
        self.reload(ctx);
        if play {
            self.play(ctx);
        }
    }
}
