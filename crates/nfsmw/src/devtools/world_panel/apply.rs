//! Serving what the World panel asks for.
use super::Ask;
use crate::app::Host;
use crate::devtools::shot::Shot;
use crate::extra_options::Action;

/// Do what was asked, and leave what came of it as the panel's message.
pub(in crate::devtools) fn run(ctx: &egui::Context, asks: Vec<Ask>, host: &mut Host, shot: &Shot) {
    for ask in asks {
        let said = match ask {
            Ask::Option(action) => option(host, action),
            Ask::Command(line) => command(host, &line),
            Ask::CopyShot => {
                ctx.copy_text(shot.line());
                "Copied.".to_owned()
            }
        };
        if let Some(state) = host.scene.extra_options() {
            state.message = Some(said);
        }
    }
}

/// One of the extra options, and what came of it.
pub(in crate::devtools) fn option(host: &mut Host, action: Action) -> String {
    let Some(renderer) = host.renderer.as_mut() else { return "The renderer is not ready.".to_owned() };
    match host.scene.apply_extra_option(renderer.as_mut(), action) {
        Ok(()) => "Done.".to_owned(),
        Err(error) => format!("{error:#}"),
    }
}

/// One console line of the scene, and its answer.
fn command(host: &mut Host, line: &str) -> String {
    let Some(renderer) = host.renderer.as_mut() else { return "The renderer is not ready.".to_owned() };
    let mut words = line.split_whitespace();
    let name = words.next().unwrap_or_default();
    let args: Vec<&str> = words.collect();
    match host.scene.command(renderer.as_mut(), name, &args) {
        Some(Ok(said) | Err(said)) => said,
        None => format!("{name} does not work here."),
    }
}
