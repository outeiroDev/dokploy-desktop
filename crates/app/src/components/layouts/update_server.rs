//! ≈ `components/layouts/update-server.tsx`: aviso "Update Available" no pé do menú, que
//! abre o diálogo `UpdateServer` co `updateData` da sesión.

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::color;

/// `<div className="border-t pt-4"><Button variant="outline" className="w-full">`
pub fn button(collapsed: bool) -> impl IntoElement {
    div().border_t_1().border_color(color::border()).pt_4().child(
        Button::new("update-available")
            .variant(Variant::Outline)
            .size(if collapsed { Size::IconXs } else { Size::Default })
            .full_width()
            .on_click(|_, window, cx| {
                let update = crate::utils::session::session(cx).read(cx).update.clone();
                crate::components::dashboard::settings::web_server::update_server::open(Some(update), window, cx);
            })
            .child(icon(Lucide::Download))
            .when(!collapsed, |el| {
                el.child(div().font_weight(FontWeight::MEDIUM).child("Update Available"))
                    // Punto verde con `animate-ping`.
                    .child(
                        div()
                            .absolute()
                            .right_2()
                            .size_2()
                            .child(
                                div()
                                    .absolute()
                                    .size_full()
                                    .rounded_full()
                                    .bg(color::alpha(color::emerald_400(), 0.75)),
                            )
                            .child(div().relative().size_2().rounded_full().bg(color::emerald_500())),
                    )
            }),
    )
}
