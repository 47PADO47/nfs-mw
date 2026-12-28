use super::{Private, log, privacy::Filter};
use crate::paths::Paths;
use std::fs;
use std::path::Path;

fn filter(private: Private) -> Filter {
    let paths = Paths {
        config: "D:/My Profile/nfsmw/config/config.toml".into(),
        launcher: "D:/My Profile/nfsmw/config/launcher.toml".into(),
        build: "K:/The Launcher".into(),
        game: "K:/The Launcher/nfsmw.exe".into(),
        logs: "D:/My Profile/nfsmw/logs".into(),
    };
    Filter::new(&private, &paths, Some(Path::new("F:/My Game")), Path::new("D:/My Profile/MODS")).unwrap()
}

#[test]
fn keep_the_timestamp_module_and_message_with_only_the_personal_parts_removed() {
    let lines = [
        r"[2026-03-15T20:48:17Z INFO  nfsmw] install: f:\MY Game\Global (from config)",
        "[2026-03-15T20:48:17Z INFO  nfsmw::app::render] renderer: native on GPU (requested backend: vulkan)",
        "[2026-03-15T20:48:17Z INFO  nfsmw::frontend] skipped menu update",
        "[2026-03-15T20:48:17Z WARN  blackbox_modding::host::runtime] mod demo.traffic rejected: not in mods.allowed",
        r"[2026-03-15T20:48:18Z WARN  nfsmw::modding::textures] texture replacement: demo.lamps (priority 385): 2 file(s) under d:\my profile/Mods\Lamps Pack\private.dds",
        "[2026-03-15T20:48:28Z WARN  nfsmw::app::graphics] graphics: antialiasing: smaa -> off (dlss does its own anti-aliasing)",
        "[2026-03-15T21:15:46Z WARN  nfsmw::frontend::plugin] a menu step took 305 ms (on Dialog.fng): commands 305 ms",
        r#"[2026-03-15T21:15:47Z ERROR nfsmw::app::render] cannot open "K:\The Launcher\shaders\private.bin" (os error 2)"#,
        "ERROR renderer: device lost at renderer.rs:42:1 (DXGI_ERROR_DEVICE_REMOVED, 0x887A0005, VK_ERROR_INITIALIZATION_FAILED)",
    ].map(String::from);
    let text = log::filtered(&lines, &filter(Private(vec![])));
    assert!(text.contains("install: <game folder> (from config)"), "{text}");
    assert!(text.contains("2 file(s) under <mods folder>"), "{text}");
    assert!(text.contains(r#"cannot open "<launcher folder>" (os error 2)"#), "{text}");
    for i in [1, 3, 5, 6, 8] {
        assert!(text.contains(&lines[i]), "{text}");
    }
    assert!(!text.contains("skipped") && !text.contains("private"));
}

#[test]
fn redact_known_and_unknown_paths_and_accounts_in_warning_text() {
    let filter = filter(Private(vec!["jane doe".into(), "my-pc".into()]));
    for (path, expected) in [
        (r"F:\My Game\secret\private.bin", "<game folder>"),
        (r"d:\mY PrOfile\NFSMW\config\career\Jane Doe", "<profile folder>"),
        (r"\\MY-PC\Share Name\OneDrive - Work\Jane Doe\private.txt", "<path>"),
        (r"\\?\Z:\Users\Other\My Work (copy)\private.bin", "<path>"),
        ("//MY-PC/Shared Files/private", "<path>"),
        ("/home/other/My Files/private", "<path>"),
        ("Y:/UsErS/JanE Doe/OneDrive - Studio/private", "<path>"),
        (r"Y:\Users\O'Neil\Private Space\private.bin", "<path>"),
    ] {
        let line = format!("WARN nfsmw: Jane DOE on My-PC cannot open \"{path}\" (os error 5)");
        let expected = format!("WARN nfsmw: <name> on <name> cannot open \"{expected}\" (os error 5)");
        assert_eq!(filter.clean(&line).as_deref(), Some(expected.as_str()));
    }
}

#[test]
fn addresses_credentials_and_payloads_do_not_survive_inside_diagnostics() {
    let filter = Filter::default();
    for secret in [
        "jane+tag@example.net",
        "192.0.2.1:8080",
        "[2001:db8::a]:8080",
        "[fe80::a%3]:8080",
        "fe80::1",
        "::1",
        "https://example.net/private?token=short&user=jane",
        "ghp_Ab12Cde",
        "github_pat_123456",
        "0123456789abcdef01234567",
        "Ai8sH_097JKls923-456xyz77665544",
        "Authorization: Bearer short",
        "access_token=short",
        "password: short",
        "save payload: short",
        "player_name = 'Jane Doe'",
        "alias: Jane",
        "profile=\"Jane Doe\"",
    ] {
        let line = format!("[ERROR nfsmw::net] connection failed for {secret}");
        let text = filter.clean(&line).unwrap();
        assert!(text.starts_with("[ERROR nfsmw::net] connection failed for <"), "{text}");
        assert!(!text.contains(secret) && !text.contains("short") && !text.contains("Jane"), "{text}");
    }
    assert_eq!(filter.clean("ERROR\0bad"), None);
    assert_eq!(filter.clean(&"x".repeat(2050)), None);
}

#[test]
fn suppress_names_from_the_career_save_slots_alias_indexes_and_lan_preferences() {
    let tmp = tempfile::tempdir().unwrap();
    let saves = tmp.path().join("saves");
    fs::create_dir_all(&saves).unwrap();
    fs::create_dir_all(tmp.path().join("career/River Driver")).unwrap();
    fs::write(saves.join("TrackSlot.sav"), b"never read this").unwrap();
    fs::write(saves.join("aliases.toml"), "'Nitro Kid' = 'other-slot'").unwrap();
    let mut index = vec![0; 16];
    index.extend_from_slice(b"Game\x08\0\0\0'Blue Sky' = 'hidden-slot'");
    fs::write(saves.join("aliases.sav"), index).unwrap();
    let mut private = Private::local(&"net_name='Night Owl'".parse().unwrap());
    private.include_profile(&tmp.path().join("config.toml"));
    let filter = filter(private);
    for name in ["rIVER driver", "TrackSlot", "Nitro Kid", "other-slot", "blue SKY", "hidden-slot", "Night Owl"] {
        assert_eq!(filter.clean(name).as_deref(), Some("<name>"), "{name}");
    }
    assert_eq!(filter.clean("never read this").as_deref(), Some("never read this"));
}

#[test]
fn panic_and_our_first_frames_survive_a_long_trace_without_machine_paths() {
    let mut lines = [
        "thread 'main' panicked at renderer.rs:42:1:",
        "failed to create pipeline for Jane Doe: device lost (0x887A0005)",
        "stack backtrace:",
        "   0: std::panicking::begin_panic",
        "             at C:/rust/library/std/src/panic.rs:77:8",
        "   1: nfsmw::app::render::draw::h0123456789abcdef",
        r"             at E:\Users\Jane Doe\crates\nfsmw\src\renderer.rs:42:1",
        "   2: 0x00007ffdf0123456 - blackbox_gfx::device::submit",
        "             at /home/other/libs/blackbox-gfx/src/device.rs:17:8",
    ]
    .map(String::from)
    .to_vec();
    lines.extend((3..90).map(|i| format!(" {i}: nfsmw::render::frame_{i}")));
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join(crate::play::OUTPUT), lines.join("\n")).unwrap();
    let text = log::last(dir.path(), Some(&filter(Private(vec!["jane doe".into()]))));
    for wanted in [
        "Crash data: Panic log",
        "thread 'main' panicked at renderer.rs:42:1:",
        "failed to create pipeline for <name>: device lost (0x887A0005)",
        "1: nfsmw::app::render::draw\nat renderer.rs:42:1",
        "2: blackbox_gfx::device::submit\nat device.rs:17:8",
        "5: nfsmw::render::frame_5",
    ] {
        assert!(text.contains(wanted), "{text}");
    }
    for hidden in ["Jane", "Users", "other", "std::", "panic.rs", "0123456", "frame_6"] {
        assert!(!text.contains(hidden), "{text}");
    }
}
