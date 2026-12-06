//! ≈ `components/dashboard/settings/tags/handle-tag.tsx`: diálogo para crear ou editar
//! unha etiqueta (nome e cor, con vista previa do `TagBadge`).
//!
//! O `<input type="color">` de Dokploy non ten equivalente en GPUI: a mostra de cor
//! só ensina a cor e esta cámbiase escribindo o hex.

use std::rc::Rc;
use std::sync::LazyLock;

use dokploy_api::routers::tag;
use dokploy_api::schema::Tag;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use regex::Regex;

use crate::components::dashboard::application::form;
use crate::components::dashboard::settings::servers::{OnChange, ui};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::shared::tag_badge::{parse_hex, tag_badge};
use crate::components::ui::button::Button;
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::api;

const DEFAULT_COLOR: &str = "#3b82f6";

static VALID_NAME: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"^[\p{L}\p{N}_-][\p{L}\p{N}\s_.-]*[\p{L}\p{N}_-]$").expect("regex"));

/// `TagSchema.name`: o erro de zod, ou `None` se vale.
pub fn validate_name(name: &str) -> Option<&'static str> {
    if name.is_empty() {
        Some("Tag name is required")
    } else if name.chars().count() > 50 {
        Some("Tag name must be less than 50 characters")
    } else if !VALID_NAME.is_match(name.trim()) {
        Some("Tag name must start and end with a letter, number, hyphen or underscore. Spaces are allowed in between.")
    } else {
        None
    }
}

/// `onCreated`: recibe a etiqueta recén creada (Dokploy só pasa o `tagId`; aquí vai a
/// etiqueta enteira para que o `TagSelector` a poida amosar sen volver pedir `tag.all`).
pub type OnCreated = Rc<dyn Fn(Tag, &mut Window, &mut App)>;

/// Abre o diálogo. `tag_id = None` crea unha etiqueta nova.
pub fn open(tag_id: Option<String>, on_saved: OnChange, window: &mut Window, cx: &mut App) {
    open_with(tag_id, on_saved, None, window, cx);
}

/// Coma `open`, co `onCreated` de Dokploy (só se chama ao crear).
pub fn open_with(tag_id: Option<String>, on_saved: OnChange, on_created: Option<OnCreated>, window: &mut Window, cx: &mut App) {
    let editing = tag_id.is_some();
    let view = cx.new(|cx| HandleTag::new(tag_id, on_saved, on_created, window, cx));
    // Radix enfoca o primeiro campo ao abrir o diálogo.
    let name = view.read(cx).name.clone();
    window.defer(cx, move |window, cx| name.update(cx, |s, cx| s.focus(window, cx)));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(512.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(if editing { "Update Tag" } else { "Create Tag" }),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child(if editing {
                                "Update the tag name and color"
                            } else {
                                "Create a new tag to organize your projects"
                            }),
                    ),
            )
            .child(view.clone())
    });
}

pub struct HandleTag {
    tag_id: Option<String>,
    name: Entity<InputState>,
    color: Entity<InputState>,
    /// Último valor válido do campo de cor (`value.startsWith("#") || value === ""`).
    color_value: String,
    name_error: Option<&'static str>,
    error: Option<SharedString>,
    pending: bool,
    on_saved: OnChange,
    on_created: Option<OnCreated>,
    _subs: Vec<Subscription>,
}

impl HandleTag {
    fn new(
        tag_id: Option<String>,
        on_saved: OnChange,
        on_created: Option<OnCreated>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = form::input_state("e.g., Production, Client, Internal", window, cx);
        let color_input = form::input_state(DEFAULT_COLOR, window, cx);
        form::set_input(&color_input, DEFAULT_COLOR, window, cx);
        let subs = vec![
            cx.subscribe(&name, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }),
            cx.subscribe_in(&color_input, window, |this, state, e: &InputEvent, window, cx| {
                if !matches!(e, InputEvent::Change) {
                    return;
                }
                let value = state.read(cx).value().to_string();
                if value.starts_with('#') || value.is_empty() {
                    this.color_value = value;
                } else {
                    // Rexeita o cambio: volve ao último valor aceptado.
                    let previous = this.color_value.clone();
                    state.update(cx, |s, cx| s.set_value(previous, window, cx));
                }
                cx.notify();
            }),
        ];

        if let Some(id) = tag_id.clone() {
            let request = api::call(cx, move |c| async move { tag::one(&c, &id).await });
            cx.spawn_in(window, async move |this, cx| {
                if let Ok(t) = request.await {
                    this.update_in(cx, |this, window, cx| {
                        let color = t.color.clone().unwrap_or_else(|| DEFAULT_COLOR.into());
                        form::set_input(&this.name, t.name.clone(), window, cx);
                        form::set_input(&this.color, color.clone(), window, cx);
                        this.color_value = color;
                        cx.notify();
                    })
                    .ok();
                }
            })
            .detach();
        }

        Self {
            tag_id,
            name,
            color: color_input,
            color_value: DEFAULT_COLOR.into(),
            name_error: None,
            error: None,
            pending: false,
            on_saved,
            on_created,
            _subs: subs,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let raw_name = self.name.read(cx).value().to_string();
        self.name_error = validate_name(&raw_name);
        if self.name_error.is_some() {
            cx.notify();
            return;
        }
        let name = raw_name.trim().to_string();
        let color = Some(self.color_value.clone()).filter(|c| !c.is_empty());
        self.pending = true;
        self.error = None;
        let id = self.tag_id.clone();
        let editing = id.is_some();
        let request = api::call(cx, move |c| async move {
            match id {
                Some(id) => tag::update(&c, &id, &name, color.as_deref()).await.map(|()| None),
                None => tag::create(&c, &name, color.as_deref()).await.map(Some),
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(created) => {
                        if let (Some(t), Some(on_created)) = (created, this.on_created.clone()) {
                            on_created(t, window, cx);
                        }
                        sonner::success(if editing { "Tag Updated" } else { "Tag Created" }, None, cx);
                        (this.on_saved)(window, cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        this.error = Some(ui::message(&err));
                        sonner::error(if editing { "Error updating tag" } else { "Error creating tag" }, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }
}

impl Render for HandleTag {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let swatch = parse_hex(if self.color_value.is_empty() { DEFAULT_COLOR } else { &self.color_value })
            .unwrap_or_else(color::primary);
        let preview_name = Some(self.name.read(cx).value().to_string()).filter(|n| !n.is_empty()).unwrap_or_else(|| "Tag Name".into());
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(
                form::item()
                    .child(form::label("Name"))
                    .child(form::text_input(&self.name))
                    .when_some(self.name_error, |el, e| el.child(form::message(e))),
            )
            .child(
                form::item().child(form::label("Color (Optional)")).child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        // `w-12 h-12 rounded-md border-2` coa cor de fondo; `Palette` se non hai cor.
                        .child(
                            div()
                                .flex()
                                .flex_none()
                                .items_center()
                                .justify_center()
                                .size_12()
                                .rounded(radius::md())
                                .border_2()
                                .border_color(color::border())
                                .bg(swatch)
                                .when(self.color_value.is_empty(), |el| {
                                    el.child(icon(Lucide::Palette).size_5().text_color(gpui_kit::white()))
                                }),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .flex_1()
                                .gap_1()
                                .child(form::text_input(&self.color))
                                .child(form::description("Choose a color to easily identify this tag")),
                        ),
                ),
            )
            .when(!self.color_value.is_empty(), |el| {
                el.child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(div().text_sm().text_color(color::muted_foreground()).child("Preview:"))
                        .child(tag_badge(preview_name, Some(&self.color_value))),
                )
            })
            .child(
                div().flex().justify_end().child(
                    Button::new("submit-tag")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child(if self.tag_id.is_some() { "Update" } else { "Create" }),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::validate_name;

    #[test]
    fn tag_names_like_zod() {
        assert_eq!(validate_name("Production"), None);
        assert_eq!(validate_name("client a_1"), None);
        assert_eq!(validate_name(" prod "), None);
        assert_eq!(validate_name(""), Some("Tag name is required"));
        assert!(validate_name("a").is_some());
        assert!(validate_name(".prod").is_some());
        assert!(validate_name(&"x".repeat(51)).is_some());
    }
}
