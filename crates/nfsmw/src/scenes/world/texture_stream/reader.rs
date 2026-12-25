//! The thread that reads finer levels.

use std::sync::mpsc::{Receiver, Sender, channel};

use nfsmw_data::world::FinerLevels;

type Read = (usize, std::io::Result<Vec<u8>>);

pub(super) struct Reader {
    requests: Sender<(usize, FinerLevels)>,
    results: Receiver<Read>,
}

impl Reader {
    /// The thread ends when the reader is dropped, after the read it is on.
    pub fn start() -> Self {
        let (requests, asked) = channel::<(usize, FinerLevels)>();
        let (done, results) = channel();
        let work = move || {
            for (index, finer) in asked {
                let _trace = blackbox_trace::scope("Texture streaming: read");
                if done.send((index, finer.read())).is_err() {
                    return;
                }
            }
        };
        if let Err(error) = std::thread::Builder::new().name("texture-stream".into()).spawn(work) {
            log::error!("big textures stay coarse: no thread to read them: {error}");
        }
        Self { requests, results }
    }

    /// Returns whether there is a thread to read them.
    pub fn request(&self, index: usize, finer: FinerLevels) -> bool {
        self.requests.send((index, finer)).is_ok()
    }

    pub fn poll(&self) -> Option<Read> {
        self.results.try_recv().ok()
    }
}
