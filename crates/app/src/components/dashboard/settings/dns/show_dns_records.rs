//! ≈ `components/dashboard/settings/dns/show-dns-records.tsx`: táboa dos rexistros dunha
//! zona (filtro, tipo, orde e paxinación) co `DnsRecordPanel` ao lado para crear/editar.

use std::cmp::Ordering;

use dokploy_api::routers::dns_provider;
use dokploy_api::schema::dns_provider::{DNS_RECORD_TYPES, DnsProvider, DnsRecord, DnsZone, PROXIABLE_DNS_RECORD_TYPES};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::dns_record_panel::{DnsRecordPanel, PanelEvent, cloudflare_orange};
use super::dns_record_type_badge::dns_record_type_badge;
use crate::components::dashboard::project::form::error_message;
use crate::components::dashboard::settings::servers::ui::{self, fetch, with_tooltip};
use crate::components::dashboard::shared::form;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{self, Lucide, icon};
use crate::components::ui::select::{Select, SelectEvent};
use crate::components::ui::table::{self, Column, TableState, Width};
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::router::{self, Route, Settings};
use crate::utils::api::Remote;
use crate::utils::session;

/// `PAGE_SIZES`
const PAGE_SIZES: [usize; 4] = [10, 20, 50, 100];

/// Columnas ordenables: `type`, `name`, `content`, `ttl` e, en Cloudflare, `proxied`.
const COL_TYPE: usize = 0;
const COL_NAME: usize = 1;
const COL_CONTENT: usize = 2;
const COL_TTL: usize = 3;
const COL_PROXIED: usize = 4;

/// `filteredRecords`: tipo exacto e busca (sen maiúsculas) en nome, valor e tipo.
pub fn filter_records<'a>(records: &'a [DnsRecord], search: &str, type_filter: &str) -> Vec<&'a DnsRecord> {
    let query = search.trim().to_lowercase();
    records
        .iter()
        .filter(|r| type_filter == "all" || r.kind == type_filter)
        .filter(|r| {
            query.is_empty()
                || r.name.to_lowercase().contains(&query)
                || r.content.to_lowercase().contains(&query)
                || r.kind.to_lowercase().contains(&query)
        })
        .collect()
}

/// `availableTypes`: os tipos presentes, sen repetir e ordenados.
pub fn available_types(records: &[DnsRecord]) -> Vec<String> {
    let mut types: Vec<String> = records.iter().map(|r| r.kind.clone()).collect();
    types.sort();
    types.dedup();
    types
}

/// `getSortedRowModel` coa orde "auto" de tanstack (texto sen maiúsculas, números, booleanos).
pub fn compare(col: usize, a: &DnsRecord, b: &DnsRecord) -> Ordering {
    match col {
        COL_TYPE => a.kind.to_lowercase().cmp(&b.kind.to_lowercase()),
        COL_CONTENT => a.content.to_lowercase().cmp(&b.content.to_lowercase()),
        COL_TTL => a.ttl.cmp(&b.ttl),
        COL_PROXIED => a.proxied.unwrap_or(false).cmp(&b.proxied.unwrap_or(false)),
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()),
    }
}

/// Os tipos que o panel pode editar (`DNS_RECORD_TYPES`; p.ex. `SOA` non).
fn is_editable(kind: &str) -> bool {
    DNS_RECORD_TYPES.contains(&kind)
}

pub struct ShowDnsRecords {
    dns_provider_id: String,
    zone_id: String,
    provider: Option<DnsProvider>,
    zones: Vec<DnsZone>,
    records: Remote<Vec<DnsRecord>>,
    /// `isPanelOpen` + `editing` (o panel lembra o rexistro que edita).
    panel: Option<Entity<DnsRecordPanel>>,
    panel_open: bool,
    deleting_id: Option<String>,
    search: Entity<InputState>,
    type_filter: Entity<Select>,
    page_size: Entity<Select>,
    table: TableState,
    _panel_sub: Option<Subscription>,
    _subs: Vec<Subscription>,
}

impl ShowDnsRecords {
    pub fn new(dns_provider_id: String, zone_id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Filter records..."));
        let type_filter = cx.new(|_| Select::new("all", 144.).options([("all", "All types")]));
        let page_size = cx.new(|_| {
            Select::new("10", 80.)
                .small()
                .options(PAGE_SIZES.map(|s| (s.to_string(), s.to_string())))
        });
        let subs = vec![
            cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
            // `setSearch` + `resetToFirstPage()`
            cx.subscribe(&search, |this, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    this.table.page = 0;
                    cx.notify();
                }
            }),
            cx.subscribe(&type_filter, |this, _, _: &SelectEvent, cx| {
                this.table.page = 0;
                cx.notify();
            }),
            cx.subscribe(&page_size, |this, select, _: &SelectEvent, cx| {
                this.table.page_size = select.read(cx).value().parse().unwrap_or(10);
                this.table.page = 0;
                cx.notify();
            }),
            // `FocusShortcutInput`: Ctrl/Cmd+K enfoca o filtro se non se está escribindo noutro sitio.
            cx.observe_keystrokes(|this, e, window, cx| {
                let k = &e.keystroke;
                if k.key == "k" && (k.modifiers.control || k.modifiers.platform) && !window.has_focused_input(cx) {
                    this.search.update(cx, |s, cx| s.focus(window, cx));
                }
            }),
        ];

        let id = dns_provider_id.clone();
        fetch(cx, move |c| async move { dns_provider::one(&c, &id).await }, |this: &mut Self, r, _| {
            this.provider = r.ok();
        });
        let id = dns_provider_id.clone();
        fetch(cx, move |c| async move { dns_provider::list_zones(&c, &id).await }, |this: &mut Self, r, _| {
            this.zones = r.unwrap_or_default();
        });

        let mut this = Self {
            dns_provider_id,
            zone_id,
            provider: None,
            zones: Vec::new(),
            records: Remote::Loading,
            panel: None,
            panel_open: false,
            deleting_id: None,
            search,
            type_filter,
            page_size,
            table: TableState::new(Some((COL_NAME, false)), 10),
            _panel_sub: None,
            _subs: subs,
        };
        this.refetch(cx);
        this
    }

    /// `utils.dnsProvider.listRecords.invalidate({ dnsProviderId, zoneId })`
    fn refetch(&mut self, cx: &mut Context<Self>) {
        let (id, zone) = (self.dns_provider_id.clone(), self.zone_id.clone());
        fetch(
            cx,
            move |c| async move { dns_provider::list_records(&c, &id, &zone).await },
            |this: &mut Self, r, cx| {
                this.records = match r {
                    Ok(records) => {
                        let options: Vec<(String, String)> = std::iter::once(("all".to_string(), "All types".to_string()))
                            .chain(available_types(&records).into_iter().map(|t| (t.clone(), t)))
                            .collect();
                        this.type_filter.update(cx, |s, cx| s.set_options(options, cx));
                        Remote::Ready(records)
                    }
                    Err(err) => Remote::Failed(error_message(&err).into()),
                };
            },
        );
    }

    fn zone_name(&self) -> String {
        self.zones
            .iter()
            .find(|z| z.id == self.zone_id)
            .map(|z| z.name.clone())
            .unwrap_or_default()
    }

    fn is_cloudflare(&self) -> bool {
        self.provider.as_ref().is_some_and(|p| p.provider_type == "cloudflare")
    }

    /// `setEditing(record); setIsPanelOpen(true)` (con `null`, un rexistro novo).
    fn open_panel(&mut self, record: Option<DnsRecord>, window: &mut Window, cx: &mut Context<Self>) {
        let (id, zone, zone_name) = (self.dns_provider_id.clone(), self.zone_id.clone(), self.zone_name());
        let panel = cx.new(|cx| DnsRecordPanel::new(id, zone, zone_name, record, window, cx));
        self._panel_sub = Some(cx.subscribe(&panel, |this, _, e: &PanelEvent, cx| {
            if matches!(e, PanelEvent::Saved) {
                this.refetch(cx);
            }
            this.panel_open = false;
            cx.notify();
        }));
        self.panel = Some(panel);
        self.panel_open = true;
        cx.notify();
    }

    fn delete(&mut self, record_id: String, cx: &mut Context<Self>) {
        self.deleting_id = Some(record_id.clone());
        let (id, zone, rid) = (self.dns_provider_id.clone(), self.zone_id.clone(), record_id.clone());
        fetch(
            cx,
            move |c| async move { dns_provider::delete_record(&c, &id, &zone, &rid).await },
            move |this: &mut Self, r, cx| {
                this.deleting_id = None;
                match r {
                    Ok(()) => {
                        sonner::success("Record deleted", None, cx);
                        this.refetch(cx);
                        let editing = this.panel.as_ref().and_then(|p| p.read(cx).record_id().map(str::to_string));
                        if editing.as_deref() == Some(record_id.as_str()) {
                            this.panel_open = false;
                        }
                    }
                    Err(_) => {
                        sonner::error("Error deleting the record", cx);
                    }
                }
            },
        );
        cx.notify();
    }

    fn columns(&self) -> Vec<Column> {
        let mut cols = vec![
            Column::new("Type", Width::Fixed(112.)),
            Column::new("Name", Width::Flex(1.)),
            Column::new("Value", Width::Flex(1.4)),
            Column::new("TTL", Width::Fixed(96.)),
        ];
        if self.is_cloudflare() {
            cols.push(Column::new("Proxy", Width::Fixed(104.)));
        }
        cols.push(Column::plain("", Width::Fixed(96.)).right());
        cols
    }

    fn actions(&self, index: usize, record: &DnsRecord, can_write: bool, can_delete: bool, cx: &mut Context<Self>) -> Div {
        let editable = is_editable(&record.kind);
        let deleting = self.deleting_id.as_deref() == Some(record.id.as_str());
        let this = cx.entity().downgrade();
        let edit_record = record.clone();
        let edit_this = this.clone();
        let (delete_id, description): (String, SharedString) = (
            record.id.clone(),
            format!(
                "Delete the {} record \"{}\"? This removes it from the DNS provider, not just from Dokploy.",
                record.kind, record.name
            )
            .into(),
        );
        div()
            .flex()
            .items_center()
            .justify_end()
            .gap_1()
            .when(can_write && editable, |el| {
                el.child(with_tooltip(
                    ("dns-record-edit-tip", index),
                    "Edit record",
                    Button::new(("dns-record-edit", index))
                        .variant(Variant::Ghost)
                        .size(Size::IconSm)
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            let record = edit_record.clone();
                            edit_this.update(cx, |this, cx| this.open_panel(Some(record), window, cx)).ok();
                        })
                        .child(icon(Lucide::SquarePen).text_color(color::muted_foreground())),
                ))
            })
            .when(can_delete, |el| {
                el.child(with_tooltip(
                    ("dns-record-delete-tip", index),
                    "Delete record",
                    Button::new(("dns-record-delete", index))
                        .variant(Variant::Ghost)
                        .size(Size::IconSm)
                        .loading(deleting)
                        .on_click(move |_, window, cx| {
                            cx.stop_propagation();
                            let (this, id) = (this.clone(), delete_id.clone());
                            dialog_action::confirm_destructive(window, cx, "Delete Record", description.clone(), move |_, cx| {
                                let id = id.clone();
                                this.update(cx, |this, cx| this.delete(id, cx)).ok();
                            });
                        })
                        .when(!deleting, |b| b.child(icon::trash_2().text_color(color::muted_foreground()))),
                ))
            })
    }

    fn cells(&self, index: usize, r: &DnsRecord, can_write: bool, can_delete: bool, cx: &mut Context<Self>) -> Vec<AnyElement> {
        let mut cells = vec![
            dns_record_type_badge(&r.kind).into_any_element(),
            div()
                .min_w_0()
                .truncate()
                .font_weight(FontWeight::MEDIUM)
                .child(r.name.clone())
                .into_any_element(),
            div()
                .min_w_0()
                .truncate()
                .font_family("monospace")
                .text_xs()
                .text_color(color::muted_foreground())
                .child(r.content.clone())
                .into_any_element(),
            div()
                .text_xs()
                .text_color(color::muted_foreground())
                .child(if r.ttl == 1 { "Auto".to_string() } else { r.ttl.to_string() })
                .into_any_element(),
        ];
        if self.is_cloudflare() {
            let cell = if PROXIABLE_DNS_RECORD_TYPES.contains(&r.kind.as_str()) {
                let proxied = r.proxied.unwrap_or(false);
                let glyph = if proxied {
                    icon(Lucide::Cloud).text_color(cloudflare_orange())
                } else {
                    icon(Lucide::CloudOff).text_color(color::muted_foreground())
                };
                with_tooltip(("dns-proxy-tip", index), if proxied { "Proxied" } else { "DNS only" }, glyph)
                    .into_any_element()
            } else {
                div().into_any_element()
            };
            cells.push(cell);
        }
        cells.push(self.actions(index, r, can_write, can_delete, cx).into_any_element());
        cells
    }

    fn records_view(&mut self, records: &[DnsRecord], can_write: bool, can_delete: bool, cx: &mut Context<Self>) -> Div {
        let search = self.search.read(cx).value().to_string();
        let type_filter = self.type_filter.read(cx).value().to_string();
        let mut filtered = filter_records(records, &search, &type_filter);
        let total = filtered.len();
        self.table.sort(&mut filtered, |c, a, b| compare(c, a, b));
        let range = self.table.range(total);
        let page_count = self.table.page_count(total);
        let page = self.table.page;
        let columns = self.columns();
        let editing_id = self
            .panel
            .as_ref()
            .filter(|_| self.panel_open)
            .and_then(|p| p.read(cx).record_id().map(str::to_string));

        let this = cx.entity().downgrade();
        let header = table::sortable_header(&columns, move |col, _, cx| {
            let col = *col;
            this.update(cx, |this, cx| {
                this.table.toggle_sort(col);
                cx.notify();
            })
            .ok();
        })
        .bg(color::alpha(color::muted(), 0.4));

        let page_records: Vec<DnsRecord> = filtered[range].iter().map(|r| (*r).clone()).collect();
        let body: Vec<AnyElement> = if page_records.is_empty() {
            vec![table::message_row("No records match your filters.").into_any_element()]
        } else {
            let last = page_records.len() - 1;
            page_records
                .iter()
                .enumerate()
                .map(|(i, r)| {
                    let clickable = can_write && is_editable(&r.kind);
                    let selected = editing_id.as_deref() == Some(r.id.as_str());
                    let cells = self.cells(i, r, can_write, can_delete, cx);
                    let record = r.clone();
                    let this = cx.entity().downgrade();
                    table::data_row(("dns-record", i), &columns, cells, i == last)
                        .when(selected, |el| el.bg(color::muted()))
                        .when(clickable, |el| {
                            el.cursor_pointer().on_click(move |_, window, cx| {
                                let record = record.clone();
                                this.update(cx, |this, cx| this.open_panel(Some(record), window, cx)).ok();
                            })
                        })
                        .into_any_element()
                })
                .collect()
        };

        let this = cx.entity().downgrade();
        let (prev_this, next_this) = (this.clone(), this);
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .gap_2()
                    .child(
                        div()
                            .relative()
                            .flex_1()
                            .min_w(px(208.))
                            .child(form::input(&self.search).pr_10())
                            .child(
                                div()
                                    .absolute()
                                    .top_0()
                                    .bottom_0()
                                    .right_3()
                                    .flex()
                                    .items_center()
                                    .child(icon(Lucide::Search).text_color(color::muted_foreground())),
                            ),
                    )
                    .child(self.type_filter.clone())
                    .child(
                        div()
                            .ml_auto()
                            .text_xs()
                            .text_color(color::muted_foreground())
                            .child(format!("{total} of {}", records.len())),
                    ),
            )
            .child(
                div()
                    .overflow_hidden()
                    .rounded(radius::lg())
                    .child(table::data_table(header, body).rounded(radius::lg())),
            )
            .child(
                div()
                    .flex()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .child(div().text_sm().text_color(color::muted_foreground()).child("Rows per page"))
                            .child(self.page_size.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_4()
                            .child(
                                div()
                                    .text_sm()
                                    .text_color(color::muted_foreground())
                                    .child(format!("Page {} of {page_count}", page + 1)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .child(
                                        Button::new("dns-records-prev")
                                            .variant(Variant::Outline)
                                            .size(Size::Sm)
                                            .disabled(page == 0)
                                            .on_click(move |_, _, cx| {
                                                prev_this
                                                    .update(cx, |this, cx| {
                                                        this.table.page = this.table.page.saturating_sub(1);
                                                        cx.notify();
                                                    })
                                                    .ok();
                                            })
                                            .child("Previous"),
                                    )
                                    .child(
                                        Button::new("dns-records-next")
                                            .variant(Variant::Outline)
                                            .size(Size::Sm)
                                            .disabled(page + 1 >= page_count)
                                            .on_click(move |_, _, cx| {
                                                next_this
                                                    .update(cx, |this, cx| {
                                                        this.table.page += 1;
                                                        cx.notify();
                                                    })
                                                    .ok();
                                            })
                                            .child("Next"),
                                    ),
                            ),
                    ),
            )
    }
}

impl Render for ShowDnsRecords {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let permissions = session::session(cx).read(cx).permissions.clone();
        let can_write = permissions.can("dnsProvider", "update");
        let can_delete = permissions.can("dnsProvider", "delete");
        let viewport = window.viewport_size();
        let zone_name = self.zone_name();
        let provider_name = self.provider.as_ref().map(|p| p.name.clone());

        let (error, main) = match &self.records {
            Remote::Loading => (
                None,
                div()
                    .flex()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .min_h(viewport.height * 0.45)
                    .text_sm()
                    .text_color(color::muted_foreground())
                    .child("Loading...")
                    .child(ui::spinner("dns-records-loading")),
            ),
            Remote::Failed(e) => (Some(e.clone()), div()),
            Remote::Ready(records) if records.is_empty() => (
                None,
                card::empty(
                    Lucide::ListTree,
                    "No records in this zone",
                    "Add an A or CNAME record to point this domain at one of your servers.",
                    viewport.height * 0.45,
                ),
            ),
            Remote::Ready(records) => {
                let records = records.clone();
                (None, self.records_view(&records, can_write, can_delete, cx))
            }
        };

        // `flex flex-col-reverse gap-4 lg:flex-row`: en ventás estreitas o panel vai enriba.
        let wide = f32::from(viewport.width) >= 1024.;
        let panel = self
            .panel
            .clone()
            .filter(|_| self.panel_open && can_write)
            .map(|p| div().flex_none().when(wide, |el| el.w(px(380.))).child(p));
        let main = div().flex().flex_col().flex_1().min_w_0().gap_4().child(main);
        let body = if wide {
            div().flex().items_start().gap_4().child(main).children(panel)
        } else {
            div().flex().flex_col().gap_4().children(panel).child(main)
        };

        let back = Route::Settings(Settings::DnsProvider {
            dns_provider_id: self.dns_provider_id.clone(),
        });
        let add_button = can_write.then(|| {
            Button::new("add-dns-record")
                .on_click(cx.listener(|this, _, window, cx| this.open_panel(None, window, cx)))
                .child(icon(Lucide::Plus))
                .child("Add Record")
        });

        div().w_full().child(
            card::card().h_full().bg(color::sidebar()).p_2p5().child(
                card::inner()
                    .child(
                        div()
                            .flex()
                            .flex_wrap()
                            .items_center()
                            .justify_between()
                            .gap_4()
                            .p_6()
                            .child(
                                div()
                                    .flex()
                                    .flex_1()
                                    .items_center()
                                    .gap_3()
                                    .child(
                                        Button::new("dns-records-back")
                                            .variant(Variant::Ghost)
                                            .size(Size::Icon)
                                            .on_click(move |_, window, cx| router::navigate(back.clone(), window, cx))
                                            .child(icon(Lucide::ArrowLeft)),
                                    )
                                    .child(
                                        div()
                                            .flex()
                                            .flex_col()
                                            .flex_1()
                                            .gap_1p5()
                                            .child(card::title_xl(if zone_name.is_empty() {
                                                "DNS records".to_string()
                                            } else {
                                                zone_name
                                            }))
                                            .child(card::description(format!(
                                                "Records managed through {}. Changes are written straight to the provider.",
                                                provider_name.unwrap_or_else(|| "this provider".into())
                                            ))),
                                    ),
                            )
                            .children(add_button),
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
                            .child(body),
                    ),
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use std::cmp::Ordering;

    use dokploy_api::schema::dns_provider::DnsRecord;

    use super::{COL_NAME, COL_TTL, available_types, compare, filter_records};

    fn rec(kind: &str, name: &str, content: &str, ttl: i64) -> DnsRecord {
        DnsRecord {
            id: format!("{kind}-{name}"),
            kind: kind.into(),
            name: name.into(),
            content: content.into(),
            ttl,
            proxied: None,
        }
    }

    #[test]
    fn filters_and_types() {
        let records = vec![
            rec("A", "app.example.com", "203.0.113.10", 1),
            rec("TXT", "example.com", "v=spf1 ~all", 300),
            rec("A", "API.example.com", "203.0.113.11", 300),
        ];
        assert_eq!(filter_records(&records, "", "all").len(), 3);
        assert_eq!(filter_records(&records, "", "A").len(), 2);
        assert_eq!(filter_records(&records, " api ", "all").len(), 1);
        assert_eq!(filter_records(&records, "spf", "all").len(), 1);
        assert_eq!(filter_records(&records, "txt", "A").len(), 0);
        assert_eq!(available_types(&records), vec!["A", "TXT"]);
        assert_eq!(compare(COL_NAME, &records[2], &records[0]), Ordering::Less);
        assert_eq!(compare(COL_TTL, &records[0], &records[1]), Ordering::Less);
    }
}
