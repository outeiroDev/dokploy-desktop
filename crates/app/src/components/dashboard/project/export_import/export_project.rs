//! ≈ `export-import/export-project.tsx`: "Export project" (servizos a incluír,
//! contrasinal e gardar o ficheiro cifrado).

use std::collections::BTreeSet;
use std::path::PathBuf;

use dokploy_api::routers::project_export_import::{self, ExportInput};
use dokploy_api::schema::{Environment, Project};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;

use super::passphrase_fields::{is_valid, passphrase_fields};
use crate::components::dashboard::project::form;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::api;

pub struct ExportProject {
    project_id: String,
    environments: Vec<Environment>,
    selected: BTreeSet<String>,
    passphrase: Entity<InputState>,
    confirm: Entity<InputState>,
    pending: bool,
    _subs: Vec<Subscription>,
}

/// `servicesOf`: servizos do ambiente ordenados por nome.
fn services_of(env: &Environment) -> Vec<(String, String, &'static str)> {
    let mut list: Vec<_> = env
        .services
        .iter()
        .map(|s| (s.id.clone(), s.name.clone(), s.kind.router()))
        .collect();
    list.sort_by(|a, b| a.1.cmp(&b.1));
    list
}

/// Abre o diálogo con todos os servizos marcados.
pub fn open(project: &Project, window: &mut Window, cx: &mut App) {
    let (project_id, environments) = (project.project_id.clone(), project.environments.clone());
    let view = cx.new(|cx| ExportProject::new(project_id, environments, window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .w(px(672.))
            .title(form::dialog_title(
                "Export project",
                Some(
                    "Download the configuration of the selected services as an encrypted file you can import into another Dokploy instance.",
                ),
            ))
            .child(
                div()
                    .id("export-project-scroll")
                    .max_h(window.viewport_size().height * 0.7)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    });
}

impl ExportProject {
    fn new(project_id: String, environments: Vec<Environment>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let selected = environments.iter().flat_map(|e| e.services.iter().map(|s| s.id.clone())).collect();
        let passphrase = cx.new(|cx| InputState::new(window, cx).masked(true));
        let confirm = cx.new(|cx| InputState::new(window, cx).masked(true));
        let mut subs = Vec::new();
        for input in [&passphrase, &confirm] {
            subs.push(cx.subscribe(input, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }));
        }
        Self {
            project_id,
            environments,
            selected,
            passphrase,
            confirm,
            pending: false,
            _subs: subs,
        }
    }

    fn toggle(&mut self, ids: Vec<String>, checked: bool, cx: &mut Context<Self>) {
        for id in ids {
            if checked {
                self.selected.insert(id);
            } else {
                self.selected.remove(&id);
            }
        }
        cx.notify();
    }

    fn export(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let input = ExportInput {
            project_id: self.project_id.clone(),
            service_ids: self.selected.iter().cloned().collect(),
            passphrase: self.passphrase.read(cx).value().to_string(),
        };
        self.pending = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { project_export_import::export(&c, &input).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            // `downloadFile`: diálogo de gardar no canto da descarga do navegador.
            let saved = match result {
                Ok(bundle) => {
                    let dir = std::env::var_os("HOME").map(|h| PathBuf::from(h).join("Downloads")).unwrap_or_default();
                    let path = cx.update(|_, cx| cx.prompt_for_new_path(&dir, Some(&bundle.filename))).ok();
                    match path {
                        Some(rx) => match rx.await {
                            Ok(Ok(Some(path))) => std::fs::write(&path, bundle.content)
                                .map(|_| true)
                                .map_err(|e| e.to_string()),
                            Ok(Ok(None)) | Err(_) => Ok(false),
                            Ok(Err(e)) => Err(e.to_string()),
                        },
                        None => Ok(false),
                    }
                }
                Err(err) => Err(form::error_message(&err)),
            };
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match saved {
                    Ok(true) => {
                        sonner::success("Project exported", None, cx);
                        window.close_dialog(cx);
                    }
                    Ok(false) => {}
                    Err(message) => {
                        sonner::error(if message.is_empty() { "Export failed".to_string() } else { message }, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for ExportProject {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let blocks = self.environments.iter().enumerate().map(|(i, env)| {
            let services = services_of(env);
            let ids: Vec<String> = services.iter().map(|s| s.0.clone()).collect();
            let all = !ids.is_empty() && ids.iter().all(|id| self.selected.contains(id));
            let rows = services.into_iter().enumerate().map(|(j, (id, name, label))| {
                let checked = self.selected.contains(&id);
                div().ml_6().child(
                    Checkbox::new(("export-service", i * 1000 + j))
                        .checked(checked)
                        .label(format!("{name} ({label})"))
                        .on_click(cx.listener(move |this, v: &bool, _, cx| this.toggle(vec![id.clone()], *v, cx))),
                )
            });
            div()
                .flex()
                .flex_col()
                .gap_2()
                .p_3()
                .rounded(radius::md())
                .border_1()
                .border_color(color::border())
                .child(
                    Checkbox::new(("export-env", i))
                        .checked(all)
                        .label(env.name.clone())
                        .on_click(cx.listener(move |this, v: &bool, _, cx| this.toggle(ids.clone(), *v, cx))),
                )
                .children(rows)
        });
        let valid = is_valid(&self.passphrase.read(cx).value(), &self.confirm.read(cx).value());
        div()
            .flex()
            .flex_col()
            .gap_4()
            .pr_1()
            .child(div().flex().flex_col().gap_3().children(blocks))
            .child(alert_block(
                AlertType::Info,
                "Environment variables and credentials are included, encrypted with the passphrase. Data in volumes and databases, backups, deployments, and resources shared across projects (servers, registries, git providers, destinations) are not.",
            ))
            .child(passphrase_fields(&self.passphrase, &self.confirm, cx))
            .child(
                div().flex().justify_end().child(
                    Button::new("export-project")
                        .loading(self.pending)
                        .disabled(self.selected.is_empty() || !valid)
                        .on_click(cx.listener(|this, _, window, cx| this.export(window, cx)))
                        .child("Export"),
                ),
            )
    }
}
