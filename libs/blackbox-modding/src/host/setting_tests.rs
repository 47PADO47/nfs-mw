use super::*;
use crate::host::manifest;

fn declared(text: &str) -> Result<Vec<Setting>, ManifestError> {
    let head = "[mod]\nid = \"a.mod\"\nname = \"A\"\nversion = \"1.0.0\"\n[api]\nblackbox_modding = \"0.1\"\n[games]\nsupported = [\"*\"]\n";
    manifest::parse(&format!("{head}{text}")).map(|manifest| manifest.settings)
}

const ALL: &str = r#"
[[setting]]
id = "graffiti"
label = "Graffiti"
kind = "toggle"
default = true
[[setting]]
id = "dirt"
label = "Dirt"
help = "How much of it."
kind = "slider"
max = 2.0
default = 1.0
[[setting]]
id = "style"
label = "Style"
kind = "list"
choices = ["Plain", "Neon"]
default = "neon"
"#;

#[test]
fn the_three_kinds_are_read_with_their_defaults() {
    let settings = declared(ALL).unwrap();
    assert_eq!(settings[0].kind, MenuKind::Toggle);
    assert_eq!(settings[0].default, 1.0);
    assert_eq!(settings[1].kind, MenuKind::Slider { min: 0.0, max: 2.0, step: 0.0 });
    assert_eq!((settings[1].default, settings[1].help.as_str()), (1.0, "How much of it."));
    assert_eq!(settings[2].default, 1.0, "the choice is found whatever its case");
}

#[test]
fn a_setting_that_makes_no_sense_is_refused_with_its_id() {
    let one = |body: &str| declared(&format!("[[setting]]\nid = \"x\"\nlabel = \"X\"\n{body}"));
    for body in [
        "kind = \"toggle\"\ndefault = 3",
        "kind = \"toggle\"\nmax = 3.0",
        "kind = \"slider\"\nmin = 2.0\nmax = 1.0",
        "kind = \"slider\"\ndefault = 7.0",
        "kind = \"list\"\nchoices = [\"one\"]",
        "kind = \"list\"\nchoices = [\"one\", \"two\"]\ndefault = \"three\"",
    ] {
        let error = one(body).unwrap_err();
        assert!(matches!(&error, ManifestError::InvalidSetting { id, .. } if id == "x"), "{body}: {error}");
    }
    assert!(declared(&format!("{ALL}[[setting]]\nid = \"dirt\"\nlabel = \"Again\"\nkind = \"toggle\"")).is_err());
}

#[test]
fn conditions_ask_whether_a_setting_is_on_or_at_a_choice() {
    let settings = declared(ALL).unwrap();
    let holds = |text: &str, value: f32| {
        let condition = Condition::parse(text).unwrap();
        assert_eq!(condition.problem(&settings), None, "{text}");
        let setting = settings.iter().find(|setting| setting.id == condition.setting).unwrap();
        condition.holds(&setting.kind, value)
    };
    assert!(holds("graffiti", 1.0) && !holds("graffiti", 0.0));
    assert!(holds("!graffiti", 0.0) && !holds(" !graffiti ", 1.0));
    assert!(holds("dirt", 0.1) && !holds("dirt", 0.0));
    assert!(holds("style = Neon", 1.0) && !holds("style=neon", 0.0));
    assert!(holds("style != Neon", 0.0) && !holds("style != neon", 1.0));
}

#[test]
fn a_condition_that_cannot_be_asked_is_found() {
    let settings = declared(ALL).unwrap();
    for text in ["", "!", "style =", "two words"] {
        assert_eq!(Condition::parse(text), None, "{text:?}");
    }
    for text in ["posters", "style = Chrome", "dirt = 1"] {
        assert!(Condition::parse(text).unwrap().problem(&settings).is_some(), "{text}");
    }
}
