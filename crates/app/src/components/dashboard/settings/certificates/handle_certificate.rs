//! ≈ `components/dashboard/settings/certificates/handle-certificate.tsx`: diálogo para
//! engadir ou editar un certificado.
//!
//! v0.31.8: `certificates.create` non devolve `certificateConflicts`, así que non hai
//! `showCertificateConflictsHint` (é de canary).

use dokploy_api::routers::{certificate, server};
use dokploy_api::schema::certificate::{CreateCertificate, UpdateCertificate};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputState, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::advanced::form::error_message;
use crate::components::dashboard::application::form;
use crate::components::dashboard::settings::servers::{OnChange, ui};
use crate::components::dashboard::shared::select_field::{self, State as SelectState};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::color;
use crate::utils::{api, session};

const CERTIFICATE_DATA_HOLDER: &str = "-----BEGIN CERTIFICATE-----\nMIIFRDCCAyygAwIBAgIUEPOR47ys6VDwMVB9tYoeEka83uQwDQYJKoZIhvcNAQELBQAwGTEXMBUGA1UEAwwObWktZG9taW5pby5jb20wHhcNMjQwMzExMDQyNzU3WhcN\n------END CERTIFICATE-----";

const PRIVATE_KEY_DATA_HOLDER: &str = "-----BEGIN PRIVATE KEY-----\nMIIFRDCCAyygAwIBAgIUEPOR47ys6VDwMVB9tYoeEka83uQwDQYJKoZIhvcNAQELBQAwGTEXMBUGA1UEAwwObWktZG9taW5pby5jb20wHhcNMjQwMzExMDQyNzU3WhcN\n-----END PRIVATE KEY-----";

/// `handleCertificateSchema`: `(campo, mensaxe)` de cada erro.
pub fn validate(name: &str, certificate_data: &str, private_key: &str) -> Vec<(&'static str, &'static str)> {
    let mut errors = Vec::new();
    if name.is_empty() {
        errors.push(("name", "Name is required"));
    }
    if certificate_data.is_empty() {
        errors.push(("certificateData", "Certificate data is required"));
    }
    if private_key.is_empty() {
        errors.push(("privateKey", "Private key is required"));
    }
    errors
}

/// `serverId === "dokploy" ? undefined : serverId` (baleiro tamén é `undefined`).
pub fn server_id_for(value: &str) -> Option<String> {
    (!value.is_empty() && value != "dokploy").then(|| value.to_string())
}

/// `<HandleCertificate certificateId? />`: abre o diálogo.
pub fn open(certificate_id: Option<String>, on_saved: OnChange, window: &mut Window, cx: &mut App) {
    let editing = certificate_id.is_some();
    let view = cx.new(|cx| HandleCertificate::new(certificate_id, on_saved, window, cx));
    let name = view.read(cx).name.clone();
    window.open_dialog(cx, move |dialog, _, _| {
        // `sm:max-w-2xl`
        dialog
            .w(px(672.))
            .title(ui::dialog_header(
                if editing { "Update Certificate" } else { "Add New Certificate" },
                Some(if editing {
                    "Modify the certificate details"
                } else {
                    "Upload or generate a certificate to secure your application"
                }),
            ))
            .child(view.clone())
    });
    window.defer(cx, move |window, cx| name.update(cx, |s, cx| s.focus(window, cx)));
}

pub struct HandleCertificate {
    certificate_id: Option<String>,
    name: Entity<InputState>,
    certificate_data: Entity<TextareaState>,
    private_key: Entity<TextareaState>,
    server: Entity<SelectState>,
    /// `servers && servers.length > 0`
    has_servers: bool,
    errors: Vec<(&'static str, &'static str)>,
    /// `isError && error?.message`
    error: Option<SharedString>,
    pending: bool,
    on_saved: OnChange,
}

impl HandleCertificate {
    fn new(certificate_id: Option<String>, on_saved: OnChange, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let is_cloud = session::session(cx).read(cx).is_cloud;
        let name = form::input_state("My Certificate", window, cx);
        let certificate_data =
            cx.new(|cx| TextareaState::new(window, cx).placeholder(CERTIFICATE_DATA_HOLDER).rows(5));
        let private_key = cx.new(|cx| TextareaState::new(window, cx).placeholder(PRIVATE_KEY_DATA_HOLDER).rows(5));
        // `{!isCloud && <SelectItem value="dokploy">}` e
        // `defaultValue={field.value || (!isCloud ? "dokploy" : undefined)}`.
        let dokploy: Vec<(String, String)> =
            if is_cloud { Vec::new() } else { vec![("dokploy".into(), "Dokploy (Default)".into())] };
        let server = select_field::state(if is_cloud { "" } else { "dokploy" }, dokploy.clone(), window, cx);

        // `api.server.withSSHKey`
        let servers = api::call(cx, |c| async move { server::with_ssh_key_options(&c).await });
        cx.spawn_in(window, async move |this, cx| {
            let servers = servers.await.unwrap_or_default();
            this.update_in(cx, |this, window, cx| {
                this.has_servers = !servers.is_empty();
                let options = dokploy
                    .into_iter()
                    .chain(servers.into_iter().map(|s| (s.server_id, format!("{} ({})", s.name, s.ip_address))));
                select_field::set_options(&this.server, options, window, cx);
                if !is_cloud {
                    select_field::set_value(&this.server, "dokploy", window, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();

        // `api.certificates.one` ao editar: `form.reset(existingCert)`.
        if let Some(id) = certificate_id.clone() {
            let request = api::call(cx, move |c| async move { certificate::one(&c, &id).await });
            cx.spawn_in(window, async move |this, cx| {
                if let Ok(cert) = request.await {
                    this.update_in(cx, |this, window, cx| {
                        form::set_input(&this.name, cert.name.clone(), window, cx);
                        let (data, key) = (cert.certificate_data.clone(), cert.private_key.clone());
                        this.certificate_data.update(cx, |s, cx| s.set_value(data, window, cx));
                        this.private_key.update(cx, |s, cx| s.set_value(key, window, cx));
                        cx.notify();
                    })
                    .ok();
                }
            })
            .detach();
        }

        Self {
            certificate_id,
            name,
            certificate_data,
            private_key,
            server,
            has_servers: false,
            errors: Vec::new(),
            error: None,
            pending: false,
            on_saved,
        }
    }

    fn error_for(&self, field: &str) -> Option<&'static str> {
        self.errors.iter().find(|(f, _)| *f == field).map(|(_, e)| *e)
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let name = self.name.read(cx).value().to_string();
        let certificate_data = self.certificate_data.read(cx).value().to_string();
        let private_key = self.private_key.read(cx).value().to_string();
        let server_id = server_id_for(&select_field::value(&self.server, cx));
        self.errors = validate(&name, &certificate_data, &private_key);
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }
        self.pending = true;
        self.error = None;
        let id = self.certificate_id.clone();
        let editing = id.is_some();
        let request = api::call(cx, move |c| async move {
            match id {
                Some(certificate_id) => {
                    let input = UpdateCertificate {
                        certificate_id,
                        name,
                        certificate_data,
                        private_key,
                    };
                    certificate::update(&c, &input).await
                }
                None => {
                    let input = CreateCertificate {
                        name,
                        certificate_data,
                        private_key,
                        server_id,
                        organization_id: String::new(),
                    };
                    certificate::create(&c, &input).await
                }
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success(
                            if editing { "Certificate Updated" } else { "Certificate Created" },
                            None,
                            cx,
                        );
                        (this.on_saved)(window, cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        this.error = Some(error_message(&err).into());
                        sonner::error(
                            if editing { "Error updating the Certificate" } else { "Error creating the Certificate" },
                            cx,
                        );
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

impl Render for HandleCertificate {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_cloud = session::session(cx).read(cx).is_cloud;
        // `hasServers && !certificateId`: ao editar non se cambia o servidor.
        let show_server = self.has_servers && self.certificate_id.is_none();
        let textarea = |state: &Entity<TextareaState>| Textarea::new(state).h(px(128.));
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(form::text_field("Certificate Name", &self.name, self.error_for("name")))
            .child(
                form::item()
                    .child(form::label("Certificate Data"))
                    .child(textarea(&self.certificate_data))
                    .when_some(self.error_for("certificateData"), |el, e| el.child(form::message(e))),
            )
            .child(
                form::item()
                    .child(form::label("Private Key"))
                    .child(textarea(&self.private_key))
                    .when_some(self.error_for("privateKey"), |el, e| el.child(form::message(e))),
            )
            .when(show_server, |el| {
                el.child(
                    form::item()
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .gap_1()
                                .child(form::label(if is_cloud {
                                    "Select a Server"
                                } else {
                                    "Select a Server (Optional)"
                                }))
                                .child(icon(Lucide::CircleQuestionMark).text_color(color::muted_foreground())),
                        )
                        .child(select_field::select(
                            &self.server,
                            if is_cloud { "Select a Server" } else { "Dokploy" },
                        )),
                )
            })
            // `DialogFooter className="flex w-full flex-row justify-end!"`
            .child(
                div().flex().w_full().justify_end().child(
                    Button::new("submit-certificate")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child(if self.certificate_id.is_some() { "Update" } else { "Create" }),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{server_id_for, validate};

    #[test]
    fn schema_like_zod() {
        assert_eq!(
            validate("", "", ""),
            vec![
                ("name", "Name is required"),
                ("certificateData", "Certificate data is required"),
                ("privateKey", "Private key is required"),
            ]
        );
        assert!(validate("a", "b", "c").is_empty());
    }

    #[test]
    fn dokploy_server_is_local() {
        assert_eq!(server_id_for("dokploy"), None);
        assert_eq!(server_id_for(""), None);
        assert_eq!(server_id_for("srv1").as_deref(), Some("srv1"));
    }
}
