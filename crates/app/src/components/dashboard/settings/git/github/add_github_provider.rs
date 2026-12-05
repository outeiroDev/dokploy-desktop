//! ≈ `components/dashboard/settings/git/github/add-github-provider.tsx`: crea unha GitHub App
//! co fluxo de manifest de GitHub.
//!
//! Dokploy fai un `<form method="post">` a GitHub co `manifest`. Dende desktop escríbese
//! ese mesmo formulario nun HTML temporal que se envía só, e ábrese no navegador do sistema.
//! GitHub volve despois a `<Dokploy>/api/providers/github/setup`, que precisa unha sesión
//! iniciada no panel web nese navegador; a lista recárgase ao volver á xanela.

use std::path::PathBuf;
use std::time::{SystemTime, UNIX_EPOCH};

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::json;

use super::{DEFAULT_GITHUB_URL, resolve_github_base_url};
use crate::components::dashboard::settings::git::dialog;
use crate::components::dashboard::shared::form;
use crate::components::ui::button::Button;
use crate::components::ui::sonner;
use crate::components::ui::switch::switch;
use crate::globals::color;
use crate::utils::{api, session};

/// O botón "Github" (`variant="secondary"`) que abre o diálogo.
pub fn trigger() -> Stateful<Div> {
    dialog::add_button("add-github-provider", "github", "Github", None, |_, window, cx| open(window, cx))
}

pub fn open(window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| AddGithubProvider::new(window, cx));
    dialog::open(view, px(672.), "Github Provider", Some("github"), None, window, cx);
}

pub struct AddGithubProvider {
    github_url: Entity<InputState>,
    is_organization: bool,
    organization_name: Entity<InputState>,
    _subscriptions: Vec<Subscription>,
}

impl AddGithubProvider {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let github_url = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder(DEFAULT_GITHUB_URL)
                .default_value(DEFAULT_GITHUB_URL)
        });
        let organization_name = cx.new(|cx| InputState::new(window, cx).placeholder("Organization name"));
        // O formulario depende do que se escribe (erro da URL, botón activo).
        let notify = |_: &mut Self, _: Entity<InputState>, e: &InputEvent, cx: &mut Context<Self>| {
            if matches!(e, InputEvent::Change) {
                cx.notify();
            }
        };
        let _subscriptions = vec![
            cx.subscribe(&github_url, notify),
            cx.subscribe(&organization_name, notify),
        ];
        Self {
            github_url,
            is_organization: false,
            organization_name,
            _subscriptions,
        }
    }

    fn create_app(&self, cx: &mut Context<Self>) {
        let resolved = resolve_github_base_url(&form::value(&self.github_url, cx));
        let base_url = resolved.base_url;
        let organization_name = form::value(&self.organization_name, cx);
        let (organization_id, user_id) = {
            let s = session::session(cx).read(cx);
            (
                s.organization.as_ref().map(|o| o.id.clone()).unwrap_or_default(),
                s.auth.as_ref().map(|a| a.user.id.clone()).unwrap_or_default(),
            )
        };
        let origin = api::base_url(cx);
        let manifest = manifest(&origin, &organization_id, &user_id, &base_url);
        let state = format!("gh_init:{organization_id}:{user_id}");
        let action = if self.is_organization {
            format!("{base_url}/organizations/{organization_name}/settings/apps/new?state={state}")
        } else {
            format!("{base_url}/settings/apps/new?state={state}")
        };
        match write_post_form(&action, &manifest) {
            Ok(path) => cx.open_url(&format!("file://{}", path.display())),
            Err(err) => _ = sonner::error(format!("Error creating GitHub App: {err}"), cx),
        }
    }
}

/// O manifest da GitHub App (o mesmo JSON que monta Dokploy).
fn manifest(origin: &str, organization_id: &str, user_id: &str, base_url: &str) -> String {
    let name = format!("Dokploy-{}-{}", chrono::Local::now().format("%Y-%m-%d"), random_string());
    let manifest = json!({
        "redirect_url": format!(
            "{origin}/api/providers/github/setup?organizationId={organization_id}&userId={user_id}&githubUrl={}",
            dialog::encode_uri_component(base_url)
        ),
        "name": name,
        "url": origin,
        "hook_attributes": { "url": format!("{origin}/api/deploy/github") },
        "callback_urls": [format!("{origin}/api/providers/github/setup")],
        "public": false,
        "request_oauth_on_install": true,
        "default_permissions": {
            "contents": "read",
            "metadata": "read",
            "emails": "read",
            "pull_requests": "write",
        },
        "default_events": ["pull_request", "push"],
    });
    serde_json::to_string_pretty(&manifest).unwrap_or_default()
}

/// `Math.random().toString(36).slice(2, 8)`
fn random_string() -> String {
    let mut n = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_nanos());
    let digits = b"0123456789abcdefghijklmnopqrstuvwxyz";
    (0..6)
        .map(|_| {
            let c = digits[(n % 36) as usize] as char;
            n /= 36;
            c
        })
        .collect()
}

fn escape_html(value: &str) -> String {
    value
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
}

/// Escribe o `<form method="post" action>` co `manifest`, que se envía só ao abrilo.
fn write_post_form(action: &str, manifest: &str) -> std::io::Result<PathBuf> {
    let html = format!(
        "<!doctype html><html><head><meta charset=\"utf-8\"><title>Create GitHub App</title></head>\
         <body><form id=\"f\" method=\"post\" action=\"{}\"><input type=\"hidden\" name=\"manifest\" value=\"{}\">\
         <noscript><button type=\"submit\">Create GitHub App</button></noscript></form>\
         <script>document.getElementById('f').submit();</script></body></html>",
        escape_html(action),
        escape_html(manifest),
    );
    let path = std::env::temp_dir().join("dokploy-desk-github-app.html");
    std::fs::write(&path, html)?;
    Ok(path)
}

impl Render for AddGithubProvider {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let resolved = resolve_github_base_url(&form::value(&self.github_url, cx));
        let organization_name = form::value(&self.organization_name, cx);
        let missing_org = self.is_organization && organization_name.is_empty();
        let installations = if self.is_organization && !organization_name.is_empty() {
            format!("{}/organizations/{organization_name}/settings/installations", resolved.base_url)
        } else {
            format!("{}/settings/installations", resolved.base_url)
        };

        div()
            .flex()
            .flex_col()
            .child(dialog::muted(
                "To integrate your GitHub account with our services, you'll need to create and install a GitHub app. This process is straightforward and only takes a few minutes. Click the button below to get started.",
            ))
            .child(
                div()
                    .mt_4()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().text_sm().child("GitHub URL"))
                            .child(form::input(&self.github_url))
                            .child(div().text_xs().text_color(color::muted_foreground()).child(
                                "Leave as is for github.com. For GitHub Enterprise, use your instance URL (e.g. https://acme.ghe.com or https://github.acme.com).",
                            ))
                            .when_some(resolved.error.clone(), |el, e| {
                                el.child(div().text_xs().text_color(color::destructive()).child(e))
                            }),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_row()
                            .gap_4()
                            .child("Organization?")
                            .child(switch(
                                "github-is-organization",
                                self.is_organization,
                                false,
                                cx.listener(|this, _, _, cx| {
                                    this.is_organization = !this.is_organization;
                                    cx.notify();
                                }),
                            )),
                    )
                    .when(self.is_organization, |el| el.child(form::input(&self.organization_name))),
            )
            .child(
                div()
                    .pt_8()
                    .flex()
                    .w_full()
                    .items_center()
                    .justify_between()
                    .child(
                        div()
                            .id("github-installations")
                            .text_sm()
                            .text_color(color::muted_foreground())
                            .when(missing_org, |el| el.opacity(0.5))
                            .when(!missing_org, |el| {
                                el.cursor_pointer()
                                    .hover(|s| s.underline())
                                    .on_click(move |_, _, cx| cx.open_url(&installations))
                            })
                            .child("Unsure if you already have an app?"),
                    )
                    .child(
                        Button::new("create-github-app")
                            .disabled(resolved.error.is_some() || missing_org)
                            .on_click(cx.listener(|this, _, _, cx| this.create_app(cx)))
                            .child("Create GitHub App"),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::manifest;
    use crate::components::dashboard::settings::git::dialog::encode_uri_component;

    #[test]
    fn manifest_points_back_to_dokploy() {
        assert_eq!(encode_uri_component("https://github.com"), "https%3A%2F%2Fgithub.com");
        let m: serde_json::Value = serde_json::from_str(&manifest("https://d.example", "o1", "u1", "https://github.com")).unwrap();
        assert_eq!(
            m["redirect_url"],
            "https://d.example/api/providers/github/setup?organizationId=o1&userId=u1&githubUrl=https%3A%2F%2Fgithub.com"
        );
        assert_eq!(m["hook_attributes"]["url"], "https://d.example/api/deploy/github");
        assert!(m["name"].as_str().unwrap().starts_with("Dokploy-"));
    }
}
