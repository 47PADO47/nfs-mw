//! Save slots in one folder, and an alias index that gives slots friendly names.
//!
//! A slot is a file `<slot>.sav` whose name is checked (letters, digits, `-` and `_`, up to 64 characters), so a
//! slot can never reach outside the folder. A write goes to a temporary file that then replaces the slot
//! ([`replace_file`]), so a crash mid-write leaves the old save whole. The alias index is `aliases.toml` in the same folder. The crate
//! reads and writes bytes only; what a save holds is the caller's business.
//!
//! [`FileCache`] keeps data that can be made again in a folder of its own, within a size limit.

mod aliases;
mod cache;
pub mod digest;
mod replace;
mod store;

pub use aliases::{AliasError, Aliases};
pub use cache::{CacheKey, FileCache};
pub use replace::replace_file;
pub use store::{SaveStore, StoreError, check_slot_name};
