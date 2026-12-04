//! ≈ `components/dashboard/compose/general/show-converted-compose.tsx`: botón
//! "Preview Compose" e o diálogo "Converted Compose" (o compose cos dominios engadidos).
//! Ao abrir clona o código (`compose.fetchSourceType`) e despois pide o YAML.

use dokploy_api::routers::compose;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::*;

use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::api;

/// `<DialogTrigger><Button variant="outline"><Puzzle /> Preview Compose</Button>`
pub fn trigger(compose_id: String) -> Button {
    Button::new("preview-converted-compose")
        .variant(Variant::Outline)
        .on_click(move |_, window, cx| open(compose_id.clone(), window, cx))
        .child(icon(Lucide::Puzzle))
        .child("Preview Compose")
}

pub fn open(compose_id: String, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| ShowConvertedCompose::new(compose_id, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(1152.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Converted Compose"))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child(
                                "Preview your docker-compose file with added domains. Note: At least one domain must be specified for this conversion to take effect.",
                            ),
                    ),
            )
            .child(view.clone())
    });
}

pub struct ShowConvertedCompose {
    compose_id: String,
    /// `compose.getConvertedCompose` (`None` mentres non chega).
    compose: Option<String>,
    error: Option<String>,
    /// `fetchSourceType` en curso (`isPending`).
    fetching: bool,
    editor: Entity<EditorState>,
}

impl ShowConvertedCompose {
    fn new(compose_id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| EditorState::new(window, cx).language("yaml").line_number(true));
        let mut this = Self {
            compose_id,
            compose: None,
            error: None,
            fetching: false,
            editor,
        };
        // A query lánzase ao montar e, en paralelo, o `fetchSourceType` do `useEffect`.
        this.load(window, cx);
        this.fetch_source(false, window, cx);
        this
    }

    /// `refetch()` de `compose.getConvertedCompose` (`retry: false`).
    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.compose_id.clone();
        let request = api::call(cx, move |c| async move { compose::get_converted_compose(&c, &id).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                match result {
                    Ok(yaml) => {
                        this.error = None;
                        this.editor.update(cx, |e, cx| e.set_value(yaml.clone(), window, cx));
                        this.compose = Some(yaml);
                    }
                    Err(err) => this.error = Some(format!("{err:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `compose.fetchSourceType` e despois `refetch()`; co botón "Refresh" tamén avisa.
    fn fetch_source(&mut self, notify: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.fetching = true;
        cx.notify();
        let id = self.compose_id.clone();
        let request = api::call(cx, move |c| async move { compose::fetch_source_type(&c, &id).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.fetching = false;
                match result {
                    Ok(()) => {
                        this.load(window, cx);
                        if notify {
                            sonner::success("Fetched source type", None, cx);
                        }
                    }
                    Err(err) => {
                        if notify {
                            dialog_action::error(window, cx, "Error fetching source type", format!("{err:#}"));
                        }
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for ShowConvertedCompose {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let mut body = div().flex().flex_col().gap_4().max_h(px(640.));
        if let Some(error) = self.error.clone() {
            body = body.child(alert_block(AlertType::Error, error));
        }
        let frame = || {
            div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .min_h(px(400.))
                .p_4()
                .rounded(radius::md())
                .border_1()
                .border_color(color::border())
        };
        if self.fetching {
            return body.child(frame().child(icon(Lucide::LoaderCircle).size_8().text_color(color::muted_foreground())));
        }
        // `compose?.length === 5`: o YAML baleiro (`"{}\n"` + comiñas) non trae datos.
        if self.compose.as_ref().is_some_and(|c| c.chars().count() == 5) {
            return body.child(
                frame()
                    .child(icon(Lucide::Puzzle).size_8().mb_2().text_color(color::muted_foreground()))
                    .child(div().text_color(color::muted_foreground()).child("No converted compose data available.")),
            );
        }
        body.child(
            div().flex().justify_end().child(
                Button::new("refresh-converted-compose")
                    .variant(Variant::Secondary)
                    .loading(self.fetching)
                    .on_click(cx.listener(|this, _, window, cx| this.fetch_source(true, window, cx)))
                    .child("Refresh")
                    .child(icon(Lucide::RefreshCw).ml_2()),
            ),
        )
        .child(
            div()
                .h(px(520.))
                .rounded(radius::md())
                .border_1()
                .border_color(color::border())
                .font_family("monospace")
                .child(Editor::new(&self.editor).h_full().disabled(true)),
        )
    }
}
