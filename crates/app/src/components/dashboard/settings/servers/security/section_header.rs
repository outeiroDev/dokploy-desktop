//! ≈ `security/section-header.tsx`: `SectionHeader`, `LoadingState` e `ErrorState`.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::settings::servers::ui::spin;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};

/// `SectionHeader`: título, descrición e botón "Refresh".
pub fn section_header(
    id: &'static str,
    title: &'static str,
    description: impl Into<SharedString>,
    refreshing: bool,
    on_refresh: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    div()
        .flex()
        .items_start()
        .justify_between()
        .gap_4()
        .py_2()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_1()
                .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(title))
                .child(div().text_sm().text_color(color::muted_foreground()).child(description.into())),
        )
        .child(
            Button::new(id)
                .variant(Variant::Outline)
                .size(Size::Sm)
                .loading(refreshing)
                .on_click(on_refresh)
                .when(!refreshing, |b| b.child(icon(Lucide::RefreshCw)))
                .child("Refresh"),
        )
}

/// `LoadingState`: `min-h-80` centrado co spinner e o texto.
pub fn loading_state(label: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_3()
        .min_h(px(320.))
        .text_sm()
        .text_color(color::muted_foreground())
        .child(spin("loading-state", icon(Lucide::LoaderCircle).size_6()))
        .child(label)
}

/// `ErrorState`: distingue os erros de conexión SSH do resto.
pub fn error_state(
    message: SharedString,
    retrying: bool,
    on_retry: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Div {
    let connection = is_connection_error(&message);
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_4()
        .min_h(px(320.))
        .px_6()
        .child(
            div()
                .flex()
                .items_center()
                .justify_center()
                .size_12()
                .rounded_full()
                .bg(color::alpha(color::destructive(), 0.1))
                .child(icon(Lucide::ServerCrash).size_6().text_color(color::destructive())),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_1()
                .max_w(px(448.))
                .child(div().font_weight(FontWeight::SEMIBOLD).child(if connection {
                    "Couldn't connect to the server"
                } else {
                    "Something went wrong"
                }))
                .child(div().text_sm().text_color(color::muted_foreground()).text_center().child(if connection {
                    "Dokploy could not reach this server over SSH. Check that it is online and reachable, then try again."
                } else {
                    "The server returned an error while reading this information."
                })),
        )
        .child(
            div()
                .max_w(px(448.))
                .px_3()
                .py_1p5()
                .rounded(radius::md())
                .bg(color::muted())
                .font_family("monospace")
                .text_xs()
                .text_color(color::muted_foreground())
                .child(message),
        )
        .child(
            Button::new("error-state-retry")
                .variant(Variant::Outline)
                .loading(retrying)
                .on_click(on_retry)
                .when(!retrying, |b| b.child(icon(Lucide::RefreshCw)))
                .child("Try again"),
        )
}

/// `/ECONNRESET|ECONNREFUSED|ETIMEDOUT|EHOSTUNREACH|timed out|handshake|connect/i`
pub fn is_connection_error(message: &str) -> bool {
    let m = message.to_lowercase();
    ["econnreset", "econnrefused", "etimedout", "ehostunreach", "timed out", "handshake", "connect"]
        .iter()
        .any(|p| m.contains(p))
}

#[cfg(test)]
mod tests {
    use super::is_connection_error;

    #[test]
    fn connection_errors() {
        assert!(is_connection_error("connect ECONNREFUSED 10.0.0.1:22"));
        assert!(!is_connection_error("Permission denied"));
    }
}
