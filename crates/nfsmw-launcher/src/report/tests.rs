use super::*;
use std::fs;

#[test]
fn no_free_text_from_the_log_survives() {
    let events = [
        r"[INFO nfsmw] install: D:\Users\Jane Doe\OneDrive - My Company\Game Data",
        r"ERROR renderer failed to open e:/uSeRs/JANE DOE/OneDrive /Documents/Game/profile",
        r"warn audio not found \\MY-PC\My Share\Private Name/a.mp3",
        "[WARN renderer] pipeline validation error",
        r"info mods loaded /home/Jane Doe/.local/data/save.sav",
        "Player: Wild Racer / e-mail: jane@example.net / IPv4 192.0.2.1 / IPv6 2001:db8::1",
        "Authorization: Bearer ghp_123456abcdef\nsave contents are private",
        "https://example.net/private?token=abcdef&body=unsafe",
        "thread 'Jane' panicked at C:/WoRk/Secret.rs:23:4",
    ]
    .map(String::from);
    assert_eq!(
        log::filtered(&events),
        "INFO  nfsmw  Install <game folder>\nERROR  renderer  Open failed\nWARN  audio  Not found\nWARN  renderer  Validation error\nINFO  mods  Loaded\n<text omitted>\nPanic"
    );
}

#[test]
fn the_latest_log_is_bounded_and_only_the_exit_number_and_crash_presence_are_kept() {
    let tmp = tempfile::tempdir().unwrap();
    let dir = tmp.path();
    assert!(log::last(dir).contains("No log available"));
    fs::write(dir.join(crate::play::EXIT), "private").unwrap();
    assert!(log::last(dir).contains("exit code: Unknown"));
    fs::write(dir.join(crate::play::EXIT), "-1073741819").unwrap();
    fs::write(dir.join("nfsmw.exe.1234.dmp"), "private dump").unwrap();
    fs::write(dir.join("nfsmw.log"), format!("{}[ERROR wgpu] device lost\n", "permission denied\n".repeat(9000)))
        .unwrap();
    let text = log::last(dir);
    assert!(text.contains("0xC0000005"));
    assert!(text.contains("Dump found"));
    assert!(text.ends_with("ERROR  wgpu  Device lost"));
    assert!(!text.contains("private") && !text.contains("1234"));
    assert!(
        !log::filtered(&["Starting".into()].into_iter().chain(vec!["Loaded".into(); 24]).collect::<Vec<_>>())
            .contains("Starting")
    );
}

#[test]
fn reject_paths_accounts_addresses_and_credentials_in_model_names_and_mods() {
    let private = Private(vec!["jane".into(), "my-pc".into()]);
    for name in [
        r"X:\Folder Name\Game",
        "D:/OneDrive - Work/Car",
        r"\\Server\Mods",
        "jAnE.mods",
        "mY-pC",
        "a@example.org",
        "192.0.2.1",
        "test.192.0.2.1.extra",
        "2001:db8::1",
        "GHP_abcd",
        "github_pat_123",
        "access_token",
        "0123456789abcdef0123456789abcdef",
        "words\nanother line",
    ] {
        assert_eq!(private.model(name), "Unknown", "{name}");
        assert_eq!(private.modification(name, "1.2.3-beta+Jane"), "<mod> 1.2.3");
    }
    assert_eq!(private.model("Intel(R) Core(TM) i7 @ 3.40GHz"), "Intel(R) Core(TM) i7");
    assert_eq!(private.modification("example.road-pack", "2.0.0"), "example.road-pack 2.0.0");
}

#[test]
fn settings_use_known_choices_and_never_repeat_arbitrary_values() {
    let mut config: Table = r#"
        resolution = "1920x1200"
        backend = "dx12"
        ui_style = "remastered"
        upscaler = "auto"
        upscale_quality = "by-resolution"
        ray_tracing = "off"
        player = "private"
    "#
    .parse()
    .unwrap();
    let took = "upscaler='dlss'\nupscale_quality='balanced'".parse().unwrap();
    assert_eq!(choice(&config, &took, "backend"), "DirectX 12");
    let text = graphics(&config, &took, false);
    for expected in ["1920x1200", "Remastered", "Auto (DLSS)", "Auto (Balanced)", "Ray tracing: Off"] {
        assert!(text.contains(expected), "{text}");
    }
    for key in ["resolution", "ui_style", "upscaler", "upscale_quality", "backend"] {
        config.insert(key.to_owned(), "private".into());
    }
    assert_eq!(choice(&config, &took, "backend"), "Unknown");
    assert!(!graphics(&config, &took, false).contains("private"));
}

#[test]
fn the_link_matches_the_form_and_contains_only_the_two_preview_lines() {
    let build = Build {
        version: Some("0.1.1".into()),
        revision: Some("abcdef0123".repeat(4)),
        repository: Some("example.org/other".into()),
        ..Build::default()
    };
    let hardware = Hardware {
        os: "Windows 11".into(),
        gpu: vec!["RTX 4080".into(), "Other GPU".into()],
        cpu: "Processor".into(),
        ram: "16 GiB".into(),
    };
    let report = Report::new(version(&build), hardware, "Vulkan", "private &title=oops\nmods\nlog");
    assert!(
        report.text.starts_with("Game and launcher: 0.1.1 (abcdef012)\nWindows 11 · GPU: RTX 4080 · API: Vulkan\n")
    );
    let url = report.url();
    let form = include_str!("../../../../.github/ISSUE_TEMPLATE/bug_report.yml");
    assert!(url.starts_with("https://github.com/47PADO47/nfs-mw/issues/new?template=bug_report.yml&version=0.1.1%20%28abcdef012%29&diagnostics=Windows%2011"));
    assert_eq!(url.matches('&').count(), 2);
    assert!(url.len() < 1024 && url.contains("Paste%20the%20full%20report"));
    assert_eq!(encode("&?/#\n="), "%26%3F%2F%23%0A%3D");
    for id in ["version", "diagnostics"] {
        assert!(form.lines().any(|line| line.trim() == format!("id: {id}")));
    }
    for hidden in ["private", "title", "Processor", "16%20GiB", "Other", "example.org", "mods", "log"] {
        assert!(!url.contains(hidden));
    }
}
