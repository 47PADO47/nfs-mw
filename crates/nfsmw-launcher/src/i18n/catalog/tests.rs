use std::collections::BTreeSet;
use std::path::Path;

use super::*;

#[test]
fn every_catalogue_file_is_embedded_once() {
    for language in Language::ALL {
        let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("i18n").join(language.tag());
        let expected: BTreeSet<_> = dir
            .read_dir()
            .unwrap()
            .map(|entry| entry.unwrap().path())
            .filter(|path| path.extension().is_some_and(|ext| ext == "ftl"))
            .map(|path| path.file_name().unwrap().to_string_lossy().into_owned())
            .collect();
        let files: Vec<_> = FILES.iter().filter(|(lang, _, _)| *lang == language).collect();
        let embedded: BTreeSet<_> = files.iter().map(|(_, name, _)| name.to_string()).collect();
        assert_eq!(embedded.len(), files.len(), "{} has duplicate entries", language.tag());
        assert_eq!(embedded, expected, "{}", language.tag());
    }
}

#[test]
fn fluent_parses_and_russian_uses_the_expected_plural_forms() {
    let (_, problems) = Catalog::build(&sources(), false);
    assert!(problems.is_empty(), "{problems:#?}");
    for (count, expected) in [
        (1, "Добавляет 1 файл."),
        (2, "Добавляет 2 файла."),
        (5, "Добавляет 5 файлов."),
        (11, "Добавляет 11 файлов."),
        (21, "Добавляет 21 файл."),
    ] {
        let args = super::super::Args::new().with("count", count);
        assert_eq!(strings(Language::Ru).text("launcher", "mod-file-add", &args), expected);
    }
}
