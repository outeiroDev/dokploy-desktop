//! ≈ `advanced/traefik/update-traefik-config.tsx`: diálogo para editar o YAML de Traefik
//! da aplicación (con opción de saltar a validación para templates de Go).
//!
//! `validateAndFormatYAML` xa está portado en `file_system::show_traefik_file::validate_yaml`.

use dokploy_api::routers::application;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::advanced::form::{self, error_message};
use crate::components::dashboard::file_system::show_traefik_file::validate_yaml;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::{Callback, api};

const PLACEHOLDER: &str = "http:
routers:
    router-name:
        rule: Host('domain.com')
        service: container-name
        entryPoints:
            - web
        tls: false
        middlewares: []
";

pub struct UpdateTraefikConfig {
    application_id: String,
    editor: Entity<EditorState>,
    skip_yaml_validation: bool,
    field_error: Option<SharedString>,
    api_error: Option<SharedString>,
    pending: bool,
    on_saved: Callback,
}

/// Abre o diálogo co contido actual.
pub fn open(application_id: String, current: String, on_saved: Callback, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| UpdateTraefikConfig::new(application_id, current, on_saved, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(896.))
            .title(form::dialog_title("Update traefik config", Some("Update the traefik config".into())))
            .child(view.clone())
    });
}

impl UpdateTraefikConfig {
    fn new(application_id: String, current: String, on_saved: Callback, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            let mut state = EditorState::new(window, cx)
                .language("yaml")
                .line_number(true)
                .soft_wrap(true)
                .placeholder(PLACEHOLDER);
            state.set_value(current, window, cx);
            state
        });
        Self {
            application_id,
            editor,
            skip_yaml_validation: false,
            field_error: None,
            api_error: None,
            pending: false,
            on_saved,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let config = self.editor.read(cx).value().to_string();
        if !self.skip_yaml_validation
            && let Err(err) = validate_yaml(&config)
        {
            self.field_error = Some(err.into());
            cx.notify();
            return;
        }
        self.field_error = None;
        self.api_error = None;
        self.pending = true;
        cx.notify();
        let id = self.application_id.clone();
        let request = api::call(cx, move |c| async move { application::update_traefik_config(&c, &id, &config).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Traefik config Updated", None, cx);
                        (this.on_saved)(window, cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        this.api_error = Some(error_message(&err).into());
                        sonner::error("Error updating the Traefik config", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for UpdateTraefikConfig {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.api_error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(form::label("Traefik config"))
                    .child(
                        div()
                            .h(px(560.))
                            .rounded(radius::md())
                            .font_family("monospace")
                            .child(Editor::new(&self.editor).h_full()),
                    )
                    .when_some(self.field_error.clone(), |el, e| {
                        el.child(div().font_family("monospace").child(form::message(e)))
                    }),
            )
            // `DialogFooter`
            .child(
                div()
                    .flex()
                    .items_end()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .mr_auto()
                            .child(
                                Checkbox::new("skip-yaml-validation-app")
                                    .label("Skip YAML validation (for Go templating)")
                                    .checked(self.skip_yaml_validation)
                                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                        this.skip_yaml_validation = *checked;
                                        cx.notify();
                                    })),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .text_sm()
                                    .text_color(color::muted_foreground())
                                    .child("Check to save configs with Go templating (e.g.\u{a0}")
                                    .child(div().text_xs().font_family("monospace").child("{{range}}"))
                                    .child(")."),
                            ),
                    )
                    .child(
                        Button::new("update-traefik-config")
                            .loading(self.pending)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .child("Update"),
                    ),
            )
    }
}
