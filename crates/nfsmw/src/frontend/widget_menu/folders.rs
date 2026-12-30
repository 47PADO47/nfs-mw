//! The Audio page doubles as a folder picker, so linking music needs no desktop input.
use std::path::{Path, PathBuf};
use std::sync::{Arc, OnceLock};

use super::{Cx, EntryFlags, MenuEntry, Row, RowObjects, Title, WidgetMenu, t};
use crate::audio::music_library;
use crate::frontend::options::Setting;
use crate::ui::theme::MenuValue;

const PAGE: usize = 48;

#[derive(Clone)]
enum Action {
    Use,
    Open(Option<PathBuf>),
    Page(usize),
    Cancel,
    Wait,
}

type Listing = std::io::Result<Vec<PathBuf>>;

pub(super) struct Picker {
    directory: Option<PathBuf>,
    result: Arc<OnceLock<Listing>>,
    pending: bool,
    rows: Vec<(String, String, Action)>,
}

fn read(directory: Option<&Path>) -> Listing {
    let Some(directory) = directory else {
        #[cfg(windows)]
        return Ok(('A'..='Z').map(|letter| PathBuf::from(format!("{letter}:\\"))).filter(|p| p.is_dir()).collect());
        #[cfg(not(windows))]
        return Ok(vec![PathBuf::from("/")]);
    };
    let mut children: Vec<_> =
        std::fs::read_dir(directory)?.filter_map(Result::ok).map(|entry| entry.path()).filter(|p| p.is_dir()).collect();
    children.sort_by_cached_key(|p| name(p).to_lowercase());
    Ok(children)
}

fn name(path: &Path) -> String {
    path.file_name().unwrap_or(path.as_os_str()).to_string_lossy().into_owned()
}

impl Picker {
    fn open(directory: Option<PathBuf>) -> Self {
        let result = Arc::new(OnceLock::new());
        let reply = result.clone();
        let path = directory.clone();
        std::thread::spawn(move || {
            let _ = reply.set(read(path.as_deref()));
        });
        Self { directory, result, pending: true, rows: vec![(t!("options-folder-wait"), String::new(), Action::Wait)] }
    }

    fn page(&mut self, start: usize) {
        let Some(result) = self.result.get() else { return };
        self.rows.clear();
        let rows = &mut self.rows;
        if let Some(directory) = &self.directory {
            if result.is_ok() {
                rows.push((t!("options-use-folder"), name(directory), Action::Use));
            }
            rows.push((
                t!("options-parent-folder"),
                directory.parent().map(name).unwrap_or_else(|| t!("options-drives")),
                Action::Open(directory.parent().map(Path::to_owned)),
            ));
        }
        if start > 0 {
            rows.push((t!("options-folder-prev"), String::new(), Action::Page(start.saturating_sub(PAGE))));
        }
        if let Ok(children) = result {
            for path in children.iter().skip(start).take(PAGE) {
                rows.push((name(path), t!("options-open"), Action::Open(Some(path.clone()))));
            }
            if children.len() > start + PAGE {
                rows.push((t!("options-folder-next"), String::new(), Action::Page(start + PAGE)));
            }
        }
        if result.is_err() {
            rows.push((t!("options-folder-error"), String::new(), Action::Wait));
        }
        rows.push((t!("options-folder-cancel"), String::new(), Action::Cancel));
    }

    pub(super) fn note(&self) -> String {
        self.directory.as_ref().map(|p| p.display().to_string()).unwrap_or_else(|| t!("options-drives"))
    }

    pub(super) fn entries(&self) -> Vec<MenuEntry> {
        self.rows
            .iter()
            .map(|(label, value, action)| MenuEntry {
                value: MenuValue::Choice { text: value.clone(), arrows: false },
                ..MenuEntry::plain(label, !matches!(action, Action::Wait))
            })
            .collect()
    }

    pub(super) fn draw(&self, cx: &mut Cx, index: usize, objects: &RowObjects) {
        let (label, value, _) = &self.rows[index];
        cx.rt.set_text(objects.name, label);
        if let Some(data) = objects.data {
            cx.rt.set_hidden(data, false);
            cx.rt.set_text(data, value);
        }
        for o in [objects.base, objects.fill, objects.left, objects.right].into_iter().flatten() {
            cx.rt.set_hidden(o, true);
        }
        WidgetMenu::dim(cx, objects, true);
    }
}

impl WidgetMenu {
    pub(super) fn choose_folder(&mut self, cx: &mut Cx, forward: bool) {
        let action = match &self.folders {
            None => Action::Open(music_library::folder()),
            Some(picker) if !forward => {
                Action::Open(picker.directory.as_deref().and_then(Path::parent).map(Path::to_owned))
            }
            Some(picker) => picker.rows[self.selected].2.clone(),
        };
        match action {
            Action::Wait => return,
            Action::Cancel => return self.close_folders(cx),
            Action::Use => {
                if let Some(picker) = &self.folders {
                    music_library::set_folder(picker.directory.clone());
                }
                return self.close_folders(cx);
            }
            Action::Open(path) => self.folders = Some(Picker::open(path)),
            Action::Page(start) => {
                if let Some(picker) = &mut self.folders {
                    picker.page(start);
                }
            }
        }
        self.show_folders(cx);
    }

    pub(super) fn poll_folders(&mut self, cx: &mut Cx) {
        let Some(picker) = &mut self.folders else { return };
        if picker.result.get().is_none() || !std::mem::take(&mut picker.pending) {
            return;
        }
        picker.page(0);
        self.show_folders(cx);
    }

    fn show_folders(&mut self, cx: &mut Cx) {
        let Some(picker) = &self.folders else { return };
        self.rows =
            vec![Row { setting: Setting::ChooseMusic, title: Title::Key("options-choose-music") }; picker.rows.len()];
        self.flags = vec![EntryFlags::ROW; self.rows.len()];
        self.top = 0;
        self.selected = 0;
        self.nudge = None;
        self.refresh(cx);
        self.layout_rows(cx);
    }

    pub(super) fn close_folders(&mut self, cx: &mut Cx) {
        self.folders = None;
        self.load_rows(cx);
        let row = self.rows.iter().position(|row| row.setting == Setting::ChooseMusic).unwrap_or_default();
        self.top = 0;
        self.go_to(cx, row);
        self.refresh(cx);
    }
}

#[test]
fn music_folders_page_without_skipping_children_or_linking_unreadable_directories() {
    let dir = PathBuf::from("music");
    let children = (0..100).map(|i| dir.join(format!("folder {i}"))).collect();
    let mut picker = Picker {
        directory: Some(dir),
        result: Arc::new(OnceLock::from(Ok(children))),
        pending: false,
        rows: Vec::new(),
    };
    for start in [0, 48, 96] {
        picker.page(start);
        assert!(matches!(picker.rows[0].2, Action::Use));
        assert_eq!(
            picker.rows.iter().filter(|(_, _, a)| matches!(a, Action::Open(Some(_)))).count(),
            PAGE.min(100 - start) + 1
        );
    }
    picker.result = Arc::new(OnceLock::from(Err(std::io::Error::other("missing"))));
    picker.page(0);
    assert!(!picker.rows.iter().any(|r| matches!(r.2, Action::Use)));
}
