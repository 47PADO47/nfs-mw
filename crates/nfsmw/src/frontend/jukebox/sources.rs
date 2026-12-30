//! The source row and the song window share one selection for FEng, Custom and Remastered.
use std::sync::Arc;

use super::*;
use crate::audio::music_library::{self, Catalog, Group};

#[derive(Clone, Copy, PartialEq, Eq, Default)]
enum Filter {
    #[default]
    All,
    Original,
    Group(Group),
}

impl Filter {
    fn name(self) -> String {
        match self {
            Self::All => t!("menus-jukebox-all"),
            Self::Original => "Most Wanted".into(),
            Self::Group(Group::Carbon) => "Carbon".into(),
            Self::Group(Group::Personal) => t!("menus-jukebox-mine"),
            Self::Group(Group::Mods) => t!("menus-mods"),
        }
    }
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Row {
    Filter,
    Switch,
    Original(usize),
    Extra(usize),
}

#[derive(Default)]
pub(super) struct Sources {
    catalog: Arc<Catalog>,
    filter: Filter,
    rows: Vec<Row>,
}

pub(super) struct Details {
    pub number: String,
    pub title: String,
    pub artist: String,
    pub album: String,
    pub value: String,
    pub label: String,
    pub arrows: bool,
    pub source: Option<String>,
}

impl Sources {
    pub(super) fn active(&self) -> bool {
        !self.rows.is_empty()
    }

    pub(super) fn key(&self, n: usize) -> String {
        self.catalog.tracks[n].key.clone()
    }

    fn filters(&self) -> Vec<Filter> {
        let mut filters = vec![Filter::All, Filter::Original];
        for group in [Group::Carbon, Group::Personal, Group::Mods] {
            if self.catalog.tracks.iter().any(|t| t.group == group) {
                filters.push(Filter::Group(group));
            }
        }
        filters
    }

    fn rebuild(&mut self, original: usize) {
        self.rows.clear();
        if self.catalog.tracks.is_empty() {
            self.filter = Filter::All;
            return;
        }
        self.rows.push(Row::Filter);
        if self.filter != Filter::All {
            self.rows.push(Row::Switch);
        }
        // Show the first songs of every source together. Each source retains its own order.
        let mut columns = Vec::new();
        for filter in self.filters().into_iter().skip(1) {
            if self.filter != Filter::All && self.filter != filter {
                continue;
            }
            let rows: Vec<Row> = match filter {
                Filter::Original => (0..original).map(Row::Original).collect(),
                Filter::Group(group) => self
                    .catalog
                    .tracks
                    .iter()
                    .enumerate()
                    .filter(|(_, track)| track.group == group)
                    .map(|(i, _)| Row::Extra(i))
                    .collect(),
                Filter::All => continue,
            };
            columns.push(rows);
        }
        for i in 0..columns.iter().map(Vec::len).max().unwrap_or_default() {
            self.rows.extend(columns.iter().filter_map(|column| column.get(i).copied()));
        }
    }
}

impl JukeboxLogic {
    pub(super) fn sync_sources(&mut self) -> bool {
        let catalog = music_library::snapshot();
        if Arc::ptr_eq(&catalog, &self.sources.catalog) {
            return false;
        }
        let old = &self.sources.catalog;
        let changed = old.tracks.len() != catalog.tracks.len()
            || old.tracks.iter().zip(&catalog.tracks).any(|(a, b)| a.key != b.key);
        self.sources.catalog = catalog;
        if changed {
            self.sources.filter = Filter::All;
            self.sources.rebuild(self.state.jukebox.len());
            self.state.selected = 0;
            self.state.first = 0;
            self.state.reorder = false;
            self.top = 0;
        }
        true
    }

    pub(super) fn count(&self) -> usize {
        match self.sources.rows.is_empty() {
            true => self.state.jukebox.len(),
            false => self.sources.rows.len(),
        }
    }

    fn row(&self, pos: usize) -> Row {
        self.sources.rows.get(pos).copied().unwrap_or(Row::Original(pos))
    }

    pub(super) fn hints(&self) -> Footer {
        match self.row(self.state.selected) {
            Row::Filter | Row::Switch => Footer::MusicSource,
            Row::Extra(_) => Footer::ExtraSong,
            Row::Original(_) => {
                Footer::Jukebox { reorder: self.state.reorder, has_songs: !self.state.jukebox.is_empty() }
            }
        }
    }

    fn summary(&self) -> String {
        let mut total = 0;
        let mut enabled = 0;
        for row in &self.sources.rows {
            let mode = match *row {
                Row::Original(i) => self.state.jukebox.entries()[i].mode,
                Row::Extra(i) => self.sources.catalog.modes[i],
                _ => continue,
            };
            total += 1;
            enabled += usize::from(mode != Mode::Off);
        }
        match enabled {
            0 => mode_text(Mode::Off),
            n if n == total => t!("menus-jukebox-on"),
            _ => t!("menus-jukebox-some"),
        }
    }

    pub(super) fn details(&self, pos: usize) -> Option<Details> {
        if pos >= self.count() {
            return None;
        }
        let row = self.row(pos);
        let (source, artist, title, album, mode) = match row {
            Row::Original(i) => {
                let entry = self.state.jukebox.entries()[i];
                let song = self.songs.get(entry.song)?;
                (Filter::Original, &song.artist, &song.title, &song.album, entry.mode)
            }
            Row::Extra(i) => {
                let track = &self.sources.catalog.tracks[i];
                let c = &track.caption;
                (Filter::Group(track.group), &c.artist, &c.title, &c.album, self.sources.catalog.modes[i])
            }
            Row::Filter | Row::Switch => {
                let count = self.sources.rows.len() - 1 - usize::from(self.sources.filter != Filter::All);
                let name = self.sources.filter.name();
                let (title, value) = match row {
                    Row::Filter => (t!("menus-jukebox-filter"), name),
                    _ => (t!("menus-jukebox-group"), self.summary()),
                };
                return Some(Details {
                    label: format!("{title} ({count})"),
                    artist: String::new(),
                    title,
                    album: String::new(),
                    value,
                    number: String::new(),
                    arrows: true,
                    source: None,
                });
            }
        };
        let mixed = !self.sources.rows.is_empty();
        let show_source = mixed && self.sources.filter == Filter::All;
        let pos_in_list = pos - usize::from(mixed) - usize::from(self.sources.filter != Filter::All);
        let mark = pos == self.state.selected && self.state.reorder;
        let value = mode_text(mode);
        let title = title_line(title, &value, mark);
        let label = match artist.is_empty() {
            true => title.clone(),
            false => format!("{artist} - {title}"),
        };
        let source = show_source.then(|| source.name());
        // The FEng package continues to use its album line for the source in a mixed list.
        let album = source.as_ref().unwrap_or(album).clone();
        Some(Details {
            number: number(pos_in_list),
            title,
            artist: artist.clone(),
            album,
            label,
            value,
            arrows: false,
            source,
        })
    }

    pub(super) fn handle(&mut self, message: u32) -> Action {
        let selected = self.state.selected;
        if self.sources.rows.is_empty() {
            return self.state.press(message);
        }
        let row = self.row(selected);
        let delta = if matches!(message, PAD_UP | PAD_LEFT) { -1 } else { 1 };
        match message {
            PAD_UP | PAD_DOWN => {
                if self.state.reorder {
                    let Row::Original(i) = row else { return Action::Nothing };
                    let to = self.state.jukebox.move_by(i, delta);
                    if to == i {
                        return Action::Nothing;
                    }
                    self.state.selected =
                        self.sources.rows.iter().position(|&r| r == Row::Original(to)).unwrap_or(selected);
                    self.state.follow();
                    return Action::Saved;
                }
                self.state.selected = selected.saturating_add_signed(delta).min(self.count() - 1);
                self.state.follow();
                Action::Moved
            }
            RE_ORDER if !matches!(row, Row::Original(_)) => {
                self.state.selected = 0;
                self.top = 0;
                self.state.follow();
                Action::Moved
            }
            PREVIEW => match row {
                Row::Original(i) => Action::Preview(self.state.jukebox.entries()[i].song),
                Row::Extra(i) => Action::PreviewExtra(i),
                _ => Action::Nothing,
            },
            PAD_LEFT | PAD_RIGHT if !self.state.reorder => self.adjust(row, delta),
            _ => self.state.press(message),
        }
    }

    fn adjust(&mut self, row: Row, delta: isize) -> Action {
        let view = &mut self.sources;
        match row {
            Row::Filter => {
                let filters = view.filters();
                let current = filters.iter().position(|&f| f == view.filter).unwrap_or_default();
                let next = (current as isize + delta).rem_euclid(filters.len() as isize);
                view.filter = filters[next as usize];
                view.rebuild(self.state.jukebox.len());
                Action::Moved
            }
            Row::Switch => {
                let mode = if delta < 0 { Mode::Off } else { Mode::Both };
                if view.filter == Filter::Original {
                    self.state.jukebox.set_all(mode);
                    return Action::Saved;
                }
                let indices = view.rows.iter().filter_map(|r| match r {
                    Row::Extra(i) => Some(*i),
                    _ => None,
                });
                view.catalog = music_library::change(&view.catalog, indices, mode);
                Action::Moved
            }
            Row::Original(i) => {
                for _ in 0..delta.rem_euclid(4) {
                    self.state.jukebox.cycle(i);
                }
                Action::Saved
            }
            Row::Extra(i) => {
                let mut mode = view.catalog.modes[i];
                for _ in 0..delta.rem_euclid(4) {
                    mode = mode.next();
                }
                view.catalog = music_library::change(&view.catalog, [i], mode);
                Action::Moved
            }
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use nfsmw_data::music::Playability;

    fn menu() -> JukeboxLogic {
        let song = Song {
            title: "Local".into(),
            artist: "Test".into(),
            album: "Record".into(),
            event: 0,
            playability: Playability::Both,
        };
        let songs = Box::leak(vec![song; 2].into_boxed_slice());
        let mut groups = vec![Group::Personal; 140];
        groups.extend([Group::Mods, Group::Carbon]);
        let mut sources = Sources { catalog: Arc::new(Catalog::fixture(&groups)), ..Sources::default() };
        sources.rebuild(songs.len());
        JukeboxLogic {
            sources,
            state: State::new(Jukebox::defaults_for(songs)),
            songs,
            top: 0,
            vertical: false,
            leaving: false,
        }
    }

    #[test]
    fn mixed_rows_preview_the_displayed_source_and_can_jump_back() {
        let mut menu = menu();
        assert_eq!(menu.count(), 145);
        assert_eq!(menu.hints(), Footer::MusicSource);
        menu.handle(PAD_DOWN);
        assert_eq!(menu.handle(PREVIEW), Action::Preview(0));
        menu.handle(PAD_DOWN);
        assert_eq!(menu.handle(PREVIEW), Action::PreviewExtra(141));
        menu.handle(PAD_DOWN);
        assert_eq!(menu.handle(PREVIEW), Action::PreviewExtra(0));
        for _ in 0..180 {
            menu.handle(PAD_DOWN);
        }
        assert_eq!(menu.state.selected, 144);
        assert_eq!(menu.handle(PREVIEW), Action::PreviewExtra(139));
        assert_eq!(menu.hints(), Footer::ExtraSong);
        menu.handle(RE_ORDER);
        assert_eq!((menu.state.selected, menu.state.first), (0, 0));
    }

    #[test]
    fn filtering_and_bulk_changes_do_not_touch_another_group() {
        let mut menu = menu();
        menu.handle(PAD_RIGHT);
        assert_eq!(menu.count(), 4);
        menu.handle(PAD_DOWN);
        assert_eq!(menu.handle(PAD_LEFT), Action::Saved);
        assert!(menu.state.jukebox.order(0).is_empty());
        assert!(menu.sources.catalog.modes.iter().all(|m| *m == Mode::Both));
        menu.handle(PAD_RIGHT);
        assert_eq!(menu.state.jukebox.order(1), [0, 1]);
        menu.handle(PAD_UP);
        menu.handle(PAD_RIGHT);
        assert_eq!(menu.count(), 3);
        menu.handle(PAD_RIGHT);
        assert_eq!(menu.count(), 142);
        menu.handle(PAD_RIGHT);
        assert_eq!(menu.count(), 3);
        menu.handle(PAD_RIGHT);
        assert_eq!(menu.count(), 145);
    }

    #[test]
    fn list_source_is_separate_and_the_package_still_uses_the_album_line() {
        let mut menu = menu();
        let mixed = menu.details(2).unwrap();
        assert_eq!(mixed.source.as_deref(), Some("Carbon"));
        assert_eq!(mixed.album, "Carbon");
        assert_eq!(mixed.label, "Test Artist - Track 141");
        menu.handle(PAD_RIGHT);
        menu.handle(PAD_RIGHT);
        let filtered = menu.details(2).unwrap();
        assert!(filtered.source.is_none());
        assert_eq!(filtered.label, mixed.label);
        assert!(filtered.album.is_empty());
    }
}
