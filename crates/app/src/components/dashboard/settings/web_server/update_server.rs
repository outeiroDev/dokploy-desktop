//! ≈ `settings/web-server/update-server.tsx`: diálogo "Web Server Update" (buscar e
//! instalar unha versión nova de Dokploy). Ábreno o botón "Check for updates" do
//! servidor web e o aviso "Update Available" do menú lateral (`updateData`).

use dokploy_api::routers::settings;
use dokploy_api::schema::UpdateData;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::notification::Notification;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::toggle_auto_check_updates::ToggleAutoCheckUpdates;
use super::update_webserver;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::{api, session};

/// `#5B9DFF`
fn blue() -> Rgba {
    rgb(0x5b9dff)
}

/// O disparador sen `updateData`: `<Button variant="secondary" size="sm">` "Check for updates".
pub fn trigger(id: impl Into<ElementId>) -> Button {
    Button::new(id)
        .variant(Variant::Secondary)
        .size(Size::Sm)
        .on_click(|_, window, cx| open(None, window, cx))
        .child(icon(Lucide::Download))
        .child("Check for updates")
}

/// `<UpdateServer updateData>`
pub fn open(update_data: Option<UpdateData>, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| UpdateServer::new(update_data, cx));
    window.open_dialog(cx, move |dialog, _, _| dialog.w(px(512.)).close_button(false).child(view.clone()))
}

pub struct UpdateServer {
    has_checked_update: bool,
    is_update_available: bool,
    latest_version: String,
    /// `getUpdateData.isPending`
    pending: bool,
    /// `settings.getReleaseTag`
    release_tag: Option<String>,
    auto_check: Entity<ToggleAutoCheckUpdates>,
}

impl UpdateServer {
    fn new(update_data: Option<UpdateData>, cx: &mut Context<Self>) -> Self {
        let request = api::call(cx, |c| async move { settings::get_release_tag(&c).await });
        cx.spawn(async move |this, cx| {
            if let Ok(tag) = request.await {
                this.update(cx, |this, cx| {
                    this.release_tag = Some(tag);
                    cx.notify();
                })
                .ok();
            }
        })
        .detach();
        Self {
            has_checked_update: update_data.is_some(),
            is_update_available: update_data.as_ref().is_some_and(|d| d.update_available),
            latest_version: update_data.and_then(|d| d.latest_version).unwrap_or_default(),
            pending: false,
            release_tag: None,
            auto_check: cx.new(|_| ToggleAutoCheckUpdates::default()),
        }
    }

    fn set_pending(&mut self, pending: bool, cx: &mut Context<Self>) {
        self.pending = pending;
        self.auto_check.update(cx, |t, cx| {
            t.disabled = pending;
            cx.notify();
        });
        cx.notify();
    }

    /// `handleCheckUpdates`
    fn check_updates(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.set_pending(true, cx);
        let request = api::call(cx, |c| async move { settings::get_update_data(&c).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.has_checked_update = true;
                match result {
                    Ok(data) => {
                        let version = data.latest_version.unwrap_or_default();
                        this.is_update_available = data.update_available;
                        this.latest_version = version.clone();
                        if data.update_available {
                            sonner::success(version, Some("New version available!".into()), cx);
                        } else {
                            window.push_notification(Notification::info("No updates available"), cx);
                        }
                    }
                    Err(err) => {
                        eprintln!("dokploy-desk: Error checking for updates: {err:#}");
                        this.is_update_available = false;
                        sonner::error("An error occurred while checking for updates, please try again.", cx);
                    }
                }
                this.set_pending(false, cx);
            })
            .ok();
        })
        .detach();
    }
}

impl Render for UpdateServer {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let version = session::session(cx).read(cx).version.clone();
        let tag = self.release_tag.clone().filter(|t| t == "canary" || t == "feature");
        let muted = |el: Div| el.text_color(color::muted_foreground());

        let header = div()
            .flex()
            .items_center()
            .gap_2()
            .mb_8()
            .child(div().mr_auto().text_2xl().font_weight(FontWeight::SEMIBOLD).child("Web Server Update"))
            .when_some(version, |el, v| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .px_3()
                        .py_1()
                        .rounded_full()
                        .bg(color::muted())
                        .child(icon(Lucide::Server).text_color(color::muted_foreground()))
                        .child(muted(div().text_sm()).child(match &tag {
                            Some(t) => format!("{v} ({t})"),
                            None => v,
                        })),
                )
            })
            .child(
                Button::new("update-server-close")
                    .variant(Variant::Ghost)
                    .size(Size::IconXs)
                    .on_click(|_, window, cx| window.close_dialog(cx))
                    .child(icon(Lucide::X)),
            );

        let initial = (!self.has_checked_update).then(|| {
            muted(div().flex().flex_col().gap_4().mb_8())
                .child("Check for new releases and update Dokploy.")
                .child("We recommend checking for updates regularly to ensure you have the latest features and security improvements.")
        });

        let available = (self.is_update_available && !self.latest_version.is_empty()).then(|| {
            let reason = |glyph: Lucide, text: &'static str| {
                div()
                    .flex()
                    .items_start()
                    .gap_2()
                    .child(icon(glyph).size_5().mt_0p5().text_color(blue()))
                    .child(text)
            };
            div()
                .mb_8()
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .w_full()
                        .px_3()
                        .py_2()
                        .mb_4()
                        .rounded(radius::lg())
                        .border_1()
                        .border_color(rgb(0x004f3b))
                        .bg(color::alpha(rgb(0x004f3b).into(), 0.4))
                        .child(icon(Lucide::Download).text_color(color::emerald_400()))
                        .child(div().font_weight(FontWeight::MEDIUM).text_color(color::emerald_400()).child("New version available:"))
                        .child(div().font_weight(FontWeight::SEMIBOLD).text_color(rgb(0x5ee9b5)).child(self.latest_version.clone())),
                )
                .child(
                    muted(div().flex().flex_col().gap_4())
                        .child("A new version of the server software is available. Consider updating if you:")
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_3()
                                .child(reason(Lucide::Sparkles, "Want to access the latest features and improvements"))
                                .child(reason(Lucide::Bug, "Are experiencing issues that may be resolved in the new version")),
                        ),
                )
        });

        let big_status = |circle_bg: Hsla, glyph: AnyElement, title: &'static str, text: &'static str| {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_6()
                .mb_8()
                .child(div().p_4().rounded_full().bg(circle_bg).child(glyph))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_2()
                        .child(div().text_lg().font_weight(FontWeight::MEDIUM).child(title))
                        .child(muted(div().text_center()).child(text)),
                )
        };
        let up_to_date = (self.has_checked_update && !self.is_update_available && !self.pending).then(|| {
            big_status(
                color::alpha(color::emerald_400(), 0.4),
                icon(Lucide::Sparkles).size_8().text_color(color::emerald_400()).into_any_element(),
                "You are using the latest version",
                "Your server is up to date with all the latest features and security improvements.",
            )
        });
        let checking = (self.has_checked_update && self.pending).then(|| {
            big_status(
                color::alpha(blue().into(), 0.4),
                crate::components::dashboard::application::advanced::form::spinner(px(32.)).into_any_element(),
                "Checking for updates...",
                "Please wait while we pull the latest version information from Docker Hub.",
            )
        });

        let release_notes = self.is_update_available.then(|| {
            div()
                .flex()
                .gap_2()
                .p_4()
                .mb_8()
                .rounded(radius::lg())
                .bg(rgb(0x16254d))
                .child(icon(Lucide::Info).size_5().flex_shrink_0().text_color(blue()))
                .child(
                    div()
                        .flex()
                        .flex_wrap()
                        .gap_1()
                        .text_color(blue())
                        .child("We recommend reviewing the")
                        .child(
                            div()
                                .id("release-notes")
                                .text_color(white())
                                .underline()
                                .cursor_pointer()
                                .on_click(|_, _, cx| cx.open_url("https://github.com/Dokploy/dokploy/releases"))
                                .child("release notes"),
                        )
                        .child("for any breaking changes before updating."),
                )
        });

        let action = if self.is_update_available {
            update_webserver::button("update-webserver", false).into_any_element()
        } else {
            Button::new("check-updates")
                .variant(Variant::Secondary)
                .disabled(self.pending)
                .on_click(cx.listener(|this, _, window, cx| this.check_updates(window, cx)))
                .child(if self.pending {
                    crate::components::dashboard::application::advanced::form::spinner(px(16.)).into_any_element()
                } else {
                    icon(Lucide::RefreshCcw).into_any_element()
                })
                .child(if self.pending { "Checking for updates" } else { "Check for updates" })
                .into_any_element()
        };

        div()
            .flex()
            .flex_col()
            .child(header)
            .children(initial)
            .children(available)
            .children(up_to_date)
            .children(checking)
            .children(release_notes)
            .child(div().flex().items_center().justify_between().pt_2().child(self.auto_check.clone()))
            .child(
                div().flex().items_center().justify_end().mt_4().child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            Button::new("update-server-cancel")
                                .variant(Variant::Outline)
                                .on_click(|_, window, cx| window.close_dialog(cx))
                                .child("Cancel"),
                        )
                        .child(action),
                ),
            )
    }
}
