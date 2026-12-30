//! Only the licensed music collections matching project zero. See docs/specs/music-library.md.
use std::io::Read;
use std::sync::Arc;

use anyhow::{Context, Result, ensure};
use blackbox_attrib::Database;
use ea_audio::mus::{ChainReader, Mpf, graph::Graph};
use game_install::GameDir;
use nfsmw_data::world::carbon::open_install;

use super::Caption;
use super::catalog::{Group, Media, Track};
use crate::audio::radio::feeder::FileSource;
use crate::carbon_city::CarbonCity;

const SONGS: &str = "SOUND/PFDATA/CB_MUS_0.MUS";

pub(super) fn linked() -> Result<Vec<Track>> {
    let Some(dir) = open_install(CarbonCity::load().install().as_deref())? else { return Ok(Vec::new()) };
    read(&dir)
}

fn read(dir: &GameDir) -> Result<Vec<Track>> {
    let map = dir.read("SOUND/PFDATA/CB_MUS_0.MPF")?;
    let mpf = Arc::new(Mpf::parse(&map)?);
    let graph = Graph::parse(&map)?;
    let mut head = [0; 4];
    dir.open_file(SONGS)?.read_exact(&mut head)?;
    ensure!(graph.project == 0 && mpf.matches_mus(&head), "Carbon music map and stream file disagree");
    let path = dir.resolve(SONGS).context("missing linked music file")?;
    let source = FileSource::open(path)?;
    let db = Database::open(&dir.read("GLOBAL/ATTRIBUTES.BIN")?)?;
    let mut tracks = Vec::new();
    for row in db.collections_of("music") {
        let Some(event) = row.get_u32("PathEvent").filter(|&id| id != 0) else { continue };
        let text = |name| row.get_str(name).unwrap_or_default().trim().to_owned();
        let caption = Caption { title: text("SongName"), artist: text("Artist"), album: text("Album") };
        if caption.title.is_empty() || caption.artist.is_empty() {
            continue;
        }
        let Ok(chain) = mpf.song_chain(&graph, event, 64) else { continue };
        if chain.segments.len() != 1 {
            continue;
        }
        let Ok(reader) = ChainReader::new(&mpf, &source, &chain) else { continue };
        tracks.push(Track {
            key: format!("carbon:{event:08x}"),
            group: Group::Carbon,
            caption,
            seconds: chain.total_secs() as f32,
            rate: reader.sample_rate(),
            media: Media::Carbon { path: path.to_owned(), mpf: mpf.clone(), chain: Arc::new(chain) },
        });
    }
    tracks.sort_by_cached_key(|track| track.caption.artist.to_lowercase());
    Ok(tracks)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::audio::radio::{Backend, Files};

    #[test]
    #[ignore = "read-only local music libraries, NFSC_GAME_DIR and NFSMW_GAME_DIR"]
    fn linked_song_meters() {
        let tracks = linked().unwrap();
        assert_eq!(tracks.len(), 30);
        let mut keys = std::collections::HashSet::new();
        let mut carbon = Vec::new();
        for track in tracks {
            assert!(keys.insert(track.key.clone()));
            assert!(track.seconds > 90.0);
            let data = track.start().unwrap();
            carbon.push(meter(data.blocks, data.sample_rate));
        }
        let dir = GameDir::open(std::env::var_os("NFSMW_GAME_DIR").unwrap()).unwrap();
        let db = Database::open(&dir.read("GLOBAL/ATTRIBUTES.BIN").unwrap()).unwrap();
        let files = Files::new(
            &dir.read("SOUND/PFDATA/MW_Music.mpf").unwrap(),
            dir.resolve("SOUND/PFDATA/MW_Music.mus").unwrap().to_owned(),
        )
        .unwrap();
        let mut mw = Vec::new();
        for song in nfsmw_data::music::songs(&db) {
            let data = files.open(&files.chain(song.event).unwrap()).unwrap();
            mw.push(meter(data.blocks, data.sample_rate));
        }
        assert_eq!(mw.len(), 26);
        carbon.sort_by(f32::total_cmp);
        mw.sort_by(f32::total_cmp);
        let ratio = carbon[carbon.len() / 2] / mw[mw.len() / 2];
        assert!((0.8..1.2).contains(&ratio), "linked vs installed level ratio {ratio}");
        for (name, values) in [("MW", mw), ("Carbon", carbon)] {
            println!(
                "{name}: {} streams, RMS min {:.4} median {:.4} max {:.4}",
                values.len(),
                values[0],
                values[values.len() / 2],
                values[values.len() - 1]
            );
        }
    }

    fn meter(blocks: std::sync::mpsc::Receiver<Vec<kira::Frame>>, rate: u32) -> f32 {
        let mut sum = 0.0;
        let mut n = 0;
        for block in blocks {
            for frame in block {
                assert!(frame.left.is_finite() && frame.right.is_finite());
                sum += f64::from(frame.left * frame.left + frame.right * frame.right);
                n += 1;
            }
            if n >= 15 * rate {
                break;
            }
        }
        assert!(n >= 15 * rate && sum > 1.0);
        (sum / (2.0 * f64::from(n))).sqrt() as f32
    }
}
