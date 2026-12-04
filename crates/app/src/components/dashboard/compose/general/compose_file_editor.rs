//! ≈ `components/dashboard/compose/general/compose-file-editor.tsx`: o editor do
//! `docker-compose.yml` da pestana "Raw" (valida o YAML, garda con `sourceType: "raw"`
//! e Ctrl/Cmd+S).

use dokploy_api::routers::compose;
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::form;
use crate::components::dashboard::compose::compose_query::{self, ComposeQuery};
use crate::components::dashboard::file_system::show_traefik_file::validate_yaml;
use crate::components::ui::button::Button;
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::{api, session};

const PLACEHOLDER: &str = "version: '3'
services:
    web:
    image: nginx
    ports:
        - \"80:80\"

    ";

pub struct ComposeFileEditor {
    compose_id: String,
    query: Entity<ComposeQuery>,
    editor: Entity<EditorState>,
    /// `composeFile` co que se fixo o último `form.reset` (só se volve cargar se cambia).
    loaded: Option<String>,
    error: Option<String>,
    pending: bool,
    _subs: Vec<Subscription>,
}

impl ComposeFileEditor {
    pub fn new(compose_id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = compose_query::get(&compose_id, cx);
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("yaml")
                .line_number(true)
                .placeholder(PLACEHOLDER)
        });
        let subs = vec![
            cx.observe_in(&query, window, |this, _, window, cx| this.reset(window, cx)),
            cx.observe(&editor, |_, _, cx| cx.notify()),
            cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
        ];
        let mut this = Self {
            compose_id,
            query,
            editor,
            loaded: None,
            error: None,
            pending: false,
            _subs: subs,
        };
        this.reset(window, cx);
        this
    }

    /// `form.reset({ composeFile: data.composeFile || "" })` cando chegan datos novos.
    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(file) = self.saved(cx) else { return };
        if self.loaded.as_deref() == Some(file.as_str()) {
            return;
        }
        self.editor.update(cx, |e, cx| e.set_value(file.clone(), window, cx));
        self.loaded = Some(file);
        cx.notify();
    }

    fn saved(&self, cx: &App) -> Option<String> {
        self.query.read(cx).data().map(|d| d.compose_file.clone().unwrap_or_default())
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let compose_file = self.editor.read(cx).value().to_string();
        if let Err(err) = validate_yaml(&compose_file) {
            self.error = Some(err);
            cx.notify();
            return;
        }
        self.error = None;
        self.pending = true;
        cx.notify();
        let input = serde_json::json!({
            "composeId": self.compose_id,
            "composeFile": compose_file,
            "composePath": "./docker-compose.yml",
            "sourceType": "raw",
        });
        let request = api::call(cx, move |c| async move { compose::update(&c, &input).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Compose config Updated", None, cx);
                        compose_query::refetch(&this.query, cx);
                    }
                    Err(_) => {
                        sonner::error("Error updating the Compose config", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for ComposeFileEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let can_update = session::session(cx).read(cx).permissions.can("service", "create");
        let current = self.editor.read(cx).value().to_string();
        let unsaved = self.saved(cx).is_some_and(|saved| saved != current);

        div()
            .w_full()
            .flex()
            .flex_col()
            .gap_4()
            // Ctrl/Cmd+S garda, coma en Dokploy.
            .capture_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                let k = &e.keystroke;
                if k.key == "s" && (k.modifiers.control || k.modifiers.platform) && !this.pending {
                    cx.stop_propagation();
                    this.submit(cx);
                }
            }))
            .child(
                div()
                    .child(div().text_lg().font_weight(FontWeight::MEDIUM).child("Compose File"))
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .text_sm()
                            .text_color(color::muted_foreground())
                            .child("Configure your Docker Compose file for this service.")
                            .when(unsaved, |el| {
                                el.child(div().ml_2().text_color(color::yellow_500()).child("(You have unsaved changes)"))
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .h(px(480.))
                            .rounded(radius::md())
                            .font_family("monospace")
                            .child(Editor::new(&self.editor).h_full()),
                    )
                    .when_some(self.error.clone(), |el, e| {
                        el.child(div().font_family("monospace").child(form::message(e)))
                    }),
            )
            .when(can_update, |el| {
                el.child(
                    div().flex().justify_end().child(
                        Button::new("save-compose-file")
                            .loading(self.pending)
                            .on_click(cx.listener(|this, _, _, cx| this.submit(cx)))
                            .child("Save"),
                    ),
                )
            })
    }
}
