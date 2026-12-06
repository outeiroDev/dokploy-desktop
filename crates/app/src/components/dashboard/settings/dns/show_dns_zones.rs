//! ≈ `components/dashboard/settings/dns/show-dns-zones.tsx`: os dominios (zonas) que
//! alcanzan as credenciais dun provedor, cada un co seu número de rexistros
//! (`RecordCount`, unha `listRecords` por zona coma en Dokploy).

use std::collections::HashMap;

use dokploy_api::routers::dns_provider;
use dokploy_api::schema::dns_provider::DnsZone;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::project::form::error_message;
use crate::components::dashboard::settings::servers::ui::{self, fetch};
use crate::components::layouts::side;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::card;
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};
use crate::router::{self, Route, Settings};
use crate::utils::api::Remote;

/// Columnas de `grid-cols-[repeat(auto-fill,minmax(min,1fr))]` nun ancho `width`.
pub fn auto_fill_cols(width: f32, min: f32, gap: f32) -> usize {
    (((width + gap) / (min + gap)).floor() as usize).max(1)
}

/// `RecordCount`: "No records" / "1 record" / "N records".
pub fn record_count_label(count: usize) -> String {
    match count {
        0 => "No records".into(),
        1 => "1 record".into(),
        n => format!("{n} records"),
    }
}

pub struct ShowDnsZones {
    dns_provider_id: String,
    /// `provider?.name` (`dnsProvider.one`).
    provider_name: Option<String>,
    zones: Remote<Vec<DnsZone>>,
    /// `RecordCount` de cada zona (`dnsProvider.listRecords`).
    counts: HashMap<String, Remote<usize>>,
}

impl ShowDnsZones {
    pub fn new(dns_provider_id: String, cx: &mut Context<Self>) -> Self {
        let id = dns_provider_id.clone();
        fetch(cx, move |c| async move { dns_provider::one(&c, &id).await }, |this: &mut Self, r, _| {
            this.provider_name = r.ok().map(|p| p.name);
        });
        let id = dns_provider_id.clone();
        fetch(cx, move |c| async move { dns_provider::list_zones(&c, &id).await }, |this: &mut Self, r, cx| {
            if let Ok(zones) = &r {
                for zone in zones {
                    this.load_count(zone.id.clone(), cx);
                }
            }
            this.zones = match r {
                Ok(zones) => Remote::Ready(zones),
                Err(err) => Remote::Failed(error_message(&err).into()),
            };
        });
        Self {
            dns_provider_id,
            provider_name: None,
            zones: Remote::Loading,
            counts: HashMap::new(),
        }
    }

    fn load_count(&mut self, zone_id: String, cx: &mut Context<Self>) {
        self.counts.insert(zone_id.clone(), Remote::Loading);
        let id = self.dns_provider_id.clone();
        let zone = zone_id.clone();
        fetch(
            cx,
            move |c| async move { dns_provider::list_records(&c, &id, &zone).await },
            move |this: &mut Self, r, _| {
                this.counts.insert(zone_id, r.map(|records| records.len()).into());
            },
        );
    }

    fn record_count(&self, zone_id: &str, index: usize) -> AnyElement {
        match self.counts.get(zone_id) {
            Some(Remote::Ready(n)) => div()
                .text_xs()
                .text_color(color::muted_foreground())
                .child(record_count_label(*n))
                .into_any_element(),
            Some(Remote::Failed(_)) => div()
                .text_xs()
                .text_color(color::muted_foreground())
                .child("Records unavailable")
                .into_any_element(),
            _ => ui::spin(("zone-count", index), icon(Lucide::LoaderCircle).text_color(color::muted_foreground()))
                .into_any_element(),
        }
    }

    fn zone_card(&self, index: usize, zone: &DnsZone) -> Stateful<Div> {
        let route = Route::Settings(Settings::DnsZone {
            dns_provider_id: self.dns_provider_id.clone(),
            zone_id: zone.id.clone(),
        });
        // `group flex flex-col justify-between gap-6 rounded-xl border p-4 hover:bg-muted/40`
        div()
            .id(("dns-zone", index))
            .group("dns-zone")
            .flex()
            .flex_col()
            .justify_between()
            .gap_6()
            .h_full()
            .p_4()
            .rounded(radius::xl())
            .border_1()
            .border_color(color::border())
            .bg(color::background())
            .cursor_pointer()
            .hover(|s| {
                s.border_color(color::alpha(color::foreground(), 0.2))
                    .bg(color::alpha(color::muted(), 0.4))
            })
            .on_click(move |_, window, cx| router::navigate(route.clone(), window, cx))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_3()
                    .child(
                        div()
                            .flex()
                            .flex_none()
                            .items_center()
                            .justify_center()
                            .size_9()
                            .rounded(radius::lg())
                            .bg(color::muted())
                            .text_color(color::muted_foreground())
                            .group_hover("dns-zone", |s| s.text_color(color::foreground()))
                            .child(icon(Lucide::Globe)),
                    )
                    .child(
                        div()
                            .flex_1()
                            .min_w_0()
                            .truncate()
                            .pt_2()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .child(zone.name.clone()),
                    ),
            )
            .child(
                div()
                    .flex()
                    .min_h_4()
                    .items_center()
                    .justify_end()
                    .child(self.record_count(&zone.id, index)),
            )
    }
}

impl Render for ShowDnsZones {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let error = match &self.zones {
            Remote::Failed(e) => Some(e.clone()),
            _ => None,
        };

        let content = match &self.zones {
            Remote::Loading => div()
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .gap_2()
                .text_sm()
                .text_color(color::muted_foreground())
                .child("Loading...")
                .child(ui::spinner("dns-zones-loading")),
            Remote::Ready(zones) if zones.is_empty() => card::empty(
                Lucide::Globe,
                "No domains found",
                "These credentials can't reach any zone. Check that the token has access to at least one domain.",
                viewport.height * 0.45,
            ),
            Remote::Ready(zones) => {
                // Ancho da grella: ventá − menú − `p-4` do layout, ata `max-w-5xl`, − `p-2.5` − `px-6`.
                let sidebar = if router::sidebar_collapsed(cx) { side::width_collapsed() } else { side::width() };
                let grid_w = f32::from(viewport.width - sidebar).min(1024. + 32.) - 32. - 20. - 48.;
                let cols = auto_fill_cols(grid_w, 260., 16.);
                let mut rows: Vec<AnyElement> = Vec::new();
                for (r, chunk) in zones.chunks(cols).enumerate() {
                    let mut cells: Vec<AnyElement> = chunk
                        .iter()
                        .enumerate()
                        .map(|(c, z)| div().flex_1().min_w_0().child(self.zone_card(r * cols + c, z)).into_any_element())
                        .collect();
                    while cells.len() < cols {
                        cells.push(div().flex_1().min_w_0().into_any_element());
                    }
                    rows.push(div().flex().gap_4().children(cells).into_any_element());
                }
                div().flex().flex_col().gap_4().children(rows)
            }
            Remote::Failed(_) => div(),
        };

        div().w_full().max_w(px(1024.)).mx_auto().child(
            card::card().h_full().bg(color::sidebar()).p_2p5().child(
                card::inner()
                    .child(
                        div().flex().flex_wrap().items_center().justify_between().gap_4().p_6().child(
                            div()
                                .flex()
                                .flex_1()
                                .items_center()
                                .gap_3()
                                .child(
                                    Button::new("dns-zones-back")
                                        .variant(Variant::Ghost)
                                        .size(Size::Icon)
                                        .on_click(|_, window, cx| {
                                            router::navigate(Route::Settings(Settings::Dns), window, cx)
                                        })
                                        .child(icon(Lucide::ArrowLeft)),
                                )
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .flex_1()
                                        .gap_1p5()
                                        .child(card::title_xl(
                                            self.provider_name.clone().unwrap_or_else(|| "Domains".into()),
                                        ))
                                        .child(card::description(
                                            "Domains this provider's credentials can manage. Open one to see and edit its DNS records.",
                                        )),
                                ),
                        ),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .min_h(viewport.height * 0.6)
                            .px_6()
                            .py_8()
                            .border_t_1()
                            .border_color(color::border())
                            .when_some(error, |el, e| el.child(alert_block(AlertType::Error, e)))
                            .child(content),
                    ),
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{auto_fill_cols, record_count_label};

    #[test]
    fn grid_and_counts() {
        assert_eq!(auto_fill_cols(100., 260., 16.), 1);
        assert_eq!(auto_fill_cols(536., 260., 16.), 2);
        assert_eq!(auto_fill_cols(812., 260., 16.), 3);
        assert_eq!(record_count_label(0), "No records");
        assert_eq!(record_count_label(1), "1 record");
        assert_eq!(record_count_label(12), "12 records");
    }
}
