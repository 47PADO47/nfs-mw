//! The immediate-mode UI host (egui): turns Bevy's input into egui events, and egui's output into the
//! renderer-neutral [`UiLayer`](blackbox_gfx::UiLayer) that the render bridge draws.
//!
//! Nothing here draws or touches the renderer. The panels (metrics, console) live in `devtools` and only
//! see an `egui::Context`; under a full Bevy move this host would be replaced by `bevy_egui`.

mod fonts;
mod input;
mod keys;
mod output;
mod platform;

use bevy_app::{App, Plugin, PreUpdate};
use bevy_ecs::prelude::*;
use bevy_input::InputSystems;
use blackbox_gfx::UiMesh;

pub use input::GuiInput;
pub use output::{OwnedPatch, UiOutput};
pub(crate) use platform::Platform;

/// The egui context, shared by every panel.
#[derive(Resource, Clone, Default)]
pub struct Gui {
    pub ctx: egui::Context,
}

pub struct GuiPlugin;

impl Plugin for GuiPlugin {
    fn build(&self, app: &mut App) {
        app.init_resource::<Gui>()
            .init_resource::<GuiInput>()
            .init_resource::<UiOutput>()
            .insert_non_send(Platform::default())
            .add_systems(PreUpdate, input::collect.after(InputSystems))
            .add_systems(bevy_app::PostUpdate, platform::apply);
    }
}

/// The screen and the pointer in points `scale` times as many as the window's.
fn zoom_input(raw: &mut egui::RawInput, scale: f32) {
    if let Some(rect) = &mut raw.screen_rect {
        *rect = *rect * scale;
    }
    for event in &mut raw.events {
        match event {
            egui::Event::PointerMoved(pos) | egui::Event::PointerButton { pos, .. } => *pos *= scale,
            _ => {}
        }
    }
}

impl Gui {
    /// Run one egui pass: `input` in, `panels` draw, the result converted into `out`. The panels are drawn `zoom` times larger
    /// than the window's own scale; `input` and what comes out are in the window's points all the same, since the HUD adds its
    /// meshes to the same layer.
    pub fn frame(
        &self,
        mut raw: egui::RawInput,
        pixels_per_point: f32,
        zoom: f32,
        out: &mut UiOutput,
        panels: impl FnOnce(&egui::Context),
    ) {
        zoom_input(&mut raw, 1.0 / zoom);
        self.ctx.set_pixels_per_point(pixels_per_point * zoom);
        fonts::follow_language(&self.ctx);
        self.ctx.begin_pass(raw);
        panels(&self.ctx);
        let full = self.ctx.end_pass();
        output::convert(&self.ctx, full, out);
        if let Some(layer) = out.layer.as_mut() {
            output::scale(layer, zoom);
        }
    }

    /// Shapes drawn outside an egui pass (the split-screen strips, drawn over the packages): tessellated into the
    /// renderer's meshes at `pixels_per_point`.
    pub fn tessellate(&self, shapes: Vec<egui::epaint::ClippedShape>, pixels_per_point: f32) -> Vec<UiMesh> {
        output::to_meshes(self.ctx.tessellate(shapes, pixels_per_point))
    }
}
