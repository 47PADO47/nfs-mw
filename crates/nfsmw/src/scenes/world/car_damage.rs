//! The original's Car Damage option (`docs/specs/player-options.md`): off, no car shows dents, broken glass or broken
//! lamps, and hits add none. The hits themselves, their sparks and the cars' health stay.

pub use switch::{set, shown};

#[cfg(not(test))]
mod switch {
    use std::sync::atomic::{AtomicBool, Ordering};

    static SHOWN: AtomicBool = AtomicBool::new(true);

    pub fn set(on: bool) {
        SHOWN.store(on, Ordering::Relaxed);
    }

    pub fn shown() -> bool {
        SHOWN.load(Ordering::Relaxed)
    }
}

/// Per thread, so a test that turns the damage off leaves the others alone.
#[cfg(test)]
mod switch {
    use std::cell::Cell;

    thread_local!(static SHOWN: Cell<bool> = const { Cell::new(true) });

    pub fn set(on: bool) {
        SHOWN.set(on);
    }

    pub fn shown() -> bool {
        SHOWN.get()
    }
}
