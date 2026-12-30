//! Friendly launcher wording for the mod host's typed rejections.

use blackbox_modding::host::RejectReason;
use nfsmw_config::modding::changes::FileChange;

use super::{Args, Language, current, t, text_for};

pub fn show(reason: &RejectReason, english: &str) -> String {
    if current() == Language::En {
        return english.to_owned();
    }
    match reason {
        RejectReason::FeatureOff { id, .. } if id == "palmont" => t!("sources-needs-palmont"),
        RejectReason::Manifest(error) => t!("reject-manifest", error = error.to_string()),
        RejectReason::ManifestMissing => t!("reject-no-manifest"),
        RejectReason::NotAllowed => t!("reject-not-allowed"),
        RejectReason::Duplicate { kept } => t!("reject-duplicate", version = kept),
        RejectReason::GameUnsupported { host } => t!("reject-game", game = host),
        RejectReason::GameVersion { minimum, current } => t!("reject-version", min = minimum, current = current),
        RejectReason::AbiNotOffered { module, host } => t!("reject-abi", required = module, host = host),
        RejectReason::InterfaceMissing { id } => t!("reject-interface", id = id),
        RejectReason::InterfaceVersion { id, required, offered } => {
            t!("reject-interface-version", id = id, required = required, offered = offered)
        }
        RejectReason::InstallMissing { name, .. } => t!("reject-install", name = name),
        RejectReason::InstallUnknown { id } => t!("reject-install-unknown", id = id),
        RejectReason::FeatureOff { name, .. } => t!("reject-feature-off", name = name),
        RejectReason::FeatureUnknown { id } => t!("reject-feature-unknown", id = id),
        RejectReason::Conflict { id, version } => t!("reject-conflict", id = id, version = version),
        RejectReason::DependencyMissing { id } => t!("reject-dependency", id = id),
        RejectReason::DependencyVersion { id, requirement, found } => {
            t!("reject-dependency-version", id = id, required = requirement, found = found)
        }
        RejectReason::DependencyRejected { id } => t!("reject-dependency-rejected", id = id),
        RejectReason::Cycle { members } => t!("reject-cycle", members = members.join(" -> ")),
        RejectReason::LibraryMissing { file } => t!("reject-library", file = file),
        RejectReason::LoadFailed(error) => t!("reject-load", error = error),
    }
}

/// The manager lists game version, installs and features first, in manifest order.
pub fn requirements(
    needs: &mut [nfsmw_config::modding::manager::Need],
    manifest: &blackbox_modding::host::Manifest,
    offer: &blackbox_modding::host::HostOffer,
) {
    let ru = |id: &str, args: Args| text_for(Language::Ru, id, &args);
    let version = manifest.min_game.iter().map(|min| {
        ru("need-game-version", Args::new().with("min", min.to_string()).with("current", &offer.game_version))
    });
    let installs = manifest.installs.iter().map(|need| {
        let install = offer.install(&need.id);
        let name = install.map_or(need.id.as_str(), |install| install.name.as_str());
        let state = match install.is_some_and(|install| install.dir.is_some()) {
            true => "found",
            false => "missing",
        };
        ru(
            "need-game-files",
            Args::new()
                .with("name", name)
                .with("state", state)
                .with("required", if need.required { "yes" } else { "no" }),
        )
    });
    let features = manifest.features.iter().map(|id| {
        let feature = offer.feature(id);
        let name = match id.as_str() {
            "palmont" => ru("need-palmont", Args::new()),
            _ => feature.map_or(id.as_str(), |feature| feature.name.as_str()).to_owned(),
        };
        let state = match feature.is_some_and(|feature| feature.on) {
            true => "on",
            false => "off",
        };
        ru("need-feature-state", Args::new().with("name", name).with("state", state))
    });
    for (need, text) in needs.iter_mut().zip(version.chain(installs).chain(features)) {
        need.text = text;
    }
}

pub fn sharing(file: &FileChange) -> String {
    if current() == Language::En {
        return file.sharing();
    }
    let name = match file.path.as_str() {
        "global/globalb.lzc" => t!("shared-car-parts"),
        "global/attributes.bin" => t!("shared-car-settings"),
        path => path.to_owned(),
    };
    t!("shared-with-mods", name = name, count = file.shared_with.len())
}
