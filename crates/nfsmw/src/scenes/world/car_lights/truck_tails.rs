//! Night-cycle rear lamp mounts for stock heavy bodies with missing or centre-clustered markers.
use super::{CarModel, Kind, Lamp, Vec3};
use glam::{Vec2, Vec3Swizzles};
use nfsmw_data::car::mods::lamp_flares::{self, Lit};

pub(super) fn fit(model: &CarModel, authored: &[Lamp]) -> Option<Vec<Lamp>> {
    let placement = model.placements.iter().find(|p| p.slot == nfsmw_data::car::slot::BODY)?;
    let solid = model.solids.get(&placement.solid)?;
    let family = solid.name.strip_suffix("_KIT00_BODY_A")?;
    let height = match family {
        "SEMI" | "GARB" | "CEMTR" | "TRAFCEMTR" | "TRAFDMPTR" => 0.53,
        "TRAILERA" | "TRAILERB" | "TRAILERCMT" | "TRAILERCON" | "TRAILERCRATE" | "TRAILERLOG" => 0.35,
        _ => return None,
    };
    if lamp_flares::of(&model.name).is_some_and(|l| l.covers(Lit::Tail) || l.covers(Lit::Brake)) {
        return None;
    }
    let mut tails = authored.iter().filter(|l| l.kind == Kind::Tail).peekable();
    if tails.peek().is_some()
        && !(matches!(family, "CEMTR" | "TRAFCEMTR" | "TRAFDMPTR") && tails.all(|l| l.at.y.abs() < 0.3))
    {
        return None;
    }
    let min = Vec3::from_array(solid.bounds_min);
    let max = Vec3::from_array(solid.bounds_max);
    let half_width = (max.y - min.y) * 0.5;
    let centre = (max.y + min.y) * 0.5;
    let mut mounts = [None, None];
    let mut scores = [f32::INFINITY; 2];
    for group in &solid.groups {
        let start = group.first_index as usize;
        let indices = solid.indices.get(start..start.checked_add(group.num_indices as usize)?)?;
        for tri in indices.as_chunks::<3>().0 {
            let vertex = |i: u16| {
                solid.vertices.get(group.base_vertex as usize + usize::from(i)).map(|v| Vec3::from_array(v.position))
            };
            let (a, b, c) = (vertex(tri[0])?, vertex(tri[1])?, vertex(tri[2])?);
            if a.x.min(b.x).min(c.x) > min.x + 1.6 {
                continue;
            }
            let ab = b - a;
            let ac = c - a;
            let det = ab.yz().perp_dot(ac.yz());
            if det.abs() < 1e-5 {
                continue;
            }
            // Cast parallel rays into the lower outer fascia. Pick a point actually on
            // the rear mesh; a trailer's overall bounds can end at an open ramp or load.
            for (side, sign) in [1.0, -1.0].into_iter().enumerate() {
                for width in [0.8, 0.72, 0.88, 0.64, 0.96] {
                    let y = centre + sign * half_width * width;
                    for offset in [0.0, 0.12, -0.12, 0.24, -0.24] {
                        let z = height + offset;
                        let q = Vec2::new(y, z) - a.yz();
                        let u = q.perp_dot(ac.yz()) / det;
                        let v = ab.yz().perp_dot(q) / det;
                        if u < 0.0 || v < 0.0 || u + v > 1.0 {
                            continue;
                        }
                        let x = a.x + u * ab.x + v * ac.x;
                        if x > min.x + 1.6 {
                            continue;
                        }
                        let score = x - min.x + 1.5 * ((width - 0.8) * half_width).abs() + offset.abs();
                        if score < scores[side] {
                            scores[side] = score;
                            mounts[side] = Some(placement.transform.transform_point3(Vec3::new(x, y, z)));
                        }
                    }
                }
            }
        }
    }
    let [Some(left), Some(right)] = mounts else { return None };
    let mut result: Vec<_> = authored.iter().copied().filter(|l| l.kind != Kind::Tail).collect();
    for (at, flags) in [(left, 8), (right, 16)] {
        result.push(Lamp {
            at,
            kind: Kind::Tail,
            flags,
            direction: placement.transform.transform_vector3(Vec3::NEG_X).normalize_or_zero(),
        });
    }
    Some(result)
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::scenes::world::{
        car_light_flares::intensity,
        car_lights::{CarLights, LampState},
    };

    #[test]
    #[ignore = "requires installed truck and trailer models"]
    fn installed_truck_tail_mounts_follow_running_brake_and_damage_states() {
        let dir = game_install::GameDir::open(std::env::var_os("NFSMW_GAME_DIR").expect("install")).unwrap();
        for name in [
            "SEMI",
            "TRAILERA",
            "TRAILERB",
            "TRAILERCMT",
            "TRAILERCON",
            "TRAILERCRATE",
            "TRAILERLOG",
            "TRAFCEMTR",
            "TRAFDMPTR",
            "TRAFGARB",
        ] {
            let model = nfsmw_data::car::load_driving(
                &dir,
                name,
                &nfsmw_data::car::LoadOptions { lod: 'A', all_parts: false, preset: None },
            )
            .unwrap();
            let lamps = CarLights::for_model(&model);
            assert_eq!(lamps.has_truck_mounts(), name != "TRAFGARB", "{name}");
            let tails: Vec<_> = lamps.flare_lamps(true).iter().filter(|l| l.kind == Kind::Tail).collect();
            assert_eq!(tails.len(), 2, "{name}");
            assert!(
                tails[0].at.y * tails[1].at.y < 0.0 && (tails[0].at.y - tails[1].at.y).abs() > 1.4,
                "{name}: {tails:?}"
            );
            let levels = |s| {
                intensity::samples(&lamps, s).filter(|(l, _)| l.kind == Kind::Tail).map(|(_, i)| i).collect::<Vec<_>>()
            };
            let night = LampState { adaptive: true, headlights: true, ..Default::default() };
            assert_eq!(levels(night), [0.2; 2]);
            assert_eq!(levels(LampState { headlights: false, ..night }), [0.0; 2]);
            assert_eq!(levels(LampState { brake: 1.0, ..night }), [1.0; 2]);
            assert_eq!(levels(LampState { broken: 24, ..night }), [0.0; 2]);
            assert_eq!(lamps.flare_lamps(false), lamps.lamps());
            eprintln!("{name}: {:?}", tails.iter().map(|l| l.at).collect::<Vec<_>>());
        }
    }
}
