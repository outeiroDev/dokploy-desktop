//! ≈ `components/dashboard/settings/ssh-keys/handle-ssh-keys.tsx`: diálogo para engadir,
//! xerar ou editar unha chave SSH (e descargar as súas partes).

use std::sync::LazyLock;

use dokploy_api::routers::ssh_key;
use dokploy_api::schema::ssh_key::SshKeyInput;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputState, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use regex::Regex;

use crate::components::dashboard::application::form;
use crate::components::dashboard::settings::servers::{OnChange, ui};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::utils::api;

static PUBLIC_KEY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(ssh-rsa|ssh-ed25519)\s+([A-Za-z0-9+/=]+)\s*(.*)?\s*$").expect("regex")
});
static PRIVATE_KEY: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(
        r"^(-----BEGIN RSA PRIVATE KEY-----\n([A-Za-z0-9+/=\n]+)-----END RSA PRIVATE KEY-----|-----BEGIN OPENSSH PRIVATE KEY-----\n([A-Za-z0-9+/=\n]+)-----END OPENSSH PRIVATE KEY-----)\s*$",
    )
    .expect("regex")
});

/// `sshKeyCreate.publicKey`
pub fn valid_public_key(key: &str) -> bool {
    PUBLIC_KEY.is_match(key)
}

/// `sshKeyCreate.privateKey`
pub fn valid_private_key(key: &str) -> bool {
    PRIVATE_KEY.is_match(key)
}

/// Nome do ficheiro de `downloadKey` (`<nome>[_<id>]_<tipo>_id_ed25519[.pub]`).
pub fn download_name(name: &str, ssh_key_id: Option<&str>, public_key: &str, public: bool) -> String {
    let default = if public_key.starts_with("ssh-ed25519") { "id_ed25519" } else { "id_rsa" };
    let ext = if public { ".pub" } else { "" };
    if name.is_empty() {
        return format!("{default}{ext}");
    }
    let id = ssh_key_id.map(|id| format!("_{id}")).unwrap_or_default();
    let kind = if public { "public" } else { "private" };
    format!("{name}{id}_{kind}_{default}{ext}")
}

/// Abre o diálogo. `ssh_key_id = None` engade unha chave nova.
pub fn open(ssh_key_id: Option<String>, on_saved: OnChange, window: &mut Window, cx: &mut App) {
    let editing = ssh_key_id.is_some();
    let view = cx.new(|cx| HandleSshKeys::new(ssh_key_id, on_saved, window, cx));
    let generate_view = view.clone();
    window.open_dialog(cx, move |dialog, window, _| {
        let generate = generate_view.clone();
        let description = div()
            .flex()
            .flex_col()
            .gap_4()
            .text_sm()
            .font_weight(FontWeight::NORMAL)
            .text_color(crate::globals::color::muted_foreground())
            .child("In this section you can add one of your keys or generate a new one.")
            .when(!editing, |el| {
                let (g1, g2) = (generate.clone(), generate.clone());
                el.child(
                    div()
                        .flex()
                        .gap_4()
                        .child(
                            Button::new("generate-rsa")
                                .variant(Variant::Secondary)
                                .on_click(move |_, window, cx| g1.update(cx, |v, cx| v.generate("rsa", window, cx)))
                                .child("Generate RSA SSH Key"),
                        )
                        .child(
                            Button::new("generate-ed25519")
                                .variant(Variant::Secondary)
                                .on_click(move |_, window, cx| g2.update(cx, |v, cx| v.generate("ed25519", window, cx)))
                                .child("Generate ED25519 SSH Key"),
                        ),
                )
            });
        dialog
            .w(px(672.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("SSH Key"))
                    .child(description),
            )
            .child(
                div()
                    .id("ssh-key-scroll")
                    .max_h(window.viewport_size().height * 0.75)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    });
}

pub struct HandleSshKeys {
    ssh_key_id: Option<String>,
    name: Entity<InputState>,
    description: Entity<InputState>,
    private_key: Entity<TextareaState>,
    public_key: Entity<InputState>,
    errors: Vec<(&'static str, &'static str)>,
    error: Option<SharedString>,
    pending: bool,
    generating: bool,
    on_saved: OnChange,
    _subs: Vec<Subscription>,
}

impl HandleSshKeys {
    fn new(ssh_key_id: Option<String>, on_saved: OnChange, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let name = form::input_state("Personal projects", window, cx);
        let description = form::input_state("Used on my personal Hetzner VPS", window, cx);
        let private_key = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("-----BEGIN RSA PRIVATE KEY-----")
                .rows(5)
        });
        let public_key = form::input_state("ssh-rsa AAAAB3NzaC1yc2E", window, cx);
        // `form.watch("privateKey" | "publicKey")` amosa/agocha os botóns de descarga.
        let subs = vec![
            cx.observe(&private_key, |_, _, cx| cx.notify()),
            cx.observe(&public_key, |_, _, cx| cx.notify()),
        ];

        if let Some(id) = ssh_key_id.clone() {
            let request = api::call(cx, move |c| async move { ssh_key::one(&c, &id).await });
            cx.spawn_in(window, async move |this, cx| {
                if let Ok(key) = request.await {
                    this.update_in(cx, |this, window, cx| {
                        form::set_input(&this.name, key.name.clone(), window, cx);
                        form::set_input(&this.description, key.description.clone().unwrap_or_default(), window, cx);
                        let private = key.private_key.clone();
                        this.private_key.update(cx, |s, cx| s.set_value(private, window, cx));
                        form::set_input(&this.public_key, key.public_key.clone(), window, cx);
                        cx.notify();
                    })
                    .ok();
                }
            })
            .detach();
        }

        Self {
            ssh_key_id,
            name,
            description,
            private_key,
            public_key,
            errors: Vec::new(),
            error: None,
            pending: false,
            generating: false,
            on_saved,
            _subs: subs,
        }
    }

    /// `onGenerateSSHKey(type)`: enche as dúas chaves.
    fn generate(&mut self, kind: &'static str, window: &mut Window, cx: &mut Context<Self>) {
        if self.generating {
            return;
        }
        self.generating = true;
        let request = api::call(cx, move |c| async move { ssh_key::generate(&c, kind).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.generating = false;
                match result {
                    Ok(keys) => {
                        sonner::success("SSH Key Generated", None, cx);
                        let private = keys.private_key.clone();
                        this.private_key.update(cx, |s, cx| s.set_value(private, window, cx));
                        form::set_input(&this.public_key, keys.public_key.clone(), window, cx);
                    }
                    Err(_) => {
                        sonner::error("Error generating the SSH Key", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn error_for(&self, field: &str) -> Option<&'static str> {
        self.errors.iter().find(|(f, _)| *f == field).map(|(_, e)| *e)
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let name = self.name.read(cx).value().to_string();
        let description = self.description.read(cx).value().to_string();
        let private_key = self.private_key.read(cx).value().to_string();
        let public_key = self.public_key.read(cx).value().to_string();
        self.errors.clear();
        if name.is_empty() {
            self.errors.push(("name", "String must contain at least 1 character(s)"));
        }
        // `sshKeyUpdate` só valida nome e descrición.
        if self.ssh_key_id.is_none() {
            if !valid_private_key(&private_key) {
                self.errors.push(("privateKey", "Invalid private key format"));
            }
            if !valid_public_key(&public_key) {
                self.errors.push(("publicKey", "Invalid public key format"));
            }
        }
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }
        self.pending = true;
        self.error = None;
        let id = self.ssh_key_id.clone();
        let editing = id.is_some();
        let request = api::call(cx, move |c| async move {
            match id {
                Some(id) => ssh_key::update(&c, &id, &name, &description).await,
                None => {
                    let input = SshKeyInput {
                        name,
                        description,
                        private_key,
                        public_key,
                        organization_id: String::new(),
                    };
                    ssh_key::create(&c, &input).await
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
                            if editing { "SSH key updated successfully" } else { "SSH key created successfully" },
                            None,
                            cx,
                        );
                        (this.on_saved)(window, cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        this.error = Some(ui::message(&err));
                        sonner::error(
                            if editing { "Error updating the SSH key" } else { "Error creating the SSH key" },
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

    /// `downloadKey`: garda a chave nun ficheiro co diálogo do sistema.
    fn download(&self, public: bool, cx: &mut Context<Self>) {
        let name = self.name.read(cx).value().to_string();
        let public_key = self.public_key.read(cx).value().to_string();
        let content = if public { public_key.clone() } else { self.private_key.read(cx).value().to_string() };
        let filename = download_name(&name, self.ssh_key_id.as_deref(), &public_key, public);
        let dir = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default().join("Downloads");
        let receiver = cx.prompt_for_new_path(&dir, Some(&filename));
        cx.spawn(async move |_, _| {
            if let Ok(Ok(Some(path))) = receiver.await {
                let _ = std::fs::write(path, content);
            }
        })
        .detach();
    }
}

impl Render for HandleSshKeys {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_private = !self.private_key.read(cx).value().is_empty();
        let has_public = !self.public_key.read(cx).value().is_empty();
        let field = |label: &'static str, input: AnyElement, error: Option<&'static str>| {
            form::item()
                .child(form::label(label))
                .child(input)
                .when_some(error, |el, e| el.child(form::message(e)))
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(field("Name", form::text_input(&self.name).into_any_element(), self.error_for("name")))
            .child(field("Description", form::text_input(&self.description).into_any_element(), None))
            .child(field(
                "Private Key",
                Textarea::new(&self.private_key).min_h(px(120.)).into_any_element(),
                self.error_for("privateKey"),
            ))
            .child(field("Public Key", form::text_input(&self.public_key).into_any_element(), self.error_for("publicKey")))
            // `DialogFooter className="flex items-center justify-between"`
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_4()
                            .when(has_private, |el| {
                                el.child(
                                    Button::new("download-private-key")
                                        .variant(Variant::Outline)
                                        .on_click(cx.listener(|this, _, _, cx| this.download(false, cx)))
                                        .child(icon(Lucide::Download))
                                        .child("Private Key"),
                                )
                            })
                            .when(has_public, |el| {
                                el.child(
                                    Button::new("download-public-key")
                                        .variant(Variant::Outline)
                                        .on_click(cx.listener(|this, _, _, cx| this.download(true, cx)))
                                        .child(icon(Lucide::Download))
                                        .child("Public Key"),
                                )
                            }),
                    )
                    .child(
                        Button::new("submit-ssh-key")
                            .loading(self.pending)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .child(if self.ssh_key_id.is_some() { "Update" } else { "Create" }),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::{download_name, valid_private_key, valid_public_key};

    #[test]
    fn key_formats() {
        assert!(valid_public_key("ssh-ed25519 AAAAC3NzaC1lZDI1NTE5AAAAI user@host"));
        assert!(valid_public_key("ssh-rsa AAAAB3NzaC1yc2E="));
        assert!(!valid_public_key("ecdsa-sha2 AAAA"));
        assert!(valid_private_key("-----BEGIN OPENSSH PRIVATE KEY-----\nAAAA\n-----END OPENSSH PRIVATE KEY-----\n"));
        assert!(!valid_private_key("nope"));
    }

    #[test]
    fn download_names() {
        assert_eq!(download_name("", None, "ssh-ed25519 AAA", false), "id_ed25519");
        assert_eq!(download_name("", None, "ssh-rsa AAA", true), "id_rsa.pub");
        assert_eq!(download_name("dev", Some("k1"), "ssh-rsa AAA", true), "dev_k1_public_id_rsa.pub");
    }
}
