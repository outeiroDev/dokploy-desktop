//! ≈ `components/dashboard/shared/rebuild-database.tsx`: "Danger Zone" para deixar a base de
//! datos no estado inicial (`<db>.rebuild`).

use dokploy_api::schema::ServiceKind;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::button::ButtonVariant;
use gpui_kit::*;

use super::database::{self, DatabaseStore};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::color;
use crate::utils::api;

pub struct RebuildDatabase {
    kind: ServiceKind,
    id: String,
    pending: bool,
}

impl RebuildDatabase {
    pub fn new(kind: ServiceKind, id: &str) -> Self {
        Self {
            kind,
            id: id.to_string(),
            pending: false,
        }
    }

    fn rebuild(&mut self, cx: &mut Context<Self>) {
        let (kind, id) = (self.kind, self.id.clone());
        self.pending = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { database::rebuild(&c, kind, &id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Database rebuilt successfully", None, cx);
                        // `utils.invalidate()`
                        DatabaseStore::get(this.kind, &this.id, cx).update(cx, |s, cx| s.reload(cx));
                    }
                    Err(err) => {
                        eprintln!("dokploy-desk: {err:#}");
                        sonner::error("Error rebuilding database", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let this = cx.entity().downgrade();
        window.open_alert_dialog(cx, move |alert, _, _| {
            let this = this.clone();
            alert
                .confirm()
                .title(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(icon(Lucide::TriangleAlert).size_5().text_color(color::destructive()))
                        .child("Are you absolutely sure?"),
                )
                .description(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .text_sm()
                        .text_color(color::muted_foreground())
                        .child("This action will:")
                        .child(
                            div().flex().flex_col().gap_1().children(
                                [
                                    "Stop the current database service",
                                    "Delete all existing data and volumes",
                                    "Reset to the default configuration",
                                    "Restart the service with a clean state",
                                ]
                                .map(|l| div().child(format!("• {l}"))),
                            ),
                        )
                        .child(
                            div()
                                .mt_4()
                                .font_weight(FontWeight::MEDIUM)
                                .text_color(color::destructive())
                                .child("This action cannot be undone."),
                        ),
                )
                .ok_text("Yes, rebuild database")
                .ok_variant(ButtonVariant::Danger)
                .cancel_text("Cancel")
                .on_ok(move |_, _, cx| {
                    this.update(cx, |this, cx| this.rebuild(cx)).ok();
                    true
                })
        });
    }
}

impl Render for RebuildDatabase {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        card::card()
            .bg(color::background())
            .border_color(color::alpha(color::destructive(), 0.5))
            .child(
                card::card_header().child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .text_xl()
                        .font_weight(FontWeight::MEDIUM)
                        .child(icon(Lucide::TriangleAlert).size_5().text_color(color::destructive()))
                        .child("Danger Zone"),
                ),
            )
            .child(
                card::card_content().child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_2()
                                .child(div().text_base().font_weight(FontWeight::SEMIBOLD).child("Rebuild Database"))
                                .child(card::description(
                                    "This action will completely reset your database to its initial state. All data, tables, and configurations will be removed.",
                                )),
                        )
                        .child(
                            Button::new("rebuild-database")
                                .variant(Variant::Outline)
                                .full_width()
                                .loading(self.pending)
                                .border_color(color::alpha(color::destructive(), 0.5))
                                .text_color(color::destructive())
                                .on_click(cx.listener(|this, _, window, cx| this.confirm(window, cx)))
                                .child(icon(Lucide::Database).mr_2())
                                .child("Rebuild Database"),
                        ),
                ),
            )
    }
}
