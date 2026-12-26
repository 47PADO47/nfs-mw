//! The Video page: what most players look for, on one screen, and the Advanced page behind its last row.
use blackbox_gfx::Capabilities;

use super::hd_options::HdSetting;
use super::sections::Group;
use super::{Row, Setting, Title, row};
use crate::frontend::graphics_options::GraphicsSetting;
use crate::frontend::graphics_page::PageSetting;
use crate::frontend::graphics_switches::Switch;
use crate::frontend::post_options::PostSetting;
use crate::frontend::renderer_options::RendererSetting;
use crate::settings::levels::Group as Quality;

fn graphics(setting: GraphicsSetting) -> Row {
    row(Setting::Graphics(setting), setting.title())
}

fn page(setting: PageSetting) -> Row {
    row(Setting::Page(setting), setting.title())
}

fn switch(switch: Switch) -> Row {
    page(PageSetting::Switch(switch))
}

fn renderer(setting: RendererSetting) -> Row {
    row(Setting::Renderer(setting), setting.title())
}

/// Keep the rows the running renderer has.
fn offered(rows: Vec<Row>, caps: &Capabilities) -> Vec<Row> {
    let shown = |row: &Row| match row.setting {
        Setting::Page(setting) => setting.shown(caps),
        Setting::Graphics(setting) => setting.shown(caps),
        Setting::Renderer(setting) => setting.shown(caps),
        _ => true,
    };
    rows.into_iter().filter(shown).collect()
}

/// The first page: the presets and the window, then the sections of [`first_group_of`].
pub(super) fn first(caps: &Capabilities) -> Vec<Row> {
    // The Bevy renderer has its own levels of ray tracing.
    let rays = match caps.renderer {
        "blackbox" => page(PageSetting::RayTracing),
        _ => renderer(RendererSetting::RayTracing),
    };
    let rows = vec![
        graphics(GraphicsSetting::Quality),
        page(PageSetting::Look),
        row(Setting::WindowMode, Title::Key("options-window-mode")),
        page(PageSetting::Resolution),
        row(Setting::MaxFps, Title::Key("options-frame-limit")),
        row(Setting::Vsync, Title::Label(0x6CEB_9CB6)),
        row(Setting::Upscaler, Title::Key("options-upscaler")),
        renderer(RendererSetting::UpscaleQuality),
        renderer(RendererSetting::FrameGeneration),
        switch(Switch::RayReconstruction),
        row(Setting::RenderScale, Title::Key("options-render-scale")),
        row(Setting::UpscaleSharpness, Title::Key("options-sharpening")),
        row(Setting::Post(PostSetting::Aa), PostSetting::Aa.title()),
        page(PageSetting::DlssModel),
        page(PageSetting::Reflex),
        rays,
        switch(Switch::RayReflections),
        switch(Switch::RayShadows),
        switch(Switch::BounceLight),
        switch(Switch::RayTextures),
        graphics(GraphicsSetting::Hdr),
        page(PageSetting::MotionBlur),
        page(PageSetting::MotionBlurStrength),
        switch(Switch::SunShafts),
        page(PageSetting::NightBrightness),
        row(Setting::AdvancedGraphics, Title::Key("options-advanced-graphics")),
    ];
    offered(rows, caps)
}

/// The Advanced page: the quality choices and what is beside them, then the sections of [`group_of`].
pub(super) fn advanced(caps: &Capabilities) -> Vec<Row> {
    let levels = [
        Quality::Shadows,
        Quality::Reflections,
        Quality::Lamps,
        Quality::Surface,
        Quality::Ambient,
        Quality::World,
        Quality::Car,
    ];
    let mut rows: Vec<Row> = levels.map(|group| page(PageSetting::Level(group))).into();
    rows.extend([
        switch(Switch::DrawDistance),
        row(Setting::TrafficPreset, Title::Key("options-traffic-range-preset")),
        graphics(GraphicsSetting::TextureFiltering),
        switch(Switch::SoftShadows),
        switch(Switch::ContactShadows),
        switch(Switch::WetRoads),
        switch(Switch::RoadReflections),
        page(PageSetting::Colours),
        page(PageSetting::ColourStrength),
        page(PageSetting::Glow),
        page(PageSetting::Vignette),
        page(PageSetting::Wear),
        page(PageSetting::RainOnLens),
        switch(Switch::LitFog),
        row(Setting::TireSmoke, Title::Key("options-tire-smoke")),
        row(Setting::SmokeQuality, Title::Key("options-smoke-quality")),
        row(Setting::SmokeColorMode, Title::Key("options-smoke-color-mode")),
        row(Setting::SmokeColor, Title::Key("options-smoke-color")),
        row(Setting::SkidMarks, Title::Key("options-skid-marks")),
        row(Setting::CollisionSparks, Title::Key("options-collision-sparks")),
        row(Setting::ExhaustFlames, Title::Key("options-exhaust-flames")),
        row(Setting::SpeedTrails, Title::Key("options-speed-trails")),
        row(Setting::SpeedTrailStyle, Title::Key("options-speed-trail-style")),
        page(PageSetting::TailTrails),
        page(PageSetting::Monitor),
        renderer(RendererSetting::GraphicsApi),
        renderer(RendererSetting::Renderer),
        page(PageSetting::HdrBrightness),
        row(Setting::CustomFonts, Title::Key("options-custom-fonts")),
        row(Setting::Hd(HdSetting::Fonts), HdSetting::Fonts.title()),
        row(Setting::Hd(HdSetting::Cursor), HdSetting::Cursor.title()),
        row(Setting::Hd(HdSetting::Movies), HdSetting::Movies.title()),
        row(Setting::Metrics, Title::Key("options-performance-overlay")),
        page(PageSetting::AllSettings),
    ]);
    offered(rows, caps)
}

/// The section of the first page a row is in; `None` for the presets and the window at its top.
pub(super) fn first_group_of(setting: Setting) -> Option<Group> {
    match setting {
        Setting::Graphics(GraphicsSetting::Quality)
        | Setting::Page(PageSetting::Look | PageSetting::Resolution)
        | Setting::WindowMode
        | Setting::MaxFps
        | Setting::Vsync => None,
        Setting::Page(
            PageSetting::RayTracing
            | PageSetting::Switch(
                Switch::RayReflections | Switch::RayShadows | Switch::BounceLight | Switch::RayTextures,
            ),
        )
        | Setting::Renderer(RendererSetting::RayTracing) => Some(Group::RayTracing),
        Setting::Graphics(GraphicsSetting::Hdr)
        | Setting::Page(
            PageSetting::MotionBlur
            | PageSetting::MotionBlurStrength
            | PageSetting::NightBrightness
            | PageSetting::Switch(Switch::SunShafts),
        ) => Some(Group::Picture),
        Setting::AdvancedGraphics => Some(Group::More),
        _ => Some(Group::Upscaling),
    }
}

/// The section of the Advanced page a row is in; `None` for the quality choices at its top.
pub(super) fn group_of(setting: Setting) -> Option<Group> {
    match setting {
        Setting::Page(PageSetting::Switch(Switch::LitFog)) => Some(Group::Picture),
        Setting::Page(PageSetting::Level(_) | PageSetting::Switch(_))
        | Setting::TrafficPreset
        | Setting::Graphics(GraphicsSetting::TextureFiltering) => None,
        Setting::Page(
            PageSetting::Colours
            | PageSetting::ColourStrength
            | PageSetting::Glow
            | PageSetting::Vignette
            | PageSetting::Wear
            | PageSetting::RainOnLens,
        ) => Some(Group::Picture),
        Setting::Page(PageSetting::TailTrails)
        | Setting::TireSmoke
        | Setting::SmokeQuality
        | Setting::SmokeColorMode
        | Setting::SmokeColor
        | Setting::SkidMarks
        | Setting::CollisionSparks
        | Setting::ExhaustFlames
        | Setting::SpeedTrails
        | Setting::SpeedTrailStyle => Some(Group::Effects),
        Setting::CustomFonts | Setting::Hd(_) | Setting::Metrics | Setting::Page(PageSetting::AllSettings) => {
            Some(Group::Extras)
        }
        _ => Some(Group::Display),
    }
}
