//! Link settings of the game binary.
//!
//! The window's event loop has to run on the main thread, so the main thread cannot be swapped for one with a bigger
//! stack. Windows gives it 1 MiB, and a dev build (Cranelift, large stack frames) setting up the app was at that limit:
//! one more command-line field overflowed it. The binaries get 8 MiB on MSVC targets, as the other platforms' main
//! threads have.
//!
//! The executable's icon is our own drawing (`src/app/icon.rs`), so there is no picture file to keep. The window shows the
//! same one.
//!
//! The source revision (`NFSMW_BUILD_REVISION`, `NFSMW_BUILD_DIRTY`) is stamped for the pursuit trace's
//! `session.json`; without Git both stay unset and the trace says "unknown".

use std::path::Path;

#[path = "src/app/icon.rs"]
mod icon;

/// The sizes Windows picks from.
const ICON_SIZES: [usize; 7] = [16, 20, 24, 32, 48, 64, 256];

fn main() {
    let msvc = std::env::var("CARGO_CFG_TARGET_ENV").is_ok_and(|env| env == "msvc");
    if msvc {
        println!("cargo:rustc-link-arg-bins=/STACK:8388608");
    }
    embed_icon();
    stamp_revision();
}

fn git(args: &[&str]) -> Option<String> {
    let out = std::process::Command::new("git").args(args).output().ok()?;
    out.status.success().then(|| String::from_utf8_lossy(&out.stdout).trim().to_owned())
}

/// Stamps the revision. The script reruns only when Git's `HEAD`, the branch it names or the index changes (a checkout,
/// a commit, a staged change), not on every source edit, so the dirty flag is as of the last of those.
fn stamp_revision() {
    println!("cargo:rerun-if-changed=build.rs");
    let Some(revision) = git(&["rev-parse", "HEAD"]) else { return };
    let branch = git(&["symbolic-ref", "-q", "HEAD"]);
    let watched = ["HEAD", "index"].into_iter().map(str::to_owned).chain(branch);
    for name in watched {
        // A packed branch has no file of its own; a missing path would rerun the script on every build.
        if let Some(path) = git(&["rev-parse", "--git-path", &name]).filter(|path| Path::new(path).exists()) {
            println!("cargo:rerun-if-changed={path}");
        }
    }
    println!("cargo:rustc-env=NFSMW_BUILD_REVISION={revision}");
    let dirty = git(&["status", "--porcelain", "--untracked-files=no"]).is_some_and(|s| !s.is_empty());
    println!("cargo:rustc-env=NFSMW_BUILD_DIRTY={}", u8::from(dirty));
}

fn embed_icon() {
    println!("cargo:rerun-if-changed=src/app/icon.rs");
    if !std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        return;
    }
    let folder = std::env::var("OUT_DIR").expect("cargo sets the output folder");
    let path = Path::new(&folder).join("game.ico");
    std::fs::write(&path, icon_file()).expect("write the icon");
    let path = path.to_str().expect("the output folder has a plain name");
    winresource::WindowsResource::new().set_icon(path).compile().expect("put the icon in the program");
}

/// The icon in every size, as a Windows icon file.
fn icon_file() -> Vec<u8> {
    let images = ICON_SIZES.map(|size| (size, bitmap(size)));
    let mut file = Vec::new();
    [0u16, 1, ICON_SIZES.len() as u16].iter().for_each(|word| file.extend(word.to_le_bytes()));
    let mut offset = 6 + 16 * ICON_SIZES.len();
    for (size, image) in &images {
        // 256 is written as 0.
        file.extend([*size as u8, *size as u8, 0, 0, 1, 0, 32, 0]);
        file.extend((image.len() as u32).to_le_bytes());
        file.extend((offset as u32).to_le_bytes());
        offset += image.len();
    }
    images.into_iter().for_each(|(_, image)| file.extend(image));
    file
}

/// One size: a header, the pixels from the bottom row up, and a mask that hides nothing, since the pixels have their own
/// alpha.
fn bitmap(size: usize) -> Vec<u8> {
    let mut image = Vec::new();
    [40, size as u32, size as u32 * 2].iter().for_each(|word| image.extend(word.to_le_bytes()));
    image.extend([1, 0, 32, 0]);
    image.extend([0; 24]);
    for row in icon::draw(size).chunks_exact(size * 4).rev() {
        row.as_chunks::<4>().0.iter().for_each(|pixel| image.extend([pixel[2], pixel[1], pixel[0], pixel[3]]));
    }
    image.resize(image.len() + size.div_ceil(32) * 4 * size, 0);
    image
}
