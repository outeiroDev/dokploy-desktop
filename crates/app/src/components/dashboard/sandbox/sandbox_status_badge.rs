//! ≈ `components/dashboard/sandbox/sandbox-status-badge.tsx`.

use gpui_kit::*;

use crate::components::ui::badge::{Variant, badge};

/// `running` verde, `creating` amarelo, `killed` neutro, `error` vermello (`capitalize`).
pub fn sandbox_status_badge(status: &str) -> Div {
    let variant = match status {
        "running" => Variant::Green,
        "creating" => Variant::Yellow,
        "error" => Variant::Red,
        _ => Variant::Blank,
    };
    let mut chars = status.chars();
    let label: String = chars
        .next()
        .map(|c| c.to_uppercase().chain(chars).collect())
        .unwrap_or_default();
    badge(variant, label)
}
