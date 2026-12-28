//! The pointer on the scrollbar of My Cars: its arrows, its track and its handle.

use blackbox_feng::ObjectRef;
use glam::Vec2;

use super::super::super::Page;
use super::Manager;
use crate::frontend::logic::Cx;

impl Manager {
    pub(super) fn click_scrollbar(&mut self, cx: &mut Cx, point: Vec2) -> bool {
        if self.page != Page::Manager || self.done {
            return false;
        }
        if self.click_scrollbar_track(cx, point) {
            return true;
        }
        let mut controls = Vec::new();
        for (name, by) in [("scrollbar_Arrow_1", -5), ("scrollbar_Arrow_2", 5)] {
            let Some(group) = cx.named(name) else {
                continue;
            };
            let Some(package) = cx.rt.package(cx.package) else {
                continue;
            };
            let guid = package.objects[group.index].guid;
            controls.push((group, by));
            controls.extend(
                package
                    .objects
                    .iter()
                    .enumerate()
                    .filter(|(_, object)| object.parent == Some(guid))
                    .map(|(index, _)| (ObjectRef { package: cx.package, index }, by)),
            );
        }
        let objects: Vec<_> = controls.iter().map(|(object, _)| *object).collect();
        let Some(hit) = cx.rt.object_at(&objects, point) else {
            return false;
        };
        let Some((_, by)) = controls.iter().find(|(object, _)| *object == hit) else {
            return false;
        };
        self.shift(cx, *by);
        true
    }

    fn click_scrollbar_track(&mut self, cx: &mut Cx, point: Vec2) -> bool {
        let (Some(backing), Some(handle)) = (cx.named("scrollbar_Backing"), cx.named("scrollbar_Handle")) else {
            return false;
        };
        let Some(hit) = cx.rt.object_at(&[backing, handle], point) else {
            return false;
        };
        if hit == handle {
            self.accept();
            return true;
        }
        let Some(quad) = cx.rt.object_quad(handle) else {
            return false;
        };
        let edges = [(-0.5, -0.5), (0.5, -0.5), (-0.5, 0.5), (0.5, 0.5)]
            .map(|(x, y)| quad.transform_point3(glam::Vec3::new(x, y, 0.0)).y);
        let top = edges.into_iter().fold(f32::INFINITY, f32::min);
        let bottom = edges.into_iter().fold(f32::NEG_INFINITY, f32::max);
        let by = match (point.y < top, point.y > bottom) {
            (true, _) => -5,
            (_, true) => 5,
            _ => return false,
        };
        self.shift(cx, by);
        true
    }
}
