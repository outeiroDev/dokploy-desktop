//! ≈ `components/dashboard/settings/logs-and-metrics/show-telemetry-providers.tsx`: tarxeta
//! "Logs & Metrics" coa lista de provedores (`TelemetryProviderRow`), editar e borrar.

use std::rc::Rc;

use dokploy_api::routers::telemetry_provider;
use dokploy_api::schema::telemetry_provider::{AvailableType, TelemetryProvider};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::handle_telemetry_provider;
use super::show_servers::ShowServers;
use crate::components::dashboard::settings::servers::ui::{self, fetch};
use crate::components::icons::telemetry_provider_icons::telemetry_provider_icon;
use crate::components::shared::dialog_action;
use crate::components::ui::badge::{self, Variant as BadgeVariant};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{self, Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::utils::{Callback, session};

/// `providerListLabel`: `" (Loki, Datadog, ...)"` ou baleiro.
pub fn provider_list_label(types: &[AvailableType]) -> String {
    if types.is_empty() {
        String::new()
    } else {
        format!(" ({})", types.iter().map(|t| t.label.as_str()).collect::<Vec<_>>().join(", "))
    }
}

pub struct ShowTelemetryProviders {
    /// `api.telemetryProvider.all` (`None` mentres carga).
    providers: Option<Vec<TelemetryProvider>>,
    /// `api.telemetryProvider.availableTypes`
    types: Vec<AvailableType>,
    /// A tarxeta "Servers" (para `serverStatus.invalidate()` e `getData()`).
    servers: WeakEntity<ShowServers>,
    /// `isRemoving` de cada fila.
    removing: Option<String>,
    _session: Subscription,
}

impl ShowTelemetryProviders {
    pub fn new(servers: WeakEntity<ShowServers>, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            providers: None,
            types: Vec::new(),
            servers,
            removing: None,
            _session: cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
        };
        fetch(cx, |c| async move { telemetry_provider::available_types(&c).await }, |this: &mut Self, r, _| {
            this.types = r.unwrap_or_default();
        });
        this.refetch(cx);
        this
    }

    fn refetch(&mut self, cx: &mut Context<Self>) {
        fetch(cx, |c| async move { telemetry_provider::all(&c).await }, |this: &mut Self, r, _| {
            this.providers = Some(r.unwrap_or_default());
        });
    }

    /// `utils.telemetryProvider.all.invalidate()` + `serverStatus.invalidate()`.
    fn on_changed(&self, cx: &mut Context<Self>) -> Callback {
        let (weak, servers) = (cx.entity().downgrade(), self.servers.clone());
        Rc::new(move |_, cx| {
            weak.update(cx, |this, cx| this.refetch(cx)).ok();
            servers.update(cx, |s, cx| s.refetch(cx)).ok();
        })
    }

    fn open_dialog(&self, telemetry_provider_id: Option<String>, cx: &mut Context<Self>) -> impl Fn(&ClickEvent, &mut Window, &mut App) + 'static {
        let on_changed = self.on_changed(cx);
        let servers = self.servers.clone();
        move |_, window, cx| {
            let targets = servers.read_with(cx, |s, _| s.targets()).unwrap_or_default();
            handle_telemetry_provider::open(telemetry_provider_id.clone(), targets, on_changed.clone(), window, cx);
        }
    }

    fn remove(&mut self, telemetry_provider_id: String, cx: &mut Context<Self>) {
        self.removing = Some(telemetry_provider_id.clone());
        fetch(
            cx,
            move |c| async move { telemetry_provider::remove(&c, &telemetry_provider_id).await },
            move |this: &mut Self, r, cx| {
                this.removing = None;
                match r {
                    Ok(result) => {
                        match result.warning {
                            Some(warning) => {
                                sonner::warning("Provider deleted", Some(warning.into()), cx);
                            }
                            None => {
                                sonner::success("Provider deleted — the agents that used it were re-applied", None, cx);
                            }
                        }
                        // `onDeleted`: `refetch()` + `serverStatus.invalidate()`
                        this.refetch(cx);
                        this.servers.update(cx, |s, cx| s.refetch(cx)).ok();
                    }
                    Err(_) => {
                        sonner::error("Error deleting provider", cx);
                    }
                }
            },
        );
        cx.notify();
    }

    /// `<HandleTelemetryProvider />` sen id: "Add provider".
    fn add_button(&self, id: &'static str, cx: &mut Context<Self>) -> Button {
        Button::new(id)
            .on_click(self.open_dialog(None, cx))
            .child(icon(Lucide::Plus))
            .child("Add provider")
    }

    /// `TelemetryProviderRow`
    fn provider_row(&self, index: usize, provider: &TelemetryProvider, can_edit: bool, can_delete: bool, cx: &mut Context<Self>) -> Div {
        let type_label = self
            .types
            .iter()
            .find(|t| t.provider_type == provider.provider_type)
            .map_or_else(|| provider.provider_type.clone(), |t| t.label.clone());
        let is_removing = self.removing.as_deref() == Some(provider.telemetry_provider_id.as_str());
        let delete_id = provider.telemetry_provider_id.clone();
        let this = cx.entity().downgrade();
        let has = |s: &str| provider.signals.iter().any(|x| x == s);
        div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .p_1()
            .rounded(radius::lg())
            .bg(color::sidebar())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .p(px(14.))
                    .rounded(radius::lg())
                    .bg(color::background())
                    .border_1()
                    .border_color(color::border())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_3()
                            .children(telemetry_provider_icon(&provider.provider_type, px(28.)))
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_2()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .text_sm()
                                            .font_weight(FontWeight::MEDIUM)
                                            .child(format!("{}. {}", index + 1, provider.name))
                                            .child(if provider.enabled {
                                                badge::badge(BadgeVariant::Green, "Enabled")
                                            } else {
                                                badge::badge(BadgeVariant::Secondary, "Disabled")
                                            })
                                            .when(has("logs"), |el| el.child(badge::badge(BadgeVariant::Blue, "Logs")))
                                            .when(has("metrics"), |el| {
                                                el.child(badge::badge(BadgeVariant::Orange, "Metrics"))
                                            }),
                                    )
                                    .child(div().text_xs().text_color(color::muted_foreground()).child(type_label)),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .when(can_edit, |el| {
                                el.child(
                                    Button::new(("edit-telemetry-provider", index))
                                        .variant(Variant::Ghost)
                                        .size(Size::Icon)
                                        .on_click(self.open_dialog(Some(provider.telemetry_provider_id.clone()), cx))
                                        .child(icon(Lucide::SquarePen).size_3p5().text_color(color::primary())),
                                )
                            })
                            .when(can_delete, |el| {
                                el.child(
                                    Button::new(("delete-telemetry-provider", index))
                                        .variant(Variant::Ghost)
                                        .size(Size::Icon)
                                        .loading(is_removing)
                                        .on_click(move |_, window, cx| {
                                            let (this, id) = (this.clone(), delete_id.clone());
                                            dialog_action::confirm_destructive(
                                                window,
                                                cx,
                                                "Delete provider",
                                                "Are you sure you want to delete this provider? Every agent shipping to it is re-applied without it, and removed if nothing is left.",
                                                move |_, cx| {
                                                    let id = id.clone();
                                                    this.update(cx, |this, cx| this.remove(id, cx)).ok();
                                                },
                                            );
                                        })
                                        .when(!is_removing, |b| b.child(icon::trash_2().text_color(color::primary()))),
                                )
                            }),
                    ),
            )
    }
}

impl Render for ShowTelemetryProviders {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let permissions = session::session(cx).read(cx).permissions.clone();
        let can_create = permissions.can("telemetryProvider", "create");
        let can_delete = permissions.can("telemetryProvider", "delete");
        let min_h = window.viewport_size().height * 0.25;

        let content = match self.providers.clone() {
            None => div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .min_h(min_h)
                .text_sm()
                .text_color(color::muted_foreground())
                .child("Loading...")
                .child(ui::spinner("telemetry-loading")),
            Some(providers) if providers.is_empty() => div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .min_h(min_h)
                .child(icon(Lucide::ScrollText).size_8().text_color(color::muted_foreground()))
                .child(
                    div()
                        .text_base()
                        .text_center()
                        .text_color(color::muted_foreground())
                        .child("You don't have any provider configured"),
                )
                .when(can_create, |el| el.child(self.add_button("add-telemetry-provider-empty", cx))),
            Some(providers) => div()
                .flex()
                .flex_col()
                .gap_4()
                .min_h(min_h)
                .child(div().flex().flex_col().gap_4().rounded(radius::lg()).children(
                    providers
                        .iter()
                        .enumerate()
                        // `canEdit={permissions.telemetryProvider.create}`
                        .map(|(i, p)| self.provider_row(i, p, can_create, can_delete, cx)),
                ))
                .when(can_create, |el| {
                    el.child(
                        div()
                            .flex()
                            .flex_wrap()
                            .gap_2()
                            .w_full()
                            .justify_end()
                            .child(self.add_button("add-telemetry-provider", cx)),
                    )
                }),
        };

        div().w_full().child(
            card::card()
                .h_full()
                .bg(color::sidebar())
                .p_2p5()
                .w_full()
                .max_w(px(1024.))
                .mx_auto()
                .child(
                    card::inner()
                        .child(
                            card::card_header()
                                .child(card::icon_title(Lucide::ScrollText, "Logs & Metrics"))
                                .child(card::description(format!(
                                    "Ship container logs and host/container metrics to an external provider{}. Add one here, choose what it sends, then deploy the Vector agent on the servers below.",
                                    provider_list_label(&self.types)
                                ))),
                        )
                        .child(div().px_6().py_8().border_t_1().border_color(color::border()).child(content)),
                ),
        )
    }
}

#[cfg(test)]
mod tests {
    use dokploy_api::schema::telemetry_provider::AvailableType;

    use super::provider_list_label;

    #[test]
    fn list_label() {
        assert_eq!(provider_list_label(&[]), "");
        let types = ["Loki", "Datadog"].map(|label| AvailableType {
            label: label.into(),
            ..Default::default()
        });
        assert_eq!(provider_list_label(&types), " (Loki, Datadog)");
    }
}
