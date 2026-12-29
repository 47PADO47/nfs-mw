//! One reviewed transaction per package. A failure only blocks its dependents.
use super::{Install, install};
use crate::i18n::t;
use crate::job::Progress;
use std::collections::{BTreeMap, BTreeSet};
use std::sync::atomic::{AtomicUsize, Ordering};

#[derive(Default, Debug)]
pub struct Outcome {
    pub installed: BTreeSet<String>,
    pub failed: BTreeMap<String, String>,
    pub remaining: usize,
}

impl Outcome {
    pub fn summary(&self) -> String {
        let total = self.installed.len() + self.failed.len() + self.remaining;
        let mut parts = vec![t!("sources-installed-count", installed = self.installed.len(), count = total)];
        if !self.failed.is_empty() {
            parts.push(t!("sources-failed-count", count = self.failed.len()));
        }
        if self.remaining > 0 {
            parts.push(t!("sources-cancelled-count", count = self.remaining));
        }
        parts.join(" ")
    }
}

pub struct Batch {
    pub requests: Vec<Install>,
    /// A player-picked local mod to add only after its reviewed requirements succeed.
    pub local: Option<crate::mod_files::Found>,
    current: AtomicUsize,
}

impl Batch {
    pub fn new(requests: Vec<Install>) -> Self {
        Self { requests, local: None, current: AtomicUsize::new(0) }
    }

    pub fn current(&self) -> usize {
        self.current.load(Ordering::Relaxed)
    }

    pub fn run(&self, progress: &Progress) -> Outcome {
        self.run_with(progress, install)
    }

    pub(super) fn run_with(
        &self,
        progress: &Progress,
        mut add: impl FnMut(&Install, &Progress) -> anyhow::Result<std::path::PathBuf>,
    ) -> Outcome {
        let mut result = Outcome::default();
        for (index, request) in self.requests.iter().enumerate() {
            if progress.stopped() {
                break;
            }
            progress.next_item();
            self.current.store(index, Ordering::Relaxed);
            let item = &request.entry;
            if let Some(id) = item.dependencies.keys().find(|id| result.failed.contains_key(*id)) {
                result.failed.insert(item.id.clone(), format!("Could not install {id}."));
                continue;
            }
            match add(request, progress) {
                Ok(_) => {
                    result.installed.insert(item.id.clone());
                }
                Err(_) if progress.stopped() => break,
                Err(error) => {
                    result.failed.insert(item.id.clone(), format!("{error:#}"));
                }
            }
        }
        result.remaining = self.requests.len() - result.installed.len() - result.failed.len();
        result
    }
}
