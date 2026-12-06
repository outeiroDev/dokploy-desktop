//! ≈ `components/proprietary/audit-logs/show-audit-logs.tsx`: `ShowAuditLogs` (tarxeta con
//! `EnterpriseFeatureGate`) e `AuditLogsContent` (paxinación, filtros con debounce e
//! `auditLog.all`).

use std::time::Duration;

use dokploy_api::routers::proprietary::audit_log::{self, Page};
use gpui_kit::*;

use super::data_table::{DataTable, DataTableEvent};
use crate::components::proprietary::enterprise_feature_gate::{self, LockedProps};
use crate::components::ui::card;
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::color;
use crate::utils::api;

pub struct AuditLogsContent {
    table: Entity<DataTable>,
    page_index: usize,
    page_size: usize,
    /// `debouncedText` (`userEmail`, `resourceName`).
    debounced: (String, String),
    _debounce: Option<Task<()>>,
    _query: Option<Task<()>>,
    _subs: Vec<Subscription>,
}

impl AuditLogsContent {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let page_size = 50;
        let table = cx.new(|cx| DataTable::new(page_size, window, cx));
        let subs = vec![cx.subscribe(&table, |this, _, event: &DataTableEvent, cx| match event {
            // `handleFilterChange`: os textos van con debounce; o resto volve á páxina 0.
            DataTableEvent::Filter { text: true } => this.debounce_text(cx),
            DataTableEvent::Filter { text: false } => {
                this.page_index = 0;
                this.refetch(cx);
            }
            DataTableEvent::Page(page) => {
                this.page_index = *page;
                this.refetch(cx);
            }
            // `handlePageSizeChange`
            DataTableEvent::PageSize(size) => {
                this.page_size = *size;
                this.page_index = 0;
                this.refetch(cx);
            }
        })];
        let mut this = Self {
            table,
            page_index: 0,
            page_size,
            debounced: Default::default(),
            _debounce: None,
            _query: None,
            _subs: subs,
        };
        this.refetch(cx);
        this
    }

    /// `useEffect(..., [filters.userEmail, filters.resourceName])` cun `setTimeout` de 400 ms.
    fn debounce_text(&mut self, cx: &mut Context<Self>) {
        self._debounce = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(400)).await;
            this.update(cx, |this, cx| {
                let filters = this.table.read(cx).filters(cx);
                this.debounced = (filters.user_email, filters.resource_name);
                this.page_index = 0;
                this.refetch(cx);
            })
            .ok();
        }));
    }

    /// `api.auditLog.all.useQuery({ ...appliedFilters, limit, offset })`
    fn refetch(&mut self, cx: &mut Context<Self>) {
        let applied = self.table.read(cx).filters(cx).applied(&self.debounced.0, &self.debounced.1);
        let (page_index, page_size) = (self.page_index, self.page_size);
        self.table.update(cx, |t, cx| {
            t.set_props(Vec::new(), 0, None, page_index, page_size, applied.clone(), true, cx)
        });
        let filters = applied.clone();
        let request = api::call(cx, move |c| async move {
            audit_log::all(&c, &filters, page_size, page_index * page_size).await
        });
        // Ao substituír a tarefa, a resposta dunha query anterior descártase.
        self._query = Some(cx.spawn(async move |this, cx| {
            let page: Page = request.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                this.table.update(cx, |t, cx| {
                    t.set_props(page.logs, page.total, page.export_limit, page_index, page_size, applied, false, cx)
                });
            })
            .ok();
        }));
    }
}

impl Render for AuditLogsContent {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        self.table.clone()
    }
}

pub struct ShowAuditLogs {
    /// `haveValidLicenseKey` (`None` mentres carga).
    have_valid_license: Option<bool>,
    content: Option<Entity<AuditLogsContent>>,
}

impl ShowAuditLogs {
    pub fn new(cx: &mut Context<Self>) -> Self {
        enterprise_feature_gate::fetch_license(cx, |this: &mut Self, valid| this.have_valid_license = Some(valid));
        Self {
            have_valid_license: None,
            content: None,
        }
    }
}

impl Render for ShowAuditLogs {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.have_valid_license == Some(true) && self.content.is_none() {
            self.content = Some(cx.new(|cx| AuditLogsContent::new(window, cx)));
        }
        let content = self.content.clone();
        let locked = LockedProps {
            title: "Audit Logs",
            description: "Get full visibility into every action performed across your organization. Audit logs are available as part of Dokploy Enterprise.",
            cta_label: "Manage License",
        };
        let gated = enterprise_feature_gate::gate("audit-logs-gate", self.have_valid_license, locked, window, || {
            div()
                .flex()
                .flex_col()
                .child(
                    card::card_header()
                        .child(
                            div()
                                .flex()
                                .flex_row()
                                .items_center()
                                .gap_2()
                                .text_xl()
                                .font_weight(FontWeight::MEDIUM)
                                .child(icon(Lucide::ClipboardList).size_5().text_color(color::muted_foreground()))
                                .child("Audit Logs"),
                        )
                        .child(card::description("Track all actions performed by members in your organization.")),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .px_6()
                        .py_8()
                        .border_t_1()
                        .border_color(color::border())
                        .children(content),
                )
                .into_any_element()
        });
        // `Card className="h-full bg-sidebar p-1.5 sm:p-2.5 rounded-xl max-w-6xl w-full mx-auto"`
        div()
            .w_full()
            .child(card::sidebar_card().h_full().max_w(rems(72.)).mx_auto().child(card::inner().child(gated)))
    }
}
