//! ≈ `apps/dokploy/src/components/dashboard/docker`: as pestanas de `/dashboard/docker`.

pub mod disk_usage;
pub mod events;
pub mod health;
pub mod images;
pub mod logs;
pub mod show;
pub mod terminal;
pub mod volumes;

use gpui_kit::*;

use crate::globals::color;

/// Celas habituais das táboas de Docker.
pub mod cell {
    use super::*;

    /// Texto truncado cun ancho máximo (`max-w-[...] truncate`).
    pub fn truncate(text: impl Into<SharedString>) -> Div {
        div().min_w_0().truncate().child(text.into())
    }

    /// `text-muted-foreground`
    pub fn muted(text: impl Into<SharedString>) -> Div {
        div().min_w_0().truncate().text_color(color::muted_foreground()).child(text.into())
    }

    /// `font-mono text-xs text-muted-foreground`
    pub fn mono(text: impl Into<SharedString>, cx: &App) -> Div {
        use gpui_kit::component::ActiveTheme as _;
        div()
            .min_w_0()
            .truncate()
            .font_family(cx.theme().mono_font_family.clone())
            .text_xs()
            .text_color(color::muted_foreground())
            .child(text.into())
    }

    /// `text-xs text-muted-foreground`
    pub fn small(text: impl Into<SharedString>) -> Div {
        div().min_w_0().truncate().text_xs().text_color(color::muted_foreground()).child(text.into())
    }
}
pub mod ui;
