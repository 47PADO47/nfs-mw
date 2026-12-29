//! Keep the rewrite's translation catalogue and the code in step (`docs/specs/localization.md` section 8):
//!
//! - every message id the code asks for (`t!("id"`, `Text::key("id"`, `Text::Key("id"`, `Title::Key("id"`,
//!   `i18n::text("id"`) is in the English catalogue;
//! - every English message is named somewhere in the code as a string literal;
//! - another language's catalogue has no message English lacks, and uses no variable the English message does not have.
//!
//! The catalogue is `crates/nfsmw/i18n/<locale>/*.ftl`. Messages are read line by line: a message starts at a line that
//! begins with its id and `=`, and goes on over the indented lines after it, as Fluent writes them.

use std::collections::{BTreeMap, BTreeSet};

use crate::git;

const PROJECTS: &[(&str, bool)] = &[("crates/nfsmw", false), ("crates/nfsmw-launcher", true)];
/// How the code asks for a message: the id follows one of these.
const CALLS: &[&str] = &["t!(", "Text::key(", "Text::Key(", "Title::Key(", "i18n::text("];

/// A locale's messages: id to the variables its text uses.
type Messages = BTreeMap<String, BTreeSet<String>>;

/// Checks the working tree: every tracked file and every untracked one `git add .` could pick up.
pub fn run() -> Result<bool, String> {
    let files = git::files_to_check(false)?;
    let mut ok = true;
    for &(project, launcher) in PROJECTS {
        ok &= check(&files, project, launcher)?;
    }
    Ok(ok)
}

fn check(files: &[String], project: &str, launcher: bool) -> Result<bool, String> {
    let catalog_root = format!("{project}/i18n/");
    let code_root = format!("{project}/src/");
    let mut catalogue: BTreeMap<String, Messages> = BTreeMap::new();
    let mut code = String::new();
    for path in files {
        let wanted = (path.starts_with(&catalog_root) && path.ends_with(".ftl"))
            || (path.starts_with(&code_root) && path.ends_with(".rs"));
        if !wanted {
            continue;
        }
        let Some(bytes) = git::read(path, false)? else { continue };
        let text = String::from_utf8_lossy(&bytes);
        if let Some(rest) = path.strip_prefix(&catalog_root).filter(|_| path.ends_with(".ftl")) {
            let locale = rest.split('/').next().unwrap_or_default().to_owned();
            catalogue.entry(locale).or_default().extend(messages(&text));
            continue;
        }
        if path.starts_with(&code_root) && path.ends_with(".rs") {
            code.push_str(&text);
            code.push('\n');
        }
    }
    let problems = problems(&catalogue, &code, launcher);
    for problem in &problems {
        eprintln!("i18n-check ({project}): {problem}");
    }
    if problems.is_empty() {
        let count = catalogue.get("en").map_or(0, BTreeMap::len);
        eprintln!("i18n-check ({project}): {count} English message(s) OK");
    }
    Ok(problems.is_empty())
}

fn problems(catalogue: &BTreeMap<String, Messages>, code: &str, launcher: bool) -> Vec<String> {
    let empty = Messages::new();
    let english = catalogue.get("en").unwrap_or(&empty);
    let mut out = Vec::new();
    let table = |id: &str| launcher && id.starts_with("table-");
    for id in asked(code) {
        if table(&id) {
            continue;
        }
        if !english.contains_key(&id) {
            out.push(format!("the code asks for `{id}`, which i18n/en/ does not have"));
        }
    }
    for id in english.keys() {
        if table(id) {
            out.push(format!("en: `{id}` belongs only in the Russian catalogue"));
            continue;
        }
        if !code.contains(&format!("\"{id}\"")) {
            out.push(format!("en: `{id}` is not used by the code"));
        }
    }
    for (locale, messages) in catalogue.iter().filter(|(locale, _)| locale.as_str() != "en") {
        for (id, variables) in messages {
            if table(id) && locale == "ru" {
                continue;
            }
            let Some(known) = english.get(id) else {
                out.push(format!("{locale}: `{id}` is not an English message"));
                continue;
            };
            for variable in variables.difference(known) {
                out.push(format!("{locale}: `{id}` uses ${variable}, which the English message does not have"));
            }
        }
    }
    if launcher {
        let russian = catalogue.get("ru").unwrap_or(&empty);
        for (id, vars) in english.iter().filter(|(id, _)| !table(id)) {
            let Some(translated) = russian.get(id) else {
                out.push(format!("ru: missing `{id}`"));
                continue;
            };
            for variable in vars.difference(translated) {
                out.push(format!("ru: `{id}` is missing ${variable}"));
            }
        }
    }
    out
}

/// The message ids the code asks for.
fn asked(code: &str) -> BTreeSet<String> {
    let mut out = BTreeSet::new();
    for call in CALLS {
        for (at, _) in code.match_indices(call) {
            // A call, not the end of a longer name (`format!("` ends in `t!("`).
            let joined = code[..at].chars().next_back().is_some_and(|c| c.is_ascii_alphanumeric() || c == '_');
            if joined {
                continue;
            }
            let Some(rest) = code[at + call.len()..].trim_start().strip_prefix('"') else { continue };
            let Some(end) = rest.find('"') else { continue };
            // An empty key is a placeholder that is never shown (the Mods rows' titles are the mods' own labels).
            if end == 0 {
                continue;
            }
            out.insert(rest[..end].to_owned());
        }
    }
    out
}

/// The messages of one `.ftl` file. Terms (`-name`), comments and attributes are not messages.
fn messages(text: &str) -> Messages {
    let mut out = Messages::new();
    let mut current: Option<String> = None;
    for line in text.lines() {
        if line.starts_with([' ', '\t']) {
            if let Some(id) = &current {
                out.entry(id.clone()).or_default().extend(variables(line));
            }
            continue;
        }
        current = None;
        let Some((id, value)) = line.split_once('=') else { continue };
        let id = id.trim();
        if !id.starts_with(|c: char| c.is_ascii_alphabetic())
            || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-' || c == '_')
        {
            continue;
        }
        out.entry(id.to_owned()).or_default().extend(variables(value));
        current = Some(id.to_owned());
    }
    out
}

/// The `$name` variables a piece of a message uses.
fn variables(text: &str) -> Vec<String> {
    text.match_indices('$')
        .map(|(at, _)| {
            text[at + 1..]
                .chars()
                .take_while(|c| c.is_ascii_alphanumeric() || *c == '_' || *c == '-')
                .collect::<String>()
        })
        .filter(|name| !name.is_empty())
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const EN: &str =
        "## Group\nback = Back\nvotes = { $n ->\n    [one] { $n } vote\n   *[other] { $n } votes\n}\n-term = x\n";

    fn catalogue(pairs: &[(&str, &str)]) -> BTreeMap<String, Messages> {
        pairs.iter().map(|(locale, text)| ((*locale).to_owned(), messages(text))).collect()
    }

    #[test]
    fn reads_messages_and_their_variables() {
        let read = messages(EN);
        assert_eq!(read.keys().collect::<Vec<_>>(), ["back", "votes"]);
        assert_eq!(read["votes"].iter().collect::<Vec<_>>(), ["n"]);
    }

    #[test]
    fn finds_what_the_code_asks_for() {
        let code = r#"t!("back"); Text::key("votes"); t!(
"lan-votes", n = 3); let x = "other"; format!("{x}");"#;
        assert_eq!(asked(code).into_iter().collect::<Vec<_>>(), ["back", "lan-votes", "votes"]);
    }

    #[test]
    fn reports_missing_unused_and_foreign_messages() {
        let found = problems(
            &catalogue(&[("en", EN), ("de", "back = Zurück\nvotes = { $count }\nextra = x")]),
            r#"t!("back"); t!("missing"); match k { _ => "votes" }"#,
            false,
        );
        assert!(found.iter().any(|p| p.contains("`missing`")));
        assert!(found.iter().any(|p| p.contains("de: `extra`")));
        assert!(found.iter().any(|p| p.contains("$count")));
        assert!(!found.iter().any(|p| p.contains("en: `votes` is not used")));
        assert_eq!(found.len(), 3, "{found:?}");
    }

    #[test]
    fn launcher_catalogue_has_russian_equivalents_with_the_same_variables() {
        let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("../crates/nfsmw-launcher/i18n");
        let read_locale = |locale: &str| {
            let mut all = Messages::new();
            for entry in std::fs::read_dir(root.join(locale)).unwrap() {
                let path = entry.unwrap().path();
                if path.extension().is_some_and(|ext| ext == "ftl") {
                    all.extend(messages(&std::fs::read_to_string(path).unwrap()));
                }
            }
            all
        };
        let ru = read_locale("ru");
        for (id, english) in read_locale("en") {
            assert_eq!(ru.get(&id), Some(&english), "Russian message {id}");
        }
    }

    #[test]
    fn launcher_requires_every_russian_message_and_its_variables() {
        let code = r#"t!("back"); t!("votes", n = 3); t!("table-dynamic");"#;
        let found = problems(&catalogue(&[("en", EN), ("ru", "votes = Голоса\ntable-dynamic = Строка")]), code, true);
        assert_eq!(found, ["ru: missing `back`", "ru: `votes` is missing $n"]);
        let complete = "back = Назад\nvotes = { $n }\ntable-dynamic = Строка";
        assert!(problems(&catalogue(&[("en", EN), ("ru", complete)]), code, true).is_empty());
    }
}
