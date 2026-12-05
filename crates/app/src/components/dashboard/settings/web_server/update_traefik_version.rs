//! ≈ `settings/web-server/update-traefik-version.tsx`: diálogo "Traefik Update" (versión
//! instalada fronte á recomendada e actualización do contedor).

use std::time::{Duration, Instant};

use dokploy_api::routers::settings;
use dokploy_api::schema::settings::TraefikOverview;
use gpui_kit::component::WindowExt as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::advanced::form::spinner;
use crate::components::dashboard::shared::show_external_credentials::api_message;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::api;

/// `<UpdateTraefikVersion serverId>`
pub fn open(server_id: Option<String>, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| UpdateTraefikVersion::new(server_id, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(448.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Traefik Update"))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child("Compare the running Traefik with the version recommended by this Dokploy release."),
                    ),
            )
            .child(view.clone())
    });
}

pub struct UpdateTraefikVersion {
    server_id: Option<String>,
    data: Option<TraefikOverview>,
    error: Option<String>,
    /// `isFetching`
    fetching: bool,
    /// `isUpdating` da mutation
    updating: bool,
    /// `isWaiting`
    waiting: bool,
    _poll: Option<Task<()>>,
}

impl UpdateTraefikVersion {
    fn new(server_id: Option<String>, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            server_id,
            data: None,
            error: None,
            fetching: false,
            updating: false,
            waiting: false,
            _poll: None,
        };
        this.refetch(cx);
        this
    }

    fn in_progress(&self) -> bool {
        self.updating || self.waiting || self.data.as_ref().is_some_and(|d| d.is_updating)
    }

    /// `refetch()`; con `refetchInterval` de 3 s mentres `isUpdating`.
    fn refetch(&mut self, cx: &mut Context<Self>) {
        self.fetching = true;
        cx.notify();
        let server_id = self.server_id.clone();
        let request = api::call(cx, move |c| async move { settings::get_traefik_overview(&c, server_id.as_deref()).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.fetching = false;
                match result {
                    Ok(data) => {
                        this.error = None;
                        let updating = data.is_updating;
                        this.data = Some(data);
                        if updating {
                            this._poll = Some(cx.spawn(async move |this, cx| {
                                cx.background_executor().timer(Duration::from_secs(3)).await;
                                this.update(cx, |this, cx| this.refetch(cx)).ok();
                            }));
                        }
                    }
                    Err(err) => this.error = Some(api_message(&err).unwrap_or_else(|| format!("{err:#}"))),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn update(&mut self, cx: &mut Context<Self>) {
        self.updating = true;
        cx.notify();
        let recommended = self.data.as_ref().map(|d| d.recommended_version.clone()).unwrap_or_default();
        let server_id = self.server_id.clone();
        let request = api::call(cx, {
            let server_id = server_id.clone();
            move |c| async move { settings::update_traefik(&c, server_id.as_deref()).await }
        });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            let message: Result<&'static str, String> = match result {
                Err(err) => Err(api_message(&err).unwrap_or_else(|| "Failed to update Traefik. Please try again.".into())),
                Ok(()) => {
                    this.update(cx, |this, cx| {
                        this.updating = false;
                        this.waiting = true;
                        cx.notify();
                    })
                    .ok();
                    match wait_for_traefik(server_id, cx).await {
                        Ok(()) => Ok("Traefik updated"),
                        Err(Some(error)) => Err(format!("Traefik update failed: {error}")),
                        Err(None) => Err(format!(
                            "Traefik isn't running v{recommended} yet. Check View Logs for errors."
                        )),
                    }
                }
            };
            this.update(cx, |this, cx| {
                match message {
                    Ok(ok) => sonner::success(ok, None, cx),
                    Err(err) => sonner::error(err, cx),
                };
                this.updating = false;
                this.waiting = false;
                this.refetch(cx);
            })
            .ok();
        })
        .detach();
    }
}

/// `waitForTraefik`: `/api/health` non ve o Traefik dun servidor remoto, así que se
/// consulta o overview ata que corra a versión recomendada (o mesmo arranque dúas veces
/// seguidas, por se está en bucle de reinicios). Máximo 90 s.
async fn wait_for_traefik(server_id: Option<String>, cx: &mut AsyncApp) -> Result<(), Option<String>> {
    let deadline = Instant::now() + Duration::from_secs(90);
    let mut confirmed_start: Option<String> = None;
    cx.background_executor().timer(Duration::from_secs(8)).await;
    while Instant::now() < deadline {
        let server = server_id.clone();
        let request =
            cx.update(|cx| api::call(cx, move |c| async move { settings::get_traefik_overview(&c, server.as_deref()).await }));
        // Os erros son de esperar mentres se substitúe o Traefik que serve a UI.
        if let Ok(overview) = request.await {
            if !overview.is_updating
                && let Some(error) = overview.last_update_error
            {
                return Err(Some(error));
            }
            let is_up = !overview.is_updating
                && overview.state.as_deref() == Some("running")
                && overview.version_status == "up-to-date"
                && overview.started_at.as_deref().is_some_and(|s| !s.is_empty());
            if is_up && overview.started_at == confirmed_start {
                return Ok(());
            }
            confirmed_start = if is_up { overview.started_at } else { None };
        }
        cx.background_executor().timer(Duration::from_secs(3)).await;
    }
    Err(None)
}

impl Render for UpdateTraefikVersion {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let in_progress = self.in_progress();
        let pending = self.data.is_none() && self.error.is_none();
        let is_error = self.error.is_some();

        let body = if pending {
            Some(
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .py_4()
                    .text_color(color::muted_foreground())
                    .child(spinner(px(16.)))
                    .child("Checking Traefik version")
                    .into_any_element(),
            )
        } else {
            self.data.as_ref().filter(|_| !is_error || in_progress).map(|data| {
                let status = data.version_status.as_str();
                let running = data.state.as_deref() == Some("running");
                let installed = match (&data.current_version, status) {
                    (Some(v), s) if s != "custom" => format!("v{v}"),
                    _ => data.image.clone().unwrap_or_default(),
                };
                let mut list = div().flex().flex_col().gap_4();
                if status != "not-found" {
                    list = list.child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .p_4()
                            .rounded(radius::lg())
                            .border_1()
                            .border_color(color::border())
                            .text_sm()
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .gap_6()
                                    .child(div().text_color(color::muted_foreground()).child("Installed version"))
                                    .child(div().font_weight(FontWeight::MEDIUM).child(installed)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .justify_between()
                                    .gap_6()
                                    .child(div().text_color(color::muted_foreground()).child("Recommended version"))
                                    .child(
                                        div()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(format!("v{}", data.recommended_version)),
                                    ),
                            ),
                    );
                }
                if let Some(e) = data.last_update_error.clone().filter(|_| !in_progress) {
                    list = list.child(alert_block(AlertType::Error, format!("Last update failed: {e}")));
                }
                if status != "not-found" && !running {
                    let text = if data.state.as_deref() == Some("restarting") {
                        "Traefik keeps restarting, so your applications are unreachable. Check View Logs for the error."
                            .to_string()
                    } else {
                        format!(
                            "Traefik is not running ({}), so your applications are unreachable. Use Reload to start it{}.",
                            data.state.clone().unwrap_or_else(|| "unknown".into()),
                            if status == "outdated" { ", then update it" } else { "" }
                        )
                    };
                    list = list.child(alert_block(AlertType::Error, text));
                }
                let extra = match status {
                    "outdated" => Some(alert_block(AlertType::Warning, format!(
                            "Dokploy recommends Traefik v{}. Updating is optional and recreates the Traefik container, so your applications may be unreachable for a few seconds. Env variables and port mappings are kept.",
                            data.recommended_version
                        ),
                    )),
                    "up-to-date" if running => Some(alert_block(AlertType::Success, "Traefik is on the version recommended by Dokploy.",
                    )),
                    "newer" => Some(alert_block(AlertType::Info, "Traefik is newer than the version recommended by Dokploy. No update needed.",
                    )),
                    "custom" => Some(alert_block(AlertType::Info, "Traefik runs a custom image, so Dokploy won't update it. Saving Traefik env or port mappings replaces it with the official image.",
                    )),
                    "unknown" => Some(alert_block(AlertType::Warning, div()
                            .child("Couldn't read a version from the Traefik image ")
                            .child(div().font_family("monospace").child(data.image.clone().unwrap_or_default()))
                            .child("."),
                    )),
                    "not-found" => Some(alert_block(AlertType::Error, "The dokploy-traefik container was not found on this server.",
                    )),
                    _ => None,
                };
                list.children(extra).into_any_element()
            })
        };

        let (outdated, running) = self.data.as_ref().map_or((false, false), |d| {
            (d.version_status == "outdated", d.state.as_deref() == Some("running"))
        });
        let update_label = match self.data.as_ref().filter(|_| outdated) {
            Some(d) => format!("Update to v{}", d.recommended_version),
            None => "Update".to_string(),
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.error.clone().filter(|_| !in_progress), |el, e| {
                el.child(alert_block(AlertType::Error, e))
            })
            .children(body)
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("traefik-check-again")
                            .variant(Variant::Outline)
                            .loading(self.fetching && !pending && !in_progress)
                            .disabled(in_progress)
                            .on_click(cx.listener(|this, _, _, cx| this.refetch(cx)))
                            .child(icon(Lucide::RefreshCcw))
                            .child("Check again"),
                    )
                    .child(
                        Button::new("traefik-update")
                            .loading(in_progress)
                            .disabled(!outdated || !running || is_error || self.fetching)
                            .on_click(cx.listener(|this, _, _, cx| this.update(cx)))
                            .child(update_label),
                    ),
            )
    }
}
