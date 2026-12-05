//! ≈ `components/dashboard/settings/cluster/registry/show-registry.tsx`: lista dos
//! rexistros de Docker con editar/borrar e "Add Registry".

use std::rc::Rc;

use dokploy_api::routers::registry;
use dokploy_api::schema::registry::Registry;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::handle_registry;
use crate::components::dashboard::application::advanced::form;
use crate::components::shared::dialog_action;
use crate::components::ui::button::Button;
use crate::components::ui::card;
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::{Callback, api, session};

pub struct ShowRegistry {
    /// `None` mentres carga (`isPending`).
    registries: Option<Vec<Registry>>,
    removing: bool,
    _load: Option<Task<()>>,
    _session: Subscription,
}

impl ShowRegistry {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let session = session::session(cx);
        let mut this = Self {
            registries: None,
            removing: false,
            _load: None,
            _session: cx.observe(&session, |_, _, cx| cx.notify()),
        };
        this.reload(cx);
        this
    }

    /// `refetch()` / `utils.registry.all.invalidate()`
    fn reload(&mut self, cx: &mut Context<Self>) {
        let request = api::call(cx, |c| async move { registry::all(&c).await });
        self._load = Some(cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                // `registry.all` devolve filas sen tipar (as usan outras pantallas así).
                let list = result
                    .unwrap_or_default()
                    .into_iter()
                    .filter_map(|v| serde_json::from_value(v).ok())
                    .collect();
                this.registries = Some(list);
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

    fn remove(&mut self, registry_id: String, cx: &mut Context<Self>) {
        self.removing = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { registry::remove(&c, &registry_id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.removing = false;
                match result {
                    Ok(()) => {
                        sonner::success("Registry configuration deleted successfully", None, cx);
                        this.reload(cx);
                    }
                    Err(_) => {
                        sonner::error("Error deleting registry configuration", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `<HandleRegistry />`: botón "Add Registry".
    fn add_button(&self, id: &'static str, cx: &Context<Self>) -> Button {
        let on_saved = self.on_saved(cx);
        Button::new(id)
            .on_click(move |_, window, cx| handle_registry::open(None, on_saved.clone(), window, cx))
            .child(icon(Lucide::Plus))
            .child("Add Registry")
    }

    fn row(&self, ix: usize, r: &Registry, can_delete: bool, cx: &Context<Self>) -> Div {
        let edit = {
            let (id, on_saved) = (r.registry_id.clone(), self.on_saved(cx));
            form::edit_button(("registry-edit", ix))
                .on_click(move |_, window, cx| handle_registry::open(Some(id.clone()), on_saved.clone(), window, cx))
        };
        let delete = can_delete.then(|| {
            let (this, id) = (cx.entity().downgrade(), r.registry_id.clone());
            form::delete_button(("registry-delete", ix))
                .loading(self.removing)
                .on_click(move |_, window, cx| {
                    let (this, id) = (this.clone(), id.clone());
                    dialog_action::confirm(
                        window,
                        cx,
                        "Delete Registry",
                        "Are you sure you want to delete this registry configuration?",
                        move |_, cx| {
                            this.update(cx, |this, cx| this.remove(id.clone(), cx)).ok();
                        },
                    );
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
                        .gap_2()
                        .child(
                            div()
                                .text_sm()
                                .font_weight(FontWeight::MEDIUM)
                                .child(format!("{}. {}", ix + 1, r.registry_name)),
                        )
                        .when(!r.registry_url.is_empty(), |el| {
                            el.child(div().text_xs().text_color(color::muted_foreground()).child(r.registry_url.clone()))
                        }),
                )
                .child(div().flex().flex_row().gap_1().child(edit).children(delete)),
        )
    }
}

impl Render for ShowRegistry {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let min_h = window.viewport_size().height * 0.25;
        let permissions = session::session(cx).read(cx).permissions.clone();
        let (can_create, can_delete) = (permissions.can("registry", "create"), permissions.can("registry", "delete"));

        let body = match &self.registries {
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
                .child(icon(Lucide::Package).size_8().text_color(color::muted_foreground()))
                .child(
                    div()
                        .text_base()
                        .text_color(color::muted_foreground())
                        .child("You don't have any registry configurations"),
                )
                .when(can_create, |el| el.child(self.add_button("add-registry-empty", cx))),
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
                        .children(list.iter().enumerate().map(|(ix, r)| self.row(ix, r, can_delete, cx))),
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
                            .child(self.add_button("add-registry", cx)),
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
                                    .child(icon(Lucide::Package).size_6().text_color(color::muted_foreground()))
                                    .child("Docker Registry"),
                            )
                            .child(card::description("Manage your Docker Registry configurations")),
                    )
                    // `CardContent`: `px-3 sm:px-6 space-y-2 py-8 border-t`
                    .child(div().px_6().py_8().border_t_1().border_color(color::border()).child(body)),
            ),
        )
    }
}
