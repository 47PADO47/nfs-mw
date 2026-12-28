//! What can come next on the command line, read from the commands' own usage texts: `traffic <count>|off|spawn <car> [metres]` says
//! that `traffic` is followed by a word such as `off`, and `traffic spawn` by a car.

/// The word lists the usages name with a placeholder.
pub(super) struct Words<'a> {
    pub cars: &'a [String],
    pub settings: &'a [&'static str],
}

/// Split `text` at each `mark` that stands outside brackets.
fn split_top(text: &str, mark: char) -> Vec<&str> {
    let (mut depth, mut from, mut parts) = (0, 0, Vec::new());
    for (at, c) in text.char_indices() {
        match c {
            '[' | '<' => depth += 1,
            ']' | '>' => depth -= 1,
            c if c == mark && depth == 0 => {
                parts.push(text[from..at].trim());
                from = at + c.len_utf8();
            }
            _ => {}
        }
    }
    parts.push(text[from..].trim());
    parts.retain(|part| !part.is_empty());
    parts
}

/// The first item of an alternative and what follows it: a word, or everything in one pair of brackets.
fn first(text: &str) -> (&str, &str) {
    let text = text.trim();
    let item = split_top(text, ' ').first().copied().unwrap_or("");
    (item, text[item.len()..].trim())
}

enum Item<'a> {
    Word(&'a str),
    /// `<car>`: any word, of a kind.
    Any(&'a str),
    /// `<on|off>` or `[on|off]`.
    OneOf(&'a str),
}

fn item(text: &str) -> Item<'_> {
    let inner = text.strip_prefix(['[', '<']).and_then(|text| text.strip_suffix([']', '>']));
    match inner {
        None => Item::Word(text),
        Some(inner) if inner.contains('|') || inner.contains(' ') => Item::OneOf(inner),
        Some(inner) => Item::Any(inner),
    }
}

fn is_word(text: &str) -> bool {
    text.starts_with(|c: char| c.is_ascii_lowercase())
        && text.chars().all(|c| c.is_ascii_alphanumeric() || "-_".contains(c))
}

/// The words `usage` can go on with.
fn next(usage: &str, words: &Words, out: &mut Vec<String>) {
    for alternative in split_top(usage, '|') {
        let (head, rest) = first(alternative);
        match item(head) {
            Item::Word(word) if is_word(word) => out.push(word.to_owned()),
            Item::Word(_) => {}
            Item::Any("car" | "folder") => out.extend(words.cars.iter().cloned()),
            Item::Any("setting") => out.extend(words.settings.iter().map(|&setting| setting.to_owned())),
            Item::Any(_) => {}
            Item::OneOf(inner) => next(inner, words, out),
        }
        if head.starts_with('[') {
            next(rest, words, out);
        }
    }
}

/// What is left of `usage` once `typed` is said; `None` when it does not fit.
fn after(usage: &str, typed: &str) -> Option<String> {
    let mut loose = None;
    for alternative in split_top(usage, '|') {
        let (head, rest) = first(alternative);
        match item(head) {
            Item::Word(word) if word == typed => return Some(rest.to_owned()),
            Item::Word(_) => {}
            Item::Any(_) => loose = loose.or(Some(rest.to_owned())),
            Item::OneOf(inner) => {
                if let Some(inner) = after(inner, typed) {
                    return Some(format!("{inner} {rest}"));
                }
            }
        }
    }
    loose
}

/// The words that can stand where the last word of `line` is being typed. `usages`: those of the command `line` begins with.
pub(super) fn arguments(line: &str, usages: &[&str], words: &Words) -> Vec<String> {
    let mut typed: Vec<&str> = line.split_whitespace().collect();
    let last = match line.ends_with(char::is_whitespace) {
        true => "",
        false => typed.pop().unwrap_or(""),
    };
    let mut found = Vec::new();
    for usage in usages {
        let (_, rest) = first(usage);
        let rest = typed.iter().skip(1).try_fold(rest.to_owned(), |rest, word| after(&rest, word));
        if let Some(rest) = rest {
            next(&rest, words, &mut found);
        }
    }
    let last = last.to_lowercase();
    found.retain(|word| word.to_lowercase().starts_with(&last));
    found.sort();
    found.dedup();
    found
}

#[cfg(test)]
mod tests {
    use super::*;

    fn at(line: &str, usages: &[&str]) -> Vec<String> {
        let cars = ["BMWM3GTR".to_owned(), "COPSUV".to_owned()];
        arguments(line, usages, &Words { cars: &cars, settings: &["fps", "vsync"] })
    }

    #[test]
    fn words_come_from_the_usage() {
        let traffic = ["traffic <count>|off|status|spawn <car> [meters] [oncoming|same]"];
        assert_eq!(at("traffic ", &traffic), ["off", "spawn", "status"]);
        assert_eq!(at("traffic s", &traffic), ["spawn", "status"]);
        assert_eq!(at("traffic spawn ", &traffic), ["BMWM3GTR", "COPSUV"]);
        assert_eq!(at("traffic spawn cop", &traffic), ["COPSUV"], "in any case");
        assert_eq!(at("traffic spawn COPSUV ", &traffic), ["oncoming", "same"], "an optional word can be left out");
        assert!(at("traffic nothing here ", &traffic).is_empty());
    }

    #[test]
    fn alternatives_keep_their_own_arguments() {
        let environment = ["environment clouds <0..1|location> | hour <0..24> | rain <on|off|0..1>"];
        assert_eq!(at("environment ", &environment), ["clouds", "hour", "rain"]);
        assert_eq!(at("environment clouds ", &environment), ["location"]);
        assert_eq!(at("environment rain o", &environment), ["off", "on"]);
        assert!(at("environment hour ", &environment).is_empty());
    }

    #[test]
    fn a_command_on_several_lines_is_one_and_settings_are_known() {
        let vehicle = ["vehicle [slots]", "vehicle reset", "vehicle group <name> <on|off|stock>"];
        assert_eq!(at("vehicle ", &vehicle), ["group", "reset"]);
        assert_eq!(at("vehicle group road o", &vehicle), ["off", "on"]);
        assert_eq!(at("set v", &["set <setting> <value>"]), ["vsync"]);
    }
}
