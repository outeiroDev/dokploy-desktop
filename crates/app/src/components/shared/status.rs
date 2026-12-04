//! ≈ `components/shared/status-tooltip.tsx`: etiqueta de estado dun servizo.

use dokploy_api::schema::Status;
use gpui_kit::component::tag::Tag;
use gpui_kit::component::Sizable as _;
use gpui_kit::*;

#[allow(dead_code)] // a páxina de ambiente xa usa `status_tooltip`
pub fn status_tag(status: Status) -> Tag {
    let (tag, label) = match status {
        Status::Done => (Tag::success(), "done"),
        Status::Running => (Tag::info(), "running"),
        Status::Error => (Tag::danger(), "error"),
        Status::Idle => (Tag::secondary(), "idle"),
        Status::Unknown => (Tag::secondary(), "—"),
    };
    tag.small().outline().child(label)
}
