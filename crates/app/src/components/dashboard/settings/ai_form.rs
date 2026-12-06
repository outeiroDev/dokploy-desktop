//! ≈ `components/dashboard/settings/ai-form.tsx`: tarxeta "AI Settings" coa lista de
//! configuracións de IA, "Custom Presets" (só owner/admin) e "Add AI".

use std::rc::Rc;

use dokploy_api::routers::ai::{self, AiSettings};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{handle_ai, handle_ai_providers};
use crate::components::dashboard::settings::servers::ui::{self, fetch};
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{self, Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::utils::{Callback, session};

pub struct AiForm {
    /// `None` mentres `ai.getAll` está pendente.
    configs: Option<Vec<AiSettings>>,
    removing: bool,
    _session: Subscription,
}

impl AiForm {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            configs: None,
            removing: false,
            _session: cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
        };
        this.refetch(cx);
        this
    }

    fn refetch(&mut self, cx: &mut Context<Self>) {
        fetch(cx, |c| async move { ai::get_all(&c).await }, |this: &mut Self, r, _| {
            this.configs = Some(r.unwrap_or_default());
        });
    }

    /// `utils.ai.getAll.invalidate()`
    fn on_saved(cx: &mut Context<Self>) -> Callback {
        let weak = cx.entity().downgrade();
        Rc::new(move |_, cx| {
            weak.update(cx, |this, cx| this.refetch(cx)).ok();
        })
    }

    fn remove(&mut self, ai_id: String, cx: &mut Context<Self>) {
        self.removing = true;
        fetch(cx, move |c| async move { ai::delete(&c, &ai_id).await }, |this: &mut Self, r, cx| {
            this.removing = false;
            match r {
                Ok(()) => {
                    sonner::success("AI deleted successfully", None, cx);
                    this.refetch(cx);
                }
                Err(_) => {
                    sonner::error("Error deleting AI", cx);
                }
            }
        });
        cx.notify();
    }

    /// `<HandleAi />` sen `aiId`: "Add AI".
    fn add_button(id: &'static str, cx: &mut Context<Self>) -> Button {
        let on_saved = Self::on_saved(cx);
        Button::new(id)
            .on_click(move |_, window, cx| handle_ai::open(None, on_saved.clone(), window, cx))
            .child(icon(Lucide::Plus))
            .child("Add AI")
    }

    fn config_row(&self, index: usize, config: &AiSettings, can_update: bool, can_delete: bool, cx: &mut Context<Self>) -> Div {
        let on_saved = Self::on_saved(cx);
        let edit_id = config.ai_id.clone();
        let delete_id = config.ai_id.clone();
        let this = cx.entity().downgrade();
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
                    .p(px(14.))
                    .rounded(radius::lg())
                    .bg(color::background())
                    .border_1()
                    .border_color(color::border())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(config.name.clone()))
                            .child(card::description(config.model.clone())),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .when(can_update, |el| {
                                el.child(
                                    Button::new(("edit-ai", index))
                                        .variant(Variant::Ghost)
                                        .size(Size::Icon)
                                        .on_click(move |_, window, cx| {
                                            handle_ai::open(Some(edit_id.clone()), on_saved.clone(), window, cx)
                                        })
                                        .child(icon(Lucide::SquarePen).size_3p5().text_color(color::primary())),
                                )
                            })
                            .when(can_delete, |el| {
                                el.child(
                                    Button::new(("delete-ai", index))
                                        .variant(Variant::Ghost)
                                        .size(Size::Icon)
                                        .loading(self.removing)
                                        .on_click(move |_, window, cx| {
                                            let (this, id) = (this.clone(), delete_id.clone());
                                            dialog_action::confirm_destructive(
                                                window,
                                                cx,
                                                "Delete AI",
                                                "Are you sure you want to delete this AI?",
                                                move |_, cx| {
                                                    let id = id.clone();
                                                    this.update(cx, |this, cx| this.remove(id, cx)).ok();
                                                },
                                            );
                                        })
                                        .when(!self.removing, |b| b.child(icon::trash_2().text_color(color::primary()))),
                                )
                            }),
                    ),
            )
    }
}

impl Render for AiForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (permissions, role) = {
            let s = session::session(cx).read(cx);
            (s.permissions.clone(), s.auth.as_ref().map(|a| a.role.clone()).unwrap_or_default())
        };
        let can_create = permissions.can("ai", "create");
        let can_update = permissions.can("ai", "update");
        let can_delete = permissions.can("ai", "delete");
        let is_org_admin = role == "owner" || role == "admin";
        let has_configs = self.configs.as_ref().is_some_and(|c| !c.is_empty());
        let min_h = window.viewport_size().height * 0.25;

        let content = match self.configs.clone() {
            None => div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .min_h(min_h)
                .text_sm()
                .text_color(color::muted_foreground())
                .child("Loading...")
                .child(ui::spinner("ai-loading")),
            Some(configs) if configs.is_empty() => div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .min_h(min_h)
                .child(icon(Lucide::Bot).size_8().text_color(color::muted_foreground()))
                .child(
                    div()
                        .text_base()
                        .text_center()
                        .text_color(color::muted_foreground())
                        .child("You don't have any AI configurations"),
                )
                .when(can_create, |el| el.child(Self::add_button("add-ai-empty", cx))),
            Some(configs) => div().flex().flex_col().gap_4().rounded(radius::lg()).min_h(min_h).children(
                configs
                    .iter()
                    .enumerate()
                    .map(|(i, c)| self.config_row(i, c, can_update, can_delete, cx)),
            ),
        };

        let actions = div()
            .flex()
            .gap_2()
            .when(is_org_admin, |el| {
                el.child(
                    Button::new("custom-ai-presets")
                        .variant(Variant::Outline)
                        .on_click(|_, window, cx| handle_ai_providers::open(window, cx))
                        .child(icon(Lucide::Server))
                        .child("Custom Presets"),
                )
            })
            .when(can_create && has_configs, |el| el.child(Self::add_button("add-ai", cx)));

        div().w_full().child(
            card::card()
                .h_full()
                .bg(color::sidebar())
                .p_2p5()
                .w_full()
                .max_w(px(1024.))
                .mx_auto()
                .child(
                    card::inner()
                        .child(
                            div()
                                .flex()
                                .justify_between()
                                .gap_2()
                                .p_6()
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .gap_1p5()
                                        .child(card::icon_title(Lucide::Bot, "AI Settings"))
                                        .child(card::description("Manage your AI configurations")),
                                )
                                .child(actions),
                        )
                        .child(div().px_6().py_8().border_t_1().border_color(color::border()).child(content)),
                ),
        )
    }
}
