//! Writes the lamp ends of traffic cars with the places of their indicators, for a contact sheet drawn outside the game.
//!
//! `NFSMW_LAMP_SHEET` is the folder to write to and holds `cars.txt`: lines `mod <priority> <id> <folder>` for the mods to
//! mount and `car <name>` for the cars to write.

use std::fmt::Write as _;
use std::path::PathBuf;

use glam::Vec3;

use super::CarLights;

#[test]
#[ignore = "needs the installed game; writes files for a contact sheet, CPU only"]
fn installed_lamp_sheet() {
    let out = PathBuf::from(std::env::var_os("NFSMW_LAMP_SHEET").expect("NFSMW_LAMP_SHEET"));
    let mut dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("install")).unwrap();
    let list = std::fs::read_to_string(out.join("cars.txt")).unwrap();
    let mut mods = Vec::new();
    for line in list.lines().filter_map(|line| line.strip_prefix("mod ")) {
        let mut words = line.splitn(3, ' ');
        let (priority, id, folder) = (words.next().unwrap(), words.next().unwrap(), words.next().unwrap());
        let (priority, folder) = (priority.parse().unwrap(), PathBuf::from(folder));
        if folder.join("files").is_dir() {
            dir.add_overlay(id, folder.join("files"), priority).unwrap();
        }
        mods.push(crate::modding::content::ModDir { id: id.into(), dir: folder, priority, settings: Vec::new() });
    }
    crate::modding::content::register(&dir, &mods);
    for name in list.lines().filter_map(|line| line.strip_prefix("car ")) {
        let options = nfsmw_data::car::LoadOptions { lod: 'A', all_parts: false, preset: None };
        let model = match nfsmw_data::car::load_driving(&dir, name, &options) {
            Ok(model) => model,
            Err(error) => {
                eprintln!("{name}: {error:#}");
                continue;
            }
        };
        let lights = CarLights::for_model(&model);
        let mut text = String::new();
        for lamp in lights.lamps() {
            writeln!(text, "lamp {:?} {} {} {} {}", lamp.kind, lamp.at.x, lamp.at.y, lamp.at.z, lamp.direction.x)
                .unwrap();
        }
        for i in lights.indicators() {
            let (c, d) = (i.lens.centre, i.lens.direction);
            let pieces = i.lens.points.len() / 3;
            let kind = format!("{:?} {:?} {} {pieces}", i.end, i.colour, i.lens.radius);
            writeln!(text, "indicator {} {} {} {} {} {} {kind}", c.x, c.y, c.z, d.x, d.y, d.z).unwrap();
        }
        let mut triangles: Vec<f32> = Vec::new();
        let mut arts: Vec<u32> = Vec::new();
        for placement in &model.placements {
            let Some(solid) = model.solids.get(&placement.solid) else { continue };
            for group in &solid.groups {
                let art = group.diffuse_texture(solid).map_or(0, |hash| {
                    let swapped = model.swaps.resolve(hash);
                    if model.textures.contains_key(&swapped) { swapped } else { hash }
                });
                let index = arts.iter().position(|a| *a == art).unwrap_or_else(|| {
                    arts.push(art);
                    arts.len() - 1
                });
                let first = group.first_index as usize;
                let Some(indices) = solid.indices.get(first..first + group.num_indices as usize) else { continue };
                for tri in indices.as_chunks::<3>().0 {
                    let vertex = |i: u16| solid.vertices.get(group.base_vertex as usize + usize::from(i));
                    let [Some(a), Some(b), Some(c)] = tri.map(vertex) else { continue };
                    triangles.push(index as f32);
                    for v in [a, b, c] {
                        let at = placement.transform.transform_point3(Vec3::from_array(v.position));
                        triangles.extend(at.to_array().into_iter().chain(v.uv));
                    }
                }
            }
        }
        let bytes: Vec<u8> = triangles.iter().flat_map(|value| value.to_le_bytes()).collect();
        std::fs::write(out.join(format!("{name}.tri")), bytes).unwrap();
        for (index, art) in arts.iter().enumerate() {
            let label = model.textures.get(art);
            let Some((texture, rgba)) = label.and_then(|t| Some((t, blackbox_tpk::decode_rgba8(t)?))) else {
                writeln!(text, "art {index} {art:08X} 0 0 -").unwrap();
                continue;
            };
            writeln!(text, "art {index} {art:08X} {} {} {}", texture.width, texture.height, texture.name).unwrap();
            let file = out.join(format!("art-{name}-{index}.rgba"));
            std::fs::write(file, &rgba[..texture.width as usize * texture.height as usize * 4]).unwrap();
        }
        std::fs::write(out.join(format!("{name}.txt")), text).unwrap();
    }
}
