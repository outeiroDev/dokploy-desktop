//! ≈ `components/dashboard/settings/notifications/show-notifications.tsx` (`ShowNotifications`):
//! a lista de provedores con editar e borrar, e "Add Notification".

use std::rc::Rc;

use dokploy_api::routers::notification;
use dokploy_api::schema::notification::Notification;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::handle_notifications::{self, provider};
use crate::components::icons::notification_icons::notification_icon;
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon, trash_2};
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::utils::{Callback, api, session};

pub struct ShowNotifications {
    /// `api.notification.all` (`None` = cargando).
    notifications: Option<Vec<Notification>>,
    /// `isRemoving`
    removing: bool,
    _subs: Vec<Subscription>,
}

impl ShowNotifications {
    pub fn new(_: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            notifications: None,
            removing: false,
            _subs: vec![cx.observe(&session::session(cx), |_, _, cx| cx.notify())],
        };
        this.reload(cx);
        this
    }

    /// `utils.notification.all.invalidate()`
    fn reload(&mut self, cx: &mut Context<Self>) {
        let request = api::call(cx, |c| async move { notification::all(&c).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.notifications = Some(result.unwrap_or_else(|err| {
                    eprintln!("dokploy-desk: {err:#}");
                    Vec::new()
                }));
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn on_saved(&self, cx: &Context<Self>) -> Callback {
        let this = cx.entity().downgrade();
        Rc::new(move |_, cx| {
            this.update(cx, |this, cx| this.reload(cx)).ok();
        })
    }

    fn remove(&mut self, notification_id: String, cx: &mut Context<Self>) {
        self.removing = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { notification::remove(&c, &notification_id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.removing = false;
                match result {
                    Ok(()) => {
                        sonner::success("Notification deleted successfully", None, cx);
                        this.reload(cx);
                    }
                    Err(_) => {
                        sonner::error("Error deleting notification", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `<HandleNotifications />`: "Add Notification".
    fn add_button(&self, cx: &Context<Self>) -> Button {
        let on_saved = self.on_saved(cx);
        Button::new("add-notification")
            .on_click(move |_, window, cx| handle_notifications::open(None, on_saved.clone(), window, cx))
            .child(icon(Lucide::Plus))
            .child("Add Notification")
    }

    fn render_item(&self, ix: usize, n: &Notification, can_delete: bool, cx: &Context<Self>) -> Div {
        let on_saved = self.on_saved(cx);
        let (edit_id, delete_id) = (n.notification_id.clone(), n.notification_id.clone());
        let this = cx.entity().downgrade();
        let glyph = provider(n.notification_type)
            .list_icon_size
            .map(|size| notification_icon(n.notification_type, px(size)));
        div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .p_1()
            .rounded(radius::lg())
            .bg(color::sidebar())
            .child(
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
                            .flex_row()
                            .items_center()
                            .gap_4()
                            .text_sm()
                            .children(glyph.map(|g| div().flex().items_center().justify_center().child(g)))
                            .child(n.name.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_1()
                            .child(
                                Button::new(("edit-notification", ix))
                                    .variant(Variant::Ghost)
                                    .size(Size::Icon)
                                    .on_click(move |_, window, cx| {
                                        handle_notifications::open(Some(edit_id.clone()), on_saved.clone(), window, cx)
                                    })
                                    .child(icon(Lucide::SquarePen).size_3p5().text_color(color::primary())),
                            )
                            .when(can_delete, |el| {
                                el.child(
                                    Button::new(("delete-notification", ix))
                                        .variant(Variant::Ghost)
                                        .size(Size::Icon)
                                        .loading(self.removing)
                                        .on_click(move |_, window, cx| {
                                            let (this, id) = (this.clone(), delete_id.clone());
                                            dialog_action::confirm(
                                                window,
                                                cx,
                                                "Delete Notification",
                                                "Are you sure you want to delete this notification?",
                                                move |_, cx| {
                                                    this.update(cx, |this, cx| this.remove(id.clone(), cx)).ok();
                                                },
                                            );
                                        })
                                        .when(!self.removing, |b| b.child(trash_2().text_color(color::primary()))),
                                )
                            }),
                    ),
            )
    }
}

impl Render for ShowNotifications {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let permissions = session::session(cx).read(cx).permissions.clone();
        let (can_create, can_delete) = (
            permissions.can("notification", "create"),
            permissions.can("notification", "delete"),
        );
        // `min-h-[25vh]`
        let min_h = window.viewport_size().height * 0.25;

        let content = match &self.notifications {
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
                .child(
                    icon(Lucide::LoaderCircle).with_animation(
                        "notifications-loading",
                        Animation::new(std::time::Duration::from_secs(1)).repeat(),
                        |icon, delta| icon.rotate(percentage(delta)),
                    ),
                ),
            Some(list) if list.is_empty() => div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .min_h(min_h)
                .child(icon(Lucide::Bell).size_6())
                .child(
                    div()
                        .text_base()
                        .text_center()
                        .text_color(color::muted_foreground())
                        .child("To send notifications it is required to set at least 1 provider."),
                )
                .when(can_create, |el| el.child(self.add_button(cx))),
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
                        .children(list.iter().enumerate().map(|(ix, n)| self.render_item(ix, n, can_delete, cx))),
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
                            .mr_4()
                            .child(self.add_button(cx)),
                    )
                }),
        };

        div().w_full().child(
            card::sidebar_card().h_full().max_w(px(1024.)).mx_auto().child(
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
                                    .child(icon(Lucide::Bell).size_6().text_color(color::muted_foreground()))
                                    .child("Notifications"),
                            )
                            .child(card::description(
                                "Add your providers to receive notifications, like Discord, Slack, Telegram, Teams, Email, Resend, Lark.",
                            )),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .px_6()
                            .py_8()
                            .border_t_1()
                            .border_color(color::border())
                            .child(content),
                    ),
            ),
        )
    }
}
