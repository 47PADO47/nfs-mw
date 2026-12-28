//! The host side of the runtime: setting values by object (data binding) and reading them back.

use glam::{Quat, Vec3};

use super::{ObjectRef, Runtime};
use crate::package::word;

impl Runtime {
    /// Runs `change` on the state of an object. It returns whether it changed anything, and a change counts towards the
    /// package's revision (see [`Runtime::revision`]); a setter that repeats the value it holds leaves the revision alone.
    fn edit(&mut self, o: ObjectRef, change: impl FnOnce(&mut super::ObjState) -> bool) {
        let Some(p) = self.running_mut(o.package) else { return };
        let Some(s) = p.objects.get_mut(o.index) else { return };
        if change(s) {
            p.touch();
        }
    }

    /// Shows or hides an object (and its children) without touching its scripts.
    pub fn set_hidden(&mut self, o: ObjectRef, hidden: bool) {
        self.edit(o, |s| std::mem::replace(&mut s.hidden, hidden) != hidden);
    }

    /// Replaces the text of a string object (instead of its stored text and the language table).
    pub fn set_text(&mut self, o: ObjectRef, text: impl Into<String>) {
        self.edit(o, |s| {
            let text = text.into();
            if s.text.as_deref() == Some(text.as_str()) {
                return false;
            }
            s.text = Some(text);
            true
        });
    }

    /// As [`Runtime::set_text`] for a borrowed string: nothing is allocated when the text is the one the object shows,
    /// and a changed text reuses the buffer of the old one.
    pub fn set_text_str(&mut self, o: ObjectRef, text: &str) {
        self.edit(o, |s| {
            let Some(shown) = s.text.as_mut() else {
                s.text = Some(text.to_owned());
                return true;
            };
            if shown == text {
                return false;
            }
            shown.clear();
            shown.push_str(text);
            true
        });
    }

    /// Gives a string object another language label; clears a text set by the host.
    pub fn set_label(&mut self, o: ObjectRef, label: u32) {
        self.edit(o, |s| {
            if s.label == label && s.text.is_none() {
                return false;
            }
            s.label = label;
            s.text = None;
            true
        });
    }

    /// Sets the rotation of the object about the z axis, in radians (a needle).
    pub fn set_rotation_z(&mut self, o: ObjectRef, radians: f32) {
        self.edit(o, |s| s.data.set_rotation(Quat::from_rotation_z(radians)));
    }

    /// Sets the rotation of a multi image's mask about its pivot, in degrees (a gauge that fills: the nitrous
    /// bar, the redline). Other objects ignore it.
    pub fn set_mask_rotation(&mut self, o: ObjectRef, degrees: f32) {
        self.edit(o, |s| s.data.set_f32(word::MULTI_PIVOT_ROT + 2, degrees));
    }

    pub fn set_position(&mut self, o: ObjectRef, position: Vec3) {
        self.edit(o, |s| s.data.set_position(position));
    }

    /// Sets the x and y of the pivot (the point a rotation turns about), keeping its z.
    pub fn set_pivot_xy(&mut self, o: ObjectRef, x: f32, y: f32) {
        self.edit(o, |s| {
            let z = s.data.pivot().z;
            s.data.set_pivot(Vec3::new(x, y, z))
        });
    }

    /// Sets the texture rectangle `[u0, v0, u1, v1]` of a multi image's mask (its first extra texture), which the
    /// tree reports as `mask_uv`. Other objects ignore it.
    pub fn set_mask_uv(&mut self, o: ObjectRef, uv: [f32; 4]) {
        self.edit(o, |s| s.data.set_multi_uv(0, uv));
    }

    /// Sets the x and y of the position, keeping the depth.
    pub fn set_position_xy(&mut self, o: ObjectRef, x: f32, y: f32) {
        self.edit(o, |s| {
            let z = s.data.position().z;
            s.data.set_position(Vec3::new(x, y, z))
        });
    }

    /// Sets the width and height of an image or the scale of a string, keeping the depth.
    pub fn set_size_xy(&mut self, o: ObjectRef, width: f32, height: f32) {
        self.edit(o, |s| {
            let wide = s.data.set_f32(word::SIZE, width);
            let high = s.data.set_f32(word::SIZE + 1, height);
            wide | high
        });
    }

    /// Sets the texture rectangle `[u0, v0, u1, v1]` of an image.
    pub fn set_uv(&mut self, o: ObjectRef, uv: [f32; 4]) {
        self.edit(o, |s| {
            let mut changed = false;
            for (i, v) in uv.into_iter().enumerate() {
                changed |= s.data.set_f32(word::UV + i, v);
            }
            changed
        });
    }

    /// Sets the colour and alpha (red, green, blue, alpha) of the object.
    pub fn set_colour_rgba(&mut self, o: ObjectRef, rgba: [u8; 4]) {
        self.set_colour(o, [rgba[0], rgba[1], rgba[2]]);
        self.set_alpha(o, rgba[3]);
    }

    /// The position of the object relative to its parent.
    pub fn position(&self, o: ObjectRef) -> Option<Vec3> {
        Some(self.object(o)?.data.position())
    }

    /// The size of the object.
    pub fn size(&self, o: ObjectRef) -> Option<Vec3> {
        Some(self.object(o)?.data.size())
    }

    /// What a string object shows and how it is set: the resolved text, the font key, the justification, the
    /// leading, the maximum width and the object's scale.
    pub fn string_info(&self, o: ObjectRef) -> Option<StringInfo> {
        let p = self.running(o.package)?;
        let (def, state) = (p.def.objects.get(o.index)?, p.objects.get(o.index)?);
        let s = def.string.as_ref()?;
        let text = match (&state.text, def.flags & 2 == 0 && state.label != 0) {
            (Some(t), _) => t.clone(),
            (None, true) => self.resolve_label(state.label).unwrap_or_else(|| s.text.clone()),
            (None, false) => s.text.clone(),
        };
        let font = def.resource.and_then(|r| p.def.resources.get(r)).map_or(0, |r| r.handle);
        let size = state.data.size();
        Some(StringInfo {
            text,
            font,
            justification: s.justification,
            leading: s.leading,
            max_width: s.max_width,
            scale: (size.x, size.y),
        })
    }

    /// The first object whose name hashes from `name` (any case).
    pub fn find_name(&self, package: super::PackageId, name: &str) -> Option<ObjectRef> {
        self.find(package, crate::hash::fe_hash_upper(name))
    }

    /// Sets the alpha (0..255) of the object.
    pub fn set_alpha(&mut self, o: ObjectRef, alpha: u8) {
        self.edit(o, |s| s.data.set_alpha(alpha as i32));
    }

    /// The alpha (0..255) of the object as it is now, after the package's scripts have run.
    pub fn alpha(&self, o: ObjectRef) -> Option<u8> {
        let s = self.running(o.package)?.objects.get(o.index)?;
        Some(s.data.alpha().clamp(0, 255) as u8)
    }

    /// The current object colour and alpha, after its scripts have run.
    pub fn colour_rgba(&self, o: ObjectRef) -> Option<[u8; 4]> {
        Some(self.object(o)?.data.colour_rgba())
    }

    /// Sets the colour (red, green, blue) of the object.
    pub fn set_colour(&mut self, o: ObjectRef, rgb: [u8; 3]) {
        self.edit(o, |s| {
            let blue = s.data.set_i32(word::COLOUR, rgb[2] as i32);
            let green = s.data.set_i32(word::COLOUR + 1, rgb[1] as i32);
            let red = s.data.set_i32(word::COLOUR + 2, rgb[0] as i32);
            blue | green | red
        });
    }

    /// Swaps the texture of an image: `texture` is the key (hash of the upper-cased name) in the texture packs.
    pub fn set_texture(&mut self, o: ObjectRef, texture: u32) {
        self.edit(o, |s| s.texture.replace(texture) != Some(texture));
    }

    /// The script an object runs, and how far it is in seconds.
    pub fn script_clock(&self, o: ObjectRef) -> Option<(u32, f32)> {
        let state = self.object(o)?;
        let script = state.scripts.get(state.current?)?;
        Some((script.id, state.time as f32 / self.ticks_per_second))
    }

    /// Switches an object to its script with this id, from time 0.
    pub fn run_script(&mut self, o: ObjectRef, script: u32) {
        self.set_script(o.package, o.index, script);
    }

    /// The id of the script an object is playing.
    pub fn script_of(&self, o: ObjectRef) -> Option<u32> {
        self.current_script_id(o.package, o.index)
    }
}

/// See [`Runtime::string_info`].
#[derive(Clone, Debug, PartialEq)]
pub struct StringInfo {
    pub text: String,
    pub font: u32,
    pub justification: u32,
    pub leading: i32,
    pub max_width: i32,
    pub scale: (f32, f32),
}
