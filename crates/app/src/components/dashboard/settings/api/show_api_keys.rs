//! ≈ `components/dashboard/settings/api/show-api-keys.tsx` (`ShowApiKeys`): as API keys do
//! usuario (sen o segredo, que só se ve ao creala) e o botón de xerar unha nova.

use dokploy_api::routers::user;
use dokploy_api::schema::overview::parse_date;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::add_api_key;
use crate::components::dashboard::settings::shell;
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon, trash_2};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::date::format_distance_to_now;
use crate::utils::{api, session};

pub struct ShowApiKeys {
    deleting: bool,
    _session: Subscription,
}

impl ShowApiKeys {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let session = session::session(cx);
        Self {
            deleting: false,
            _session: cx.observe(&session, |_, _, cx| cx.notify()),
        }
    }

    fn delete(&mut self, api_key_id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.deleting = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { user::delete_api_key(&c, &api_key_id).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.deleting = false;
                match result {
                    Ok(()) => {
                        session::reload(cx);
                        sonner::success("API key deleted successfully", None, cx);
                    }
                    Err(err) => {
                        sonner::error(shell::error_message(&err), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

/// `<Badge variant="secondary|outline" className="flex items-center gap-1"><Icon className="size-3.5" />…`
fn icon_badge(outline: bool, glyph: Lucide, text: impl Into<SharedString>) -> Div {
    let base = div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .gap_1()
        .px_2p5()
        .py_0p5()
        .rounded_full()
        .border_1()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .text_color(color::foreground());
    if outline { base.border_color(color::border()) } else { base.border_color(transparent_black()).bg(color::secondary()) }
        .child(icon(glyph).size_3p5())
        .child(text.into())
}

/// `formatDistanceToNow(date)` sen sufixo.
fn distance(date: &str) -> String {
    parse_date(date)
        .map(format_distance_to_now)
        .unwrap_or_default()
        .trim_end_matches(" ago")
        .trim_start_matches("in ")
        .to_string()
}

impl Render for ShowApiKeys {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let keys = session::session(cx)
            .read(cx)
            .auth
            .as_ref()
            .map(|a| a.user.api_keys.clone())
            .unwrap_or_default();
        let swagger = format!("{}/swagger", api::base_url(cx));

        let header = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_2()
            .justify_between()
            .items_center()
            .p_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xl()
                            .font_weight(FontWeight::MEDIUM)
                            .child(icon(Lucide::Key).size_5())
                            .child("API/CLI Keys"),
                    )
                    .child(crate::components::ui::card::description(
                        "Generate and manage API keys to access the API/CLI",
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .items_end()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(color::muted_foreground())
                            .child("Swagger API:"),
                    )
                    .child(
                        div()
                            .id("swagger-link")
                            .flex()
                            .flex_row()
                            .gap_2()
                            .items_center()
                            .cursor_pointer()
                            .on_click(move |_, _, cx| cx.open_url(&swagger))
                            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child("View"))
                            .child(icon(Lucide::ExternalLink)),
                    ),
            );

        let list = if keys.is_empty() {
            div()
                .flex()
                .flex_col()
                .items_center()
                .gap_3()
                .py_6()
                .child(icon(Lucide::Key).size_8().text_color(color::muted_foreground()))
                .child(div().text_base().text_color(color::muted_foreground()).child("No API keys found"))
        } else {
            div().flex().flex_col().gap_4().children(keys.into_iter().map(|key| {
                let id = key.id.clone();
                let meta = div()
                    .flex()
                    .flex_wrap()
                    .gap_2()
                    .items_center()
                    .text_sm()
                    .text_color(color::muted_foreground())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_1()
                            .child(icon(Lucide::Clock).size_3p5())
                            .child(format!("Created {} ago", distance(&key.created_at))),
                    )
                    .when_some(key.prefix.clone().filter(|p| !p.is_empty()), |el, prefix| {
                        el.child(icon_badge(false, Lucide::Tag, prefix))
                    })
                    .when_some(key.expires_at.clone(), |el, expires| {
                        el.child(icon_badge(true, Lucide::Clock, format!("Expires in {}", distance(&expires))))
                    });
                let this = cx.entity().downgrade();
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .p_4()
                    .border_1()
                    .border_color(color::border())
                    .rounded(radius::lg())
                    .child(
                        div()
                            .flex()
                            .justify_between()
                            .items_start()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(
                                        div()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(key.name.clone().unwrap_or_default()),
                                    )
                                    .child(meta),
                            )
                            .child(
                                Button::new(SharedString::from(format!("delete-key-{}", key.id)))
                                    .variant(Variant::Ghost)
                                    .size(Size::Icon)
                                    .loading(self.deleting)
                                    .on_click(move |_, window, cx| {
                                        let (this, id) = (this.clone(), id.clone());
                                        dialog_action::confirm(
                                            window,
                                            cx,
                                            "Delete API Key",
                                            "Are you sure you want to delete this API key? This action cannot be undone.",
                                            move |window, cx| {
                                                let id = id.clone();
                                                this.update(cx, |this, cx| this.delete(id, window, cx)).ok();
                                            },
                                        );
                                    })
                                    .child(trash_2()),
                            ),
                    )
            }))
        };

        shell::settings_card(
            shell::max_w_5xl(),
            div().flex().flex_col().child(header).child(
                crate::components::ui::card::card_content()
                    .flex()
                    .flex_col()
                    .gap_6()
                    .child(list)
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .pt_4()
                            .border_t_1()
                            .border_color(color::border())
                            .child(
                                Button::new("generate-api-key")
                                    .on_click(|_, window, cx| add_api_key::open(window, cx))
                                    .child("Generate New Key"),
                            ),
                    ),
            ),
        )
    }
}
