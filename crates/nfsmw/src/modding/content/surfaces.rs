//! Surface layers of the loaded mods: `surfaces/<name>.toml` names variation maps for repeating textures, decal pictures
//! and a list of places (`docs/modding/api-surfaces.md`). The renderer draws them (`docs/specs/surface-layers.md`).

use std::collections::HashMap;
use std::sync::OnceLock;

use anyhow::{Context, Result, ensure};
use blackbox_gfx::{
    LAYER_PICTURE_SIZE, MAX_PICTURES, MAX_VARIATION_MAPS, SurfaceDecal, SurfaceLayers, VARIATION_MAP_SIZE,
};
use blackbox_modding::content::TextureConvert;
use blackbox_tpk::{PixelFormat, Texture};
use game_install::GameDir;
use glam::{Quat, Vec3};
use serde::Deserialize;

use super::{ModDir, mod_dirs, replace::textures::read_picture, toml_files};

const FOLDER: &str = "surfaces";

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
struct Manifest {
    format: u32,
    /// A text file under `files/` with one decal per line.
    places: Option<String>,
    #[serde(default, rename = "picture")]
    pictures: Vec<Picture>,
    #[serde(default, rename = "map")]
    maps: Vec<Map>,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Picture {
    name: String,
    file: String,
    relief: Option<String>,
    #[serde(default)]
    blend: Blend,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Blend {
    #[default]
    Paint,
    Stain,
}

#[derive(Debug, Clone, Deserialize)]
#[serde(deny_unknown_fields)]
struct Map {
    texture: String,
    file: String,
}

/// Every mod's declarations, in load order; a map or picture that is named again is replaced.
#[derive(Debug, Default)]
struct Catalog {
    pictures: Vec<Picture>,
    maps: Vec<Map>,
    /// Map number (from 1) by the texture's name in upper case.
    numbers: HashMap<String, u8>,
    places: Vec<String>,
}

impl Catalog {
    fn read(mods: &[ModDir]) -> Self {
        let mut catalog = Self::default();
        for m in mods {
            for path in toml_files(&m.dir.join(FOLDER)) {
                match read_manifest(&path) {
                    Ok(manifest) => catalog.add(manifest),
                    Err(error) => log::warn!("mod {}: {} is not used: {error:#}", m.id, path.display()),
                }
            }
        }
        catalog
    }

    fn add(&mut self, manifest: Manifest) {
        for picture in manifest.pictures {
            if let Some(known) = self.pictures.iter_mut().find(|known| known.name == picture.name) {
                *known = picture;
                continue;
            }
            if self.pictures.len() == MAX_PICTURES {
                log::warn!("surface decals: {} is left out, {MAX_PICTURES} pictures are the most", picture.name);
                continue;
            }
            self.pictures.push(picture);
        }
        for map in manifest.maps {
            let name = map.texture.to_ascii_uppercase();
            if let Some(&number) = self.numbers.get(&name) {
                self.maps[usize::from(number) - 1] = map;
                continue;
            }
            if self.maps.len() == MAX_VARIATION_MAPS {
                log::warn!("variation maps: {name} is left out, {MAX_VARIATION_MAPS} maps are the most");
                continue;
            }
            self.maps.push(map);
            self.numbers.insert(name, self.maps.len() as u8);
        }
        self.places.extend(manifest.places);
    }

    fn load(&self, dir: &GameDir) -> SurfaceLayers {
        let picture = |path: &str, side: u32, format: PixelFormat| {
            load_picture(dir, path, side, format).unwrap_or_else(|error| {
                log::warn!("surface layers: {path} is not used: {error:#}");
                Vec::new()
            })
        };
        let maps = self.maps.iter().map(|map| picture(&map.file, VARIATION_MAP_SIZE, PixelFormat::Argb8888)).collect();
        let (pictures, relief) = self.picture_layers(|path| picture(path, LAYER_PICTURE_SIZE, PixelFormat::Dxt5));
        let mut decals = Vec::new();
        for path in &self.places {
            match dir.read(path).map(|bytes| String::from_utf8_lossy(&bytes).into_owned()) {
                Ok(text) => decals.extend(self.places_of(path, &text)),
                Err(error) => log::warn!("surface decals: {path} is not read: {error}"),
            }
        }
        for decal in &mut decals {
            decal.relief = relief[usize::from(decal.picture)];
        }
        SurfaceLayers { maps, pictures, decals }
    }

    /// Keep colour indices stable. Only valid companions occupy extra layers, one per picture
    /// at most. A failed companion read leaves all placements of that picture colour-only.
    fn picture_layers(&self, read: impl Fn(&str) -> Vec<u8>) -> (Vec<Vec<u8>>, Vec<Option<u8>>) {
        let mut layers: Vec<_> = self.pictures.iter().map(|p| read(&p.file)).collect();
        let mut relief = vec![None; layers.len()];
        for (index, picture) in self.pictures.iter().enumerate() {
            let Some(path) = &picture.relief else { continue };
            let data = read(path);
            if !data.is_empty() {
                relief[index] = Some(u8::try_from(layers.len()).expect("two layers per picture at most"));
                layers.push(data);
            }
        }
        (layers, relief)
    }

    /// The decals of a places file. A line that cannot be read is left out; the first is logged.
    fn places_of(&self, path: &str, text: &str) -> Vec<SurfaceDecal> {
        let mut decals = Vec::new();
        let mut refused = 0;
        for (number, line) in text.lines().enumerate() {
            let line = line.split('#').next().unwrap_or("").trim();
            if line.is_empty() {
                continue;
            }
            match self.place(line) {
                Ok(decal) => decals.push(decal),
                Err(error) => {
                    if refused == 0 {
                        log::warn!("surface decals: {path}, line {}: {error:#}", number + 1);
                    }
                    refused += 1;
                }
            }
        }
        if refused > 0 {
            log::warn!("surface decals: {path}: {refused} lines are left out");
        }
        decals
    }

    /// `NAME x y z nx ny nz width height roll opacity [r g b]`.
    fn place(&self, line: &str) -> Result<SurfaceDecal> {
        let (name, numbers) = line.split_once(char::is_whitespace).context("a name and its numbers are needed")?;
        let picture =
            self.pictures.iter().position(|p| p.name == name).with_context(|| format!("no picture {name}"))?;
        let values: Vec<f32> = numbers
            .split_whitespace()
            .map(|word| word.parse::<f32>().with_context(|| format!("{word:?} is not a number")))
            .collect::<Result<_>>()?;
        ensure!(values.iter().all(|v| v.is_finite()), "a number is not finite");
        let (&[x, y, z, nx, ny, nz, width, height, roll, opacity], tint) =
            values.split_first_chunk::<10>().context("ten numbers are needed")?;
        let tint = match tint {
            [] => [1.0; 3],
            &[r, g, b] => [r, g, b],
            _ => anyhow::bail!("a tint has three numbers"),
        };
        let normal = Vec3::new(nx, ny, nz).try_normalize().context("the normal has no length")?;
        ensure!((0.02..64.0).contains(&width) && (0.02..64.0).contains(&height), "the size is out of range");
        // World up along the surface; level surfaces have none and take +y.
        let above = if normal.z.abs() > 0.99 { Vec3::Y } else { Vec3::Z };
        let turn = Quat::from_axis_angle(normal, roll.to_radians());
        let up = turn * (above - normal * above.dot(normal)).normalize();
        Ok(SurfaceDecal {
            picture: picture as u8,
            relief: None,
            stain: self.pictures[picture].blend == Blend::Stain,
            centre: [x, y, z],
            normal: normal.to_array(),
            right: up.cross(normal).to_array(),
            up: up.to_array(),
            size: [width, height],
            opacity,
            tint,
        })
    }
}

fn read_manifest(path: &std::path::Path) -> Result<Manifest> {
    let manifest: Manifest = toml::from_str(&std::fs::read_to_string(path)?)?;
    ensure!(manifest.format == 1, "format {} is not known", manifest.format);
    Ok(manifest)
}

/// A square picture with its full mip chain, as the renderer takes it.
fn load_picture(dir: &GameDir, path: &str, side: u32, format: PixelFormat) -> Result<Vec<u8>> {
    let texture = read_picture(dir, path, path, TextureConvert::Auto, None)?;
    ensure!((texture.width, texture.height) == (side, side), "it is not {side} by {side}");
    ensure!(texture.format == format, "it is {:?} and must be {format:?}", texture.format);
    ensure!(texture.mip_levels == side.ilog2() + 1, "it has {} mip levels", texture.mip_levels);
    Ok(renderer_bytes(texture))
}

/// The pack's texels in the renderer's order: BGRA becomes RGBA.
fn renderer_bytes(mut texture: Texture) -> Vec<u8> {
    if texture.format == PixelFormat::Argb8888 {
        for texel in texture.data.as_chunks_mut::<4>().0 {
            texel.swap(0, 2);
        }
    }
    texture.data
}

fn catalog() -> &'static Catalog {
    static CATALOG: OnceLock<Catalog> = OnceLock::new();
    CATALOG.get_or_init(|| Catalog::read(mod_dirs()))
}

/// The number of the variation map of the texture called `name`, from 1; 0 without one.
pub(crate) fn map_of(name: &str) -> u8 {
    let numbers = &catalog().numbers;
    if numbers.is_empty() {
        return 0;
    }
    numbers.get(&name.to_ascii_uppercase()).copied().unwrap_or(0)
}

/// Whether any mod has variation maps.
pub(crate) fn any_maps() -> bool {
    !catalog().maps.is_empty()
}

/// Whether any mod places decals.
pub(crate) fn any_decals() -> bool {
    !catalog().places.is_empty()
}

/// The install the files are read through, set once at start-up.
static DIR: OnceLock<GameDir> = OnceLock::new();

pub(super) fn register(dir: &GameDir) {
    // A second registration is reported by the caller.
    let _ = DIR.set(dir.clone());
}

/// Layers being read on a thread of their own.
pub(crate) type Loading = std::thread::JoinHandle<Option<SurfaceLayers>>;

/// Start reading the layers for a world that opens; `None` when no mod has any.
pub(crate) fn start() -> Option<Loading> {
    let dir = DIR.get()?;
    std::thread::Builder::new()
        .name("surface layers".into())
        .spawn(move || load(dir))
        .map_err(|error| log::warn!("surface layers: not read: {error}"))
        .ok()
}

/// Read the pictures and places of the loaded mods; `None` when no mod has any.
fn load(dir: &GameDir) -> Option<SurfaceLayers> {
    let catalog = catalog();
    if catalog.maps.is_empty() && catalog.places.is_empty() {
        return None;
    }
    let start = std::time::Instant::now();
    let layers = catalog.load(dir);
    log::info!(
        "surface layers: {} variation maps, {} pictures, {} decals in {} ms",
        layers.maps.len(),
        layers.pictures.len(),
        layers.decals.len(),
        start.elapsed().as_millis()
    );
    Some(layers)
}

#[cfg(test)]
#[path = "surfaces_tests.rs"]
mod tests;
