//! ≈ `components/dashboard/settings/destination/show-destinations.tsx`: lista dos destinos
//! S3 con editar/borrar e "Add Destination".

use std::rc::Rc;

use chrono::{DateTime, Local};
use dokploy_api::routers::destination;
use dokploy_api::schema::destination::Destination;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::handle_destinations;
use crate::components::dashboard::application::advanced::form;
use crate::components::shared::dialog_action;
use crate::components::ui::button::Button;
use crate::components::ui::card;
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::{Callback, api, session};

/// `new Date(createdAt).toLocaleDateString()` (en-US, hora local).
pub fn locale_date(created_at: &str) -> String {
    DateTime::parse_from_rfc3339(created_at)
        .map(|d| d.with_timezone(&Local).format("%-m/%-d/%Y").to_string())
        .unwrap_or_else(|_| created_at.to_string())
}

pub struct ShowDestinations {
    /// `None` mentres carga (`isPending`).
    destinations: Option<Vec<Destination>>,
    removing: bool,
    _load: Option<Task<()>>,
    _session: Subscription,
}

impl ShowDestinations {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let session = session::session(cx);
        let mut this = Self {
            destinations: None,
            removing: false,
            _load: None,
            _session: cx.observe(&session, |_, _, cx| cx.notify()),
        };
        this.reload(cx);
        this
    }

    /// `refetch()` / `utils.destination.all.invalidate()`
    fn reload(&mut self, cx: &mut Context<Self>) {
        let request = api::call(cx, |c| async move { destination::all(&c).await });
        self._load = Some(cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.destinations = Some(result.unwrap_or_default());
                cx.notify();
            })
            .ok();
        }));
    }

    fn on_saved(&self, cx: &Context<Self>) -> Callback {
        let this = cx.entity().downgrade();
        Rc::new(move |_, cx| {
            this.update(cx, |this, cx| this.reload(cx)).ok();
        })
    }

    fn remove(&mut self, destination_id: String, cx: &mut Context<Self>) {
        self.removing = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { destination::remove(&c, &destination_id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.removing = false;
                match result {
                    Ok(()) => {
                        sonner::success("Destination deleted successfully", None, cx);
                        this.reload(cx);
                    }
                    Err(_) => {
                        sonner::error("Error deleting destination", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `<HandleDestinations />`: botón "Add Destination".
    fn add_button(&self, id: &'static str, cx: &Context<Self>) -> Button {
        let on_saved = self.on_saved(cx);
        Button::new(id)
            .on_click(move |_, window, cx| handle_destinations::open(None, on_saved.clone(), window, cx))
            .child(icon(Lucide::Plus))
            .child("Add Destination")
    }

    fn row(&self, ix: usize, d: &Destination, can_delete: bool, cx: &Context<Self>) -> Div {
        let edit = {
            let (id, on_saved) = (d.destination_id.clone(), self.on_saved(cx));
            form::edit_button(("destination-edit", ix))
                .on_click(move |_, window, cx| handle_destinations::open(Some(id.clone()), on_saved.clone(), window, cx))
        };
        let delete = can_delete.then(|| {
            let (this, id) = (cx.entity().downgrade(), d.destination_id.clone());
            let description = if d.encryption_key.is_none() {
                "Are you sure you want to delete this destination?"
            } else {
                "This destination has an encryption key. Deleting it removes the only copy of the key stored in Dokploy, and encrypted backups cannot be restored without it. Make sure the key is stored elsewhere."
            };
            form::delete_button(("destination-delete", ix))
                .loading(self.removing)
                .on_click(move |_, window, cx| {
                    let (this, id) = (this.clone(), id.clone());
                    dialog_action::confirm(window, cx, "Delete Destination", description, move |_, cx| {
                        this.update(cx, |this, cx| this.remove(id.clone(), cx)).ok();
                    });
                })
        });

        // `flex items-center justify-between bg-sidebar p-1 w-full rounded-lg`
        div().flex().items_center().justify_between().w_full().p_1().rounded(radius::lg()).bg(color::sidebar()).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .p_3p5()
                .rounded(radius::lg())
                .bg(color::background())
                .border_1()
                .border_color(color::border())
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_1()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1p5()
                                .text_sm()
                                .child(format!("{}. {}", ix + 1, d.name))
                                .when(d.encryption_enabled, |el| {
                                    el.child(icon(Lucide::Lock).size_3p5().text_color(color::muted_foreground()))
                                }),
                        )
                        .child(
                            div()
                                .text_xs()
                                .text_color(color::muted_foreground())
                                .child(format!("Created at: {}", locale_date(&d.created_at))),
                        ),
                )
                .child(div().flex().flex_row().gap_1().child(edit).children(delete)),
        )
    }
}

impl Render for ShowDestinations {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let min_h = window.viewport_size().height * 0.25;
        let permissions = session::session(cx).read(cx).permissions.clone();
        let (can_create, can_delete) =
            (permissions.can("destination", "create"), permissions.can("destination", "delete"));

        let body = match &self.destinations {
            None => div()
                .flex()
                .flex_row()
                .gap_2()
                .items_center()
                .justify_center()
                .min_h(min_h)
                .text_sm()
                .text_color(color::muted_foreground())
                .child("Loading...")
                .child(form::spinner(px(16.))),
            Some(list) if list.is_empty() => div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .min_h(min_h)
                .child(icon(Lucide::FolderUp).size_8().text_color(color::muted_foreground()))
                .child(
                    div()
                        .text_base()
                        .text_color(color::muted_foreground())
                        .child("To create a backup it is required to set at least 1 provider."),
                )
                .when(can_create, |el| el.child(self.add_button("add-destination-empty", cx))),
            Some(list) => div()
                .flex()
                .flex_col()
                .gap_4()
                .min_h(min_h)
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .children(list.iter().enumerate().map(|(ix, d)| self.row(ix, d, can_delete, cx))),
                )
                .when(can_create, |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_row()
                            .flex_wrap()
                            .gap_2()
                            .w_full()
                            .justify_end()
                            .child(self.add_button("add-destination", cx)),
                    )
                }),
        };

        // `<Card className="h-full bg-sidebar p-1.5 sm:p-2.5 rounded-xl max-w-5xl mx-auto">`
        div().w_full().child(
            card::sidebar_card().max_w(px(1024.)).mx_auto().child(
                card::inner()
                    .child(
                        card::card_header()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_2()
                                    .items_center()
                                    .text_xl()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(icon(Lucide::Database).size_6().text_color(color::muted_foreground()))
                                    .child("S3 Destinations"),
                            )
                            .child(card::description(
                                "Add your providers like AWS S3, Cloudflare R2, Wasabi, DigitalOcean Spaces etc.",
                            )),
                    )
                    // `CardContent`: `px-3 sm:px-6 space-y-2 py-8 border-t`
                    .child(div().px_6().py_8().border_t_1().border_color(color::border()).child(body)),
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::locale_date;

    #[test]
    fn invalid_dates_are_shown_as_is() {
        assert_eq!(locale_date("nope"), "nope");
        assert!(locale_date("2026-12-05T10:00:00.000Z").ends_with("/2026"));
    }
}
