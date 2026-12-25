//! What a wall contact tells the sound and the visual effects, taken before the body answers it.

use blackbox_vehicle::rigid_body::RigidBody;

use super::{ContactPoint, VisualContact, WallContact, is_front};
use crate::audio::{CarContact, ContactSource};

/// The contact as the visual effects see it, before the body answers it.
pub(super) fn visual(body: &RigidBody, c: &WallContact) -> VisualContact {
    VisualContact {
        point: c.point,
        normal: c.normal,
        velocity: body.point_velocity(c.point),
        impulse_delta_v: 0.0,
        surface: c.info.map(|i| i.surface),
        kind: ContactPoint::from(c).kind,
        info: c.info,
        prop: c.prop.map(|(id, _)| id),
    }
}

/// The contact as the sound sees it, before the body answers it.
pub(super) fn sound(body: &RigidBody, c: &WallContact) -> CarContact {
    let rot = body.rotation();
    CarContact {
        body_pair: None,
        sound_profile: 0,
        vehicle: None,
        audio_zone: Some(nfsmw_data::sound::CollisionZone::from_local_normal(rot.transpose() * c.normal)),
        detached: false,
        source: if c.prop.is_some() { ContactSource::Object } else { ContactSource::World },
        identity: c.prop.map_or_else(
            || c.info.map_or(0, |i| (u64::from(i.section) << 32) | i.instance as u64),
            |(id, _)| u64::from(id),
        ),
        surface: c.info.map_or(0, |i| i.surface),
        point: c.point,
        normal: c.normal,
        velocity: body.point_velocity(c.point),
        delta_v: 0.0,
        front: is_front(rot, c.normal),
        bottom: false,
    }
}
