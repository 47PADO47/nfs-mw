//! The pictures of the `screenshot` command: where they go, and the shot line (`shot.rs`) each one carries in its file.

use std::path::{Path, PathBuf};

/// The PNG text entry the shot line is kept in.
const KEYWORD: &str = "Description";

/// The file for a picture called `name`: a bare name goes in the pictures folder, a path is kept, and without a name the file
/// is the next free `picture-N.png`.
pub(crate) fn file(name: Option<&str>) -> Result<PathBuf, String> {
    let dir = game_install::log_dir(&nfsmw_data::game::SPEC).map(|logs| logs.with_file_name("screenshots"));
    match name {
        Some(name) => Ok(placed(name, dir.as_deref())),
        None => dir.map(|dir| next_free(&dir)).ok_or_else(|| "there is no folder for pictures: give a path".to_owned()),
    }
}

fn placed(name: &str, dir: Option<&Path>) -> PathBuf {
    let mut path = PathBuf::from(name);
    if path.extension().is_none_or(|ext| !ext.eq_ignore_ascii_case("png")) {
        path = PathBuf::from(format!("{name}.png"));
    }
    let bare = path.components().count() == 1;
    match dir.filter(|_| bare) {
        Some(dir) => dir.join(path),
        None => path,
    }
}

fn next_free(dir: &Path) -> PathBuf {
    let numbered = (1..).map(|number| dir.join(format!("picture-{number}.png")));
    numbered.into_iter().find(|path| !path.exists()).expect("the numbers do not run out")
}

/// Puts `line` in the file `encoder` writes.
pub(crate) fn sign<W: std::io::Write>(encoder: &mut png::Encoder<'_, W>, line: &str) -> anyhow::Result<()> {
    Ok(encoder.add_itxt_chunk(KEYWORD.to_owned(), line.to_owned())?)
}

/// The shot line in the picture `name`.
pub(crate) fn line_of(name: &str) -> Result<String, String> {
    let path = file(Some(name))?;
    let open = std::fs::File::open(&path).map_err(|error| format!("{}: {error}", path.display()))?;
    let reader = png::Decoder::new(std::io::BufReader::new(open)).read_info();
    let reader = reader.map_err(|error| format!("{}: {error}", path.display()))?;
    let texts = reader.info().utf8_text.iter().filter(|text| text.keyword == KEYWORD);
    let mut lines = texts.filter_map(|text| text.get_text().ok());
    let line = lines.find(|line| line.starts_with("shot "));
    line.ok_or_else(|| format!("{} has no shot line in it", path.display()))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_bare_name_goes_in_the_folder_and_a_path_is_kept() {
        let dir = Path::new("pictures");
        assert_eq!(placed("bay", Some(dir)), dir.join("bay.png"));
        assert_eq!(placed("bay.PNG", Some(dir)), dir.join("bay.PNG"));
        assert_eq!(placed("out/bay", Some(dir)), PathBuf::from("out/bay.png"));
        assert_eq!(placed("v1.2", None), PathBuf::from("v1.2.png"));
    }

    #[test]
    fn a_picture_gives_its_line_back() {
        let dir = std::env::temp_dir().join(format!("nfsmw-picture-{}", std::process::id()));
        let path = dir.join("one.png");
        let line = "shot cam=1.00,2.00,3.00,4.00,5.00,60.00";
        crate::app::save_picture(&path, (1, 1), &[0, 0, 0, 255], line).unwrap();
        let name = path.to_string_lossy();
        assert_eq!(line_of(&name).as_deref(), Ok(line));
        crate::app::save_picture(&path, (1, 1), &[0, 0, 0, 255], "").unwrap();
        assert!(line_of(&name).unwrap_err().contains("no shot line"));
        assert_eq!(next_free(&dir), dir.join("picture-1.png"));
        std::fs::remove_dir_all(&dir).unwrap();
    }
}
