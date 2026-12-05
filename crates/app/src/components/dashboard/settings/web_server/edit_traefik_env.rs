//! ≈ `settings/web-server/edit-traefik-env.tsx`: diálogo "Update Traefik Environment"
//! (bloqueado ata premer "Unlock"; Ctrl/Cmd+S garda).

use dokploy_api::routers::settings;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::settings::use_health_check_after_mutation::{self as health, Options};
use crate::components::dashboard::shared::form;
use crate::components::dashboard::shared::show_external_credentials::api_message;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::sonner;
use crate::globals::color;
use crate::utils::api;

const PLACEHOLDER: &str = "TRAEFIK_CERTIFICATESRESOLVERS_LETSENCRYPT_ACME_EMAIL=test@localhost.com
TRAEFIK_CERTIFICATESRESOLVERS_LETSENCRYPT_STORAGE=/etc/dokploy/traefik/dynamic/acme.json
TRAEFIK_CERTIFICATESRESOLVERS_LETSENCRYPT_HTTP_CHALLENGE=true
TRAEFIK_CERTIFICATESRESOLVERS_LETSENCRYPT_HTTP_CHALLENGE_PRETTY=true
TRAEFIK_CERTIFICATESRESOLVERS_LETSENCRYPT_HTTP_CHALLENGE_ENTRYPOINT=web
TRAEFIK_CERTIFICATESRESOLVERS_LETSENCRYPT_HTTP_CHALLENGE_DNS_CHALLENGE=true
TRAEFIK_CERTIFICATESRESOLVERS_LETSENCRYPT_HTTP_CHALLENGE_DNS_PROVIDER=cloudflare";

/// `<EditTraefikEnv serverId>`
pub fn open(server_id: Option<String>, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| EditTraefikEnv::new(server_id, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(896.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Update Traefik Environment"))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child("Update the traefik environment variables"),
                    ),
            )
            .child(view.clone())
    });
}

pub struct EditTraefikEnv {
    server_id: Option<String>,
    editor: Entity<EditorState>,
    /// `canEdit` en Dokploy: `true` = bloqueado.
    locked: bool,
    /// `isPending || isHealthCheckExecuting`
    pending: bool,
    error: Option<String>,
    focus: FocusHandle,
}

impl EditTraefikEnv {
    fn new(server_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| {
            let mut state = EditorState::new(window, cx)
                .language("properties")
                .line_number(true)
                .soft_wrap(true)
                .placeholder(PLACEHOLDER);
            state.set_disabled(true, cx);
            state
        });
        let server = server_id.clone();
        let request = api::call(cx, move |c| async move { settings::read_traefik_env(&c, server.as_deref()).await });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(env) = request.await {
                this.update_in(cx, |this, window, cx| {
                    this.editor.update(cx, |e, cx| e.set_value(env, window, cx));
                })
                .ok();
            }
        })
        .detach();
        Self {
            server_id,
            editor,
            locked: true,
            pending: false,
            error: None,
            focus: cx.focus_handle(),
        }
    }

    fn toggle_lock(&mut self, cx: &mut Context<Self>) {
        self.locked = !self.locked;
        let locked = self.locked;
        self.editor.update(cx, |e, cx| e.set_disabled(locked, cx));
        cx.notify();
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.locked || self.pending {
            return;
        }
        let env = self.editor.read(cx).value().to_string();
        self.pending = true;
        self.error = None;
        cx.notify();
        let server_id = self.server_id.clone();
        let request = api::call(cx, move |c| async move { settings::write_traefik_env(&c, &env, server_id.as_deref()).await });
        cx.spawn(async move |this, cx| {
            let result = health::execute(cx, request, Options::new("Traefik Env Updated")).await;
            this.update(cx, |this, cx| {
                this.pending = false;
                if let Err(err) = result {
                    this.error = Some(api_message(&err).unwrap_or_else(|| format!("{err:#}")));
                    sonner::error("Error updating the Traefik env", cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for EditTraefikEnv {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                let m = &e.keystroke.modifiers;
                if e.keystroke.key == "s" && (m.control || m.platform) {
                    this.submit(cx);
                }
            }))
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(form::label("Env"))
                    .child(div().h(px(560.)).font_family("monospace").child(Editor::new(&self.editor).h_full()))
                    .child(
                        div().absolute().right_6().top_0().child(
                            Button::new("traefik-env-lock")
                                .variant(Variant::Secondary)
                                .on_click(cx.listener(|this, _, _, cx| this.toggle_lock(cx)))
                                .child(if self.locked { "Unlock" } else { "Lock" }),
                        ),
                    ),
            )
            .child(
                div().flex().justify_end().child(
                    Button::new("traefik-env-update")
                        .loading(self.pending)
                        .disabled(self.locked || self.pending)
                        .on_click(cx.listener(|this, _, _, cx| this.submit(cx)))
                        .child("Update"),
                ),
            )
    }
}
