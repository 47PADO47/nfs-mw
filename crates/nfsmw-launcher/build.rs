//! Gives the launcher its icon and name in Windows. The icon is drawn by `src/icon.rs`, so there is no picture file to keep.

#[path = "src/icon.rs"]
mod icon;

fn main() {
    println!("cargo:rerun-if-changed=build.rs");
    println!("cargo:rerun-if-changed=src/icon.rs");
    if std::env::var("CARGO_CFG_TARGET_OS").is_ok_and(|os| os == "windows") {
        embed();
    }
}

fn embed() {
    let folder = std::env::var("OUT_DIR").expect("cargo sets the output folder");
    let path = std::path::Path::new(&folder).join("launcher.ico");
    std::fs::write(&path, icon::file()).expect("write the icon");
    let path = path.to_str().expect("the output folder has a plain name");
    let mut resource = winresource::WindowsResource::new();
    resource.set_icon(path).set("FileDescription", "Most Wanted Launcher").set("ProductName", "Most Wanted Launcher");
    resource.compile().expect("put the icon in the program");
}
