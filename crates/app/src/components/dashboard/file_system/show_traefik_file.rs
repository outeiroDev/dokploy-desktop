//! ≈ `components/dashboard/file-system/show-traefik-file.tsx`: editor dun ficheiro
//! de configuración de Traefik, bloqueado ata premer "Unlock".

use dokploy_api::routers::settings;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::compat_sst::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::compat_sst::sonner;
use crate::globals::color;
use crate::utils::api;

const PLACEHOLDER: &str = "http:
routers:
    router-name:
        rule: Host('domain.com')
        service: container-name
        entryPoints:
            - web
        tls: false
        middlewares: []";

/// `validateAndFormatYAML` (só a validación: Dokploy garda o texto tal cal).
pub fn validate_yaml(text: &str) -> Result<(), String> {
    serde_yaml_ng::from_str::<serde_yaml_ng::Value>(text)
        .map(drop)
        .map_err(|e| e.to_string())
}

pub struct ShowTraefikFile {
    path: String,
    server_id: Option<String>,
    editor: Entity<EditorState>,
    loading: bool,
    /// `canEdit` en Dokploy: `true` = bloqueado (o nome está invertido no orixinal).
    locked: bool,
    skip_yaml_validation: bool,
    field_error: Option<String>,
    api_error: Option<String>,
    pending: bool,
}

impl ShowTraefikFile {
    pub fn new(path: String, server_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            let mut state = EditorState::new(window, cx)
                .language("yaml")
                .line_number(true)
                .soft_wrap(true)
                .placeholder(PLACEHOLDER);
            state.set_disabled(true, cx);
            state
        });
        let mut this = Self {
            path,
            server_id,
            editor,
            loading: true,
            locked: true,
            skip_yaml_validation: false,
            field_error: None,
            api_error: None,
            pending: false,
        };
        this.refetch(window, cx);
        this
    }

    fn refetch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (path, server) = (self.path.clone(), self.server_id.clone());
        let request = api::call(cx, move |c| async move {
            settings::read_traefik_file(&c, &path, server.as_deref()).await
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.loading = false;
                match result {
                    Ok(content) => {
                        this.editor.update(cx, |e, cx| e.set_value(content, window, cx));
                    }
                    Err(err) => this.api_error = Some(format!("{err:#}")),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn toggle_lock(&mut self, cx: &mut Context<Self>) {
        self.locked = !self.locked;
        let locked = self.locked;
        self.editor.update(cx, |e, cx| e.set_disabled(locked, cx));
        cx.notify();
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let config = self.editor.read(cx).value().to_string();
        if !self.skip_yaml_validation
            && let Err(err) = validate_yaml(&config)
        {
            self.field_error = Some(err);
            cx.notify();
            return;
        }
        self.field_error = None;
        self.api_error = None;
        self.pending = true;
        cx.notify();
        let (path, server) = (self.path.clone(), self.server_id.clone());
        let request = api::call(cx, move |c| async move {
            settings::update_traefik_file(&c, &path, &config, server.as_deref()).await
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Traefik config Updated", window, cx);
                        this.refetch(window, cx);
                    }
                    Err(err) => {
                        this.api_error = Some(format!("{err:#}"));
                        sonner::error("Error updating the Traefik config", window, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for ShowTraefikFile {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let editor = if self.loading {
            div()
                .flex()
                .flex_col()
                .gap_2()
                .w_full()
                .h(px(540.))
                .items_center()
                .justify_center()
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(color::muted_foreground())
                        .child("Loading..."),
                )
                .child(icon(Lucide::LoaderCircle).size_8().text_color(color::muted_foreground()))
        } else {
            div()
                .relative()
                .flex()
                .flex_col()
                .gap_2()
                .child(div().text_sm().font_weight(FontWeight::MEDIUM).child("Traefik config"))
                .child(div().text_sm().text_color(color::muted_foreground()).child(self.path.clone()))
                .child(div().h(px(560.)).font_family("monospace").child(Editor::new(&self.editor).h_full()))
                .when_some(self.field_error.clone(), |el, e| {
                    el.child(div().text_sm().font_family("monospace").text_color(color::destructive()).child(e))
                })
                .child(
                    div().absolute().right_6().top_8().child(
                        Button::new("traefik-lock")
                            .variant(Variant::Secondary)
                            .on_click(cx.listener(|this, _, _, cx| this.toggle_lock(cx)))
                            .child(if self.locked { "Unlock" } else { "Lock" }),
                    ),
                )
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .w_full()
            .when_some(self.api_error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(editor)
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        Checkbox::new("skip-yaml-validation")
                            .label("Skip YAML validation (for Go templating)")
                            .checked(self.skip_yaml_validation)
                            .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                this.skip_yaml_validation = *checked;
                                cx.notify();
                            })),
                    )
                    .child(
                        div()
                            .text_sm()
                            .mt(px(-8.))
                            .text_color(color::muted_foreground())
                            .child(
                                "Traefik supports Go templating in dynamic configs (e.g. {{range}}). Configs using templates will fail standard YAML validation. Check this to save without validation.",
                            ),
                    )
                    .child(
                        div().flex().justify_end().child(
                            Button::new("traefik-update")
                                .loading(self.pending)
                                .disabled(self.locked || self.loading)
                                .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                                .child("Update"),
                        ),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::validate_yaml;

    #[test]
    fn yaml_validation() {
        assert!(validate_yaml("http:\n  routers: {}\n").is_ok());
        assert!(validate_yaml("http:\n  routers: [\n").is_err());
    }
}
