//! ≈ `servers/actions/show-storage-actions.tsx`: menú "Space" (limpezas de Docker).

use std::collections::HashSet;

use dokploy_api::routers::{patch, settings};
use gpui_kit::*;

use super::Menu;
use crate::components::ui::{dropdown_menu, sonner};
use crate::utils::api;

/// (id, texto, procedure `settings.*` ou `patch.cleanPatchRepos`, toast de éxito, toast de erro)
const ITEMS: [(&str, &str, &str, &str, &str); 7] = [
    ("clean-images", "Clean unused images", "cleanUnusedImages", "Cleaned images", "Error cleaning images"),
    ("clean-volumes", "Clean unused volumes", "cleanUnusedVolumes", "Cleaned volumes", "Error cleaning volumes"),
    (
        "clean-containers",
        "Clean stopped containers",
        "cleanStoppedContainers",
        "Stopped containers cleaned",
        "Error cleaning stopped containers",
    ),
    ("clean-patch", "Clean Patch Caches", "cleanPatchRepos", "Cleaned Patch Caches", "Error cleaning Patch Caches"),
    (
        "clean-builder",
        "Clean Docker Builder & System",
        "cleanDockerBuilder",
        "Cleaned Docker Builder",
        "Error cleaning Docker Builder",
    ),
    ("clean-monitoring", "Clean Monitoring", "cleanMonitoring", "Cleaned Monitoring", "Error cleaning Monitoring"),
    ("clean-all", "Clean all", "cleanAll", "Cleaning in progress... Please wait", "Error cleaning all"),
];

pub struct ShowStorageActions {
    server_id: Option<String>,
    menu: Menu,
    /// Procedures en curso (`isPending` de cada mutation).
    pending: HashSet<&'static str>,
}

impl ShowStorageActions {
    pub fn new(server_id: Option<String>) -> Self {
        Self {
            server_id,
            menu: Menu::default(),
            pending: HashSet::new(),
        }
    }

    fn run(&mut self, procedure: &'static str, ok: &'static str, err: &'static str, cx: &mut Context<Self>) {
        self.menu.close();
        // `cleanMonitoring` non ten estado de carga en Dokploy.
        if procedure != "cleanMonitoring" {
            self.pending.insert(procedure);
        }
        cx.notify();
        let server_id = self.server_id.clone();
        let request = api::call(cx, move |c| async move {
            let server_id = server_id.as_deref();
            match procedure {
                "cleanPatchRepos" => patch::clean_patch_repos(&c, server_id).await,
                "cleanMonitoring" => settings::clean_monitoring(&c).await,
                other => settings::clean(&c, other, server_id).await,
            }
        });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.pending.remove(procedure);
                match result {
                    Ok(()) => sonner::success(ok, None, cx),
                    Err(_) => sonner::error(err, cx),
                };
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for ShowStorageActions {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let items = ITEMS
            .iter()
            // "Clean Monitoring" só no servidor de Dokploy (`!serverId`).
            .filter(|(_, _, procedure, ..)| *procedure != "cleanMonitoring" || self.server_id.is_none())
            .map(|&(id, label, procedure, ok, err)| {
                dropdown_menu::item(id)
                    .on_click(cx.listener(move |this, _, _, cx| this.run(procedure, ok, err, cx)))
                    .child(label)
                    .into_any_element()
            })
            .collect();
        self.menu
            .render("Space", !self.pending.is_empty(), px(256.), items, |this: &mut Self| &mut this.menu, cx)
    }
}
