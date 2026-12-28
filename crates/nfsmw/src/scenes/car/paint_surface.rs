//! Calibrated Custom Glossy finish response, independent of the original GLOSS byte.
use blackbox_gfx::{GlossySurface, SurfaceKind};
use nfsmw_data::car::{Paint, finishes::Finish};

pub(super) fn finish_surface(finish: Finish) -> GlossySurface {
    let (roughness, coat, kind) = match finish {
        Finish::Gloss => (0.24, 1.0, SurfaceKind::Coated),
        Finish::Metallic => (0.30, 0.96, SurfaceKind::Metallic),
        Finish::Matte => (0.66, 0.05, SurfaceKind::Coated),
        Finish::Satin => (0.43, 0.45, SurfaceKind::Coated),
        Finish::Pearl => (0.29, 0.94, SurfaceKind::Pearl),
        Finish::Chrome => (0.12, 0.0, SurfaceKind::TintedChrome),
    };
    GlossySurface { roughness, coat, kind }
}

pub(super) fn response(paint: &Paint) -> Option<GlossySurface> {
    let (roughness, coat, kind) = match paint.name.as_str() {
        n if n.starts_with("MATTE") => (0.52, 0.25, SurfaceKind::Legacy),
        n if n.starts_with("CHROME") => (0.12, 0.0, SurfaceKind::TintedChrome),
        n if n.starts_with("METAL") => (0.32, 0.9, SurfaceKind::Metallic),
        n if n.starts_with("PEARL") => (0.30, 0.9, SurfaceKind::Pearl),
        n if n.starts_with("GLOSS") => (0.24, 1.0, SurfaceKind::Coated),
        n if n.starts_with("TRAFFIC_") => (0.30, 0.78, SurfaceKind::Coated),
        n if n.starts_with("COP_") => (0.30, 0.65, SurfaceKind::Coated),
        _ => return None,
    };
    Some(GlossySurface { roughness, coat, kind })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn traffic_and_police_paint_receive_a_restrained_coated_finish() {
        let gloss = finish_surface(Finish::Gloss);
        for name in ["TRAFFIC_BLUE", "COP_WHITE"] {
            let paint = Paint { name: name.into(), rgb: [120; 3], gloss: 0, light_material: None };
            let surface = response(&paint).unwrap();
            assert_eq!(surface.kind, SurfaceKind::Coated);
            assert!(surface.roughness > gloss.roughness && surface.coat < gloss.coat);
            assert!(surface.coat >= 0.65);
        }
    }

    #[test]
    fn matte_is_rough_with_minimal_coat_and_authored_gloss_is_not_reinterpreted() {
        let mut paint = Paint { name: "MATTE01_PAINT".into(), rgb: [120; 3], gloss: 0, light_material: None };
        let matte = response(&paint).unwrap();
        paint.gloss = 255;
        assert_eq!(response(&paint), Some(matte));
        paint.name = "GLOSS_L1_COLOR01".into();
        let gloss = response(&paint).unwrap();
        assert!(matte.roughness > gloss.roughness && matte.coat < gloss.coat);
        paint.name = "CHROME_L1_COLOR01".into();
        assert_eq!(response(&paint).unwrap().kind, SurfaceKind::TintedChrome);
        paint.name = "UNKNOWN_MOD_PAINT".into();
        assert_eq!(response(&paint), None);
    }
}
