//! The names in an archive or on a disc are someone else's: a name becomes a path only when it stays in the folder it is unpacked to
//! and Windows takes it as it is written.

use std::path::PathBuf;

/// Names Windows keeps for devices.
const DEVICES: [&str; 22] = [
    "con", "prn", "aux", "nul", "com1", "com2", "com3", "com4", "com5", "com6", "com7", "com8", "com9", "lpt1", "lpt2",
    "lpt3", "lpt4", "lpt5", "lpt6", "lpt7", "lpt8", "lpt9",
];

/// `name` as a path below the folder it is unpacked to, or `None` when it is not a safe one.
pub fn relative(name: &str) -> Option<PathBuf> {
    let name = name.replace('\\', "/");
    let parts: Vec<&str> = name.split('/').filter(|part| !part.is_empty() && *part != ".").collect();
    let rooted = name.starts_with('/');
    (!rooted && !parts.is_empty() && parts.iter().all(|part| is_plain(part))).then(|| parts.iter().collect())
}

fn is_plain(part: &str) -> bool {
    let stem = part.split('.').next().unwrap_or(part).trim_end().to_ascii_lowercase();
    let odd = |c: char| c.is_control() || matches!(c, ':' | '*' | '?' | '"' | '<' | '>' | '|');
    let reserved =
        matches!(stem.as_str(), "conin$" | "conout$" | "clock$" | "com¹" | "com²" | "com³" | "lpt¹" | "lpt²" | "lpt³");
    !reserved && part != ".." && !part.ends_with(['.', ' ']) && !part.contains(odd) && !DEVICES.contains(&stem.as_str())
}

#[test]
fn only_names_that_stay_inside_are_taken() {
    assert_eq!(relative("a/b\\c.txt"), Some(["a", "b", "c.txt"].iter().collect()));
    assert_eq!(relative("./a//b"), Some(["a", "b"].iter().collect()));
    for bad in [
        "../a",
        "a/../../b",
        "/etc/x",
        "\\\\host\\x",
        "C:/x",
        "a/C:x",
        "a/file.txt:stream",
        "nul",
        "COM¹.txt",
        "CONOUT$",
        "lpt²",
        "a/COM1.txt",
        "a./b",
        "a ",
        "",
    ] {
        assert_eq!(relative(bad), None, "{bad}");
    }
}
