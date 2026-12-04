//! Mesma firma que usaba este porte; delega no `AlertBlock` común.

use gpui_kit::*;

pub use crate::components::shared::alert_block::AlertType;

pub fn alert_block(kind: AlertType, text: impl Into<SharedString>) -> Div {
    crate::components::shared::alert_block::alert_block(kind, text.into())
}
