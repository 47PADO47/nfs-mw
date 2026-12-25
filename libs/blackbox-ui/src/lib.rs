//! The themeable UI component model of the EA Black Box rewrite. Engine-generic: no rendering, no
//! game data, no game names. A host builds a tree of [`Component`]s, lays it out in FEng units
//! (640 x 480, origin centre), builds a [`DrawList`] and draws it. Which component fills each
//! overridable slot ([`SlotId`]) is chosen by the [`Themes`] registry, which falls back to the Original theme.
//!
//! Model and decisions: `libs/blackbox-ui/README.md`. Design decision: `docs/decisions/0008-ui-themes.md`.
//!
//! ```
//! use blackbox_ui::{
//!     BuildCx, Component, DrawList, LayoutCx, NodeKind, Rect, Skin, SlotId, Theme, ThemeId, Themes, UiNode,
//! };
//!
//! struct Panel;
//! impl Component for Panel {
//!     fn layout(&mut self, _cx: &LayoutCx<'_>, _bounds: Rect) {}
//!     fn build(&self, out: &mut DrawList) {
//!         out.push(UiNode { kind: NodeKind::Group, colour: [255, 255, 255, 255], visible: true, ..UiNode::default() });
//!     }
//! }
//!
//! struct Original;
//! impl Theme for Original {
//!     fn id(&self) -> ThemeId { ThemeId::Original }
//!     fn element(&self, _slot: SlotId, _cx: &BuildCx<'_>) -> Option<Box<dyn Component>> {
//!         Some(Box::new(Panel))
//!     }
//! }
//!
//! let themes = Themes::new(Box::new(Original)).expect("Original is the floor");
//! let skin = Skin::new();
//! let component = themes.resolve(SlotId::new(1), &BuildCx::new(&skin));
//! let mut out = DrawList::new();
//! component.build(&mut out);
//! assert_eq!(out.len(), 1);
//! ```

mod component;
mod components;
mod context;
mod draw;
mod geom;
mod input;
pub mod menu;
pub mod notify;
mod skin;
mod slot;
mod theme;
mod themes;
mod tokens;
mod tree;

pub use component::{Component, Empty};
pub use components::{
    Chevron, Choice, ChoiceStyle, Clip, DEFAULT_Z, Facing, Gauge, Image, LineCap, LineJoin, LinearProgress, Outline,
    Panel, PillBar, PillStyle, Polyline, Polylines, Ring, Rounded, Row, Slant, Stack, StackAxis, Switch, Table, Text,
    Trapezoid, bounce, justify,
};
pub use context::{BuildCx, EventCx, LayoutCx};
pub use draw::DrawList;
pub use geom::{Leaning, Rect};
pub use input::{InputEvent, PadButton, PointerKind};
pub use notify::NotifyQueue;
pub use skin::Skin;
pub use slot::SlotId;
pub use theme::{Theme, ThemeId};
pub use themes::{ThemeError, Themes};
pub use tokens::{ResolvedRoles, Roles, Tokens, keys as token_keys};
pub use tree::{NodeKind, UiNode, UiTree};
