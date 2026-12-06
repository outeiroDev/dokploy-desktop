//! ≈ `components/proprietary/audit-logs/export-audit-logs.tsx`: menú "Export" (CSV, TSV,
//! JSON) cos filtros aplicados. A descarga do navegador é aquí o diálogo de gardar.

use chrono::Local;
use dokploy_api::routers::proprietary::audit_log::{self, AuditLog, Filters};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Map, Value};

use crate::components::dashboard::settings::servers::ui::{self, locale_number};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::dropdown_menu::{self, Entry};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::color;
use crate::utils::api;

/// `EXPORT_FIELDS`
const EXPORT_FIELDS: [&str; 10] = [
    "id",
    "createdAt",
    "userId",
    "userEmail",
    "userRole",
    "action",
    "resourceType",
    "resourceId",
    "resourceName",
    "metadata",
];

/// `FORMULA_GUARDED_FIELDS`: só o texto que controla o usuario (os IDs poden empezar por "-").
const FORMULA_GUARDED_FIELDS: [&str; 4] = ["userEmail", "userRole", "resourceName", "metadata"];

fn field(log: &AuditLog, name: &str) -> Option<String> {
    match name {
        "id" => Some(log.id.clone()),
        "createdAt" => Some(log.created_at.clone()),
        "userId" => log.user_id.clone(),
        "userEmail" => Some(log.user_email.clone()),
        "userRole" => Some(log.user_role.clone()),
        "action" => Some(log.action.clone()),
        "resourceType" => Some(log.resource_type.clone()),
        "resourceId" => log.resource_id.clone(),
        "resourceName" => log.resource_name.clone(),
        "metadata" => log.metadata.clone(),
        _ => None,
    }
}

/// `toDelimited`: cabeceira + filas con `\r\n`, BOM para Excel e protección de fórmulas.
pub fn to_delimited(logs: &[AuditLog], delimiter: char) -> String {
    let escape = |name: &str, raw: String| {
        // `FORMULA_PREFIX = /^[=+\-@\t\r]/`
        let value = if FORMULA_GUARDED_FIELDS.contains(&name) && raw.starts_with(['=', '+', '-', '@', '\t', '\r']) {
            format!("'{raw}")
        } else {
            raw
        };
        if value.contains(delimiter) || value.contains(['"', '\r', '\n']) {
            format!("\"{}\"", value.replace('"', "\"\""))
        } else {
            value
        }
    };
    let sep = delimiter.to_string();
    let mut lines = vec![EXPORT_FIELDS.join(&sep)];
    lines.extend(logs.iter().map(|log| {
        EXPORT_FIELDS
            .iter()
            .map(|f| escape(f, field(log, f).unwrap_or_default()))
            .collect::<Vec<_>>()
            .join(&sep)
    }));
    format!("\u{FEFF}{}", lines.join("\r\n"))
}

/// `toJson`: os campos de `EXPORT_FIELDS` coa `metadata` xa parseada.
pub fn to_json(logs: &[AuditLog]) -> String {
    let rows: Vec<Value> = logs
        .iter()
        .map(|log| {
            let mut row = Map::new();
            for f in EXPORT_FIELDS {
                row.insert(f.into(), field(log, f).map(Value::String).unwrap_or(Value::Null));
            }
            // `parseMetadata`: `null`, o JSON parseado ou o texto tal cal.
            let metadata = match log.metadata.as_deref().filter(|m| !m.is_empty()) {
                None => Value::Null,
                Some(m) => serde_json::from_str(m).unwrap_or_else(|_| Value::String(m.into())),
            };
            row.insert("metadata".into(), metadata);
            Value::Object(row)
        })
        .collect();
    serde_json::to_string_pretty(&rows).unwrap_or_default()
}

/// `EXPORT_FORMATS`
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Format {
    Csv,
    Tsv,
    Json,
}

impl Format {
    const ALL: [Format; 3] = [Format::Csv, Format::Tsv, Format::Json];

    fn extension(self) -> &'static str {
        match self {
            Format::Csv => "csv",
            Format::Tsv => "tsv",
            Format::Json => "json",
        }
    }

    fn label(self) -> &'static str {
        match self {
            Format::Csv => "CSV",
            Format::Tsv => "TSV",
            Format::Json => "JSON",
        }
    }

    fn description(self) -> &'static str {
        match self {
            Format::Csv => "Excel, Google Sheets, Numbers",
            Format::Tsv => "Tab-separated values",
            Format::Json => "Full records with parsed metadata",
        }
    }

    fn icon(self) -> Lucide {
        match self {
            Format::Csv => Lucide::FileSpreadsheet,
            Format::Tsv => Lucide::FileText,
            Format::Json => Lucide::FileBraces,
        }
    }

    pub fn build(self, logs: &[AuditLog]) -> String {
        match self {
            Format::Csv => to_delimited(logs, ','),
            Format::Tsv => to_delimited(logs, '\t'),
            Format::Json => to_json(logs),
        }
    }
}

fn entries(n: usize) -> &'static str {
    if n == 1 { "entry" } else { "entries" }
}

/// Texto do `DropdownMenuLabel` ("Export N entries" + `scopeNote`).
pub fn scope(filters: &Filters, total: usize, export_limit: Option<usize>) -> (String, String) {
    let capped = export_limit.filter(|limit| total > *limit);
    let count = capped.unwrap_or(total);
    let note = match capped {
        Some(limit) => format!(
            "Only the newest {} of {} entries are included. Narrow the filters or date range to export older ones.",
            locale_number(limit as i64),
            locale_number(total as i64)
        ),
        None if filters.any() => "Only entries matching your current filters are included.".into(),
        None => "No filters applied, so all entries are included.".into(),
    };
    (format!("Export {} {}", locale_number(count as i64), entries(count)), note)
}

pub struct ExportAuditLogs {
    filters: Filters,
    total: usize,
    export_limit: Option<usize>,
    is_exporting: bool,
}

impl ExportAuditLogs {
    pub fn new() -> Self {
        Self {
            filters: Filters::default(),
            total: 0,
            export_limit: None,
            is_exporting: false,
        }
    }

    /// As props (`filters`, `total`, `exportLimit`) que pasa a táboa.
    pub fn set_props(&mut self, filters: Filters, total: usize, export_limit: Option<usize>, cx: &mut Context<Self>) {
        self.filters = filters;
        self.total = total;
        self.export_limit = export_limit;
        cx.notify();
    }

    /// `handleExport(exportFormat)`
    fn handle_export(&mut self, format: Format, cx: &mut Context<Self>) {
        self.is_exporting = true;
        cx.notify();
        let filters = self.filters.clone();
        let request = api::call(cx, move |c| async move { audit_log::export(&c, &filters).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            let finish = |cx: &mut AsyncApp| {
                this.update(cx, |this, cx| {
                    this.is_exporting = false;
                    cx.notify();
                })
                .ok();
            };
            let export = match result {
                Ok(export) => export,
                Err(err) => {
                    cx.update(|cx| {
                        sonner::error_with("Failed to export audit logs", Some(ui::message(&err)), cx);
                    });
                    finish(cx);
                    return;
                }
            };
            let content = format.build(&export.logs);
            let filename = format!("audit-logs-{}.{}", Local::now().format("%Y%m%d-%H%M%S"), format.extension());
            let dir = std::env::var_os("HOME").map(std::path::PathBuf::from).unwrap_or_default().join("Downloads");
            let receiver = cx.update(|cx| cx.prompt_for_new_path(&dir, Some(&filename)));
            if let Ok(Ok(Some(path))) = receiver.await {
                let written = std::fs::write(path, content);
                let (count, matching) = (export.logs.len(), export.total);
                cx.update(|cx| match written {
                    Err(err) => {
                        sonner::error_with("Failed to export audit logs", Some(err.to_string().into()), cx);
                    }
                    Ok(()) if count < matching => {
                        sonner::warning(
                            format!(
                                "Exported the newest {} of {} entries",
                                locale_number(count as i64),
                                locale_number(matching as i64)
                            ),
                            Some("Narrow the filters or date range to export older entries.".into()),
                            cx,
                        );
                    }
                    Ok(()) => {
                        sonner::success(format!("Exported {} {}", locale_number(count as i64), entries(count)), None, cx);
                    }
                });
            }
            finish(cx);
        })
        .detach();
    }
}

impl Render for ExportAuditLogs {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (title, note) = scope(&self.filters, self.total, self.export_limit);
        let this = cx.entity().downgrade();
        let trigger = Button::new("export-audit-logs-trigger")
            .variant(Variant::Outline)
            .disabled(self.is_exporting || self.total == 0)
            .map(|b| {
                if self.is_exporting {
                    b.child(ui::spinner("export-audit-logs-spinner"))
                } else {
                    b.child(icon(Lucide::Download))
                }
            })
            .child("Export")
            .child(icon(Lucide::ChevronDown));
        dropdown_menu::dropdown("export-audit-logs", trigger, true, Some(px(288.)), move |dismiss, _, _| {
            let mut list = vec![
                Entry::Element(
                    div()
                        .flex()
                        .flex_col()
                        .gap_0p5()
                        .px_1p5()
                        .py_1p5()
                        .text_xs()
                        .text_color(color::muted_foreground())
                        .child(div().text_sm().text_color(color::foreground()).child(title.clone()))
                        .child(note.clone())
                        .into_any_element(),
                ),
                Entry::Separator,
            ];
            list.extend(Format::ALL.into_iter().map(|format| {
                let (this, dismiss) = (this.clone(), dismiss.clone());
                Entry::Element(
                    dropdown_menu::item(SharedString::from(format!("export-{}", format.extension())))
                        .items_start()
                        .gap_2()
                        .py_1p5()
                        .on_click(move |_, window, cx| {
                            dismiss(window, cx);
                            this.update(cx, |this, cx| this.handle_export(format, cx)).ok();
                        })
                        .child(div().mt_0p5().child(icon(format.icon()).text_color(color::muted_foreground())))
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .child(format.label())
                                .child(div().text_xs().text_color(color::muted_foreground()).child(format.description())),
                        )
                        .into_any_element(),
                )
            }));
            list
        })
    }
}

#[cfg(test)]
mod tests {
    use dokploy_api::routers::proprietary::audit_log::{AuditLog, Filters};

    use super::{scope, to_delimited, to_json};

    fn log() -> AuditLog {
        AuditLog {
            id: "-abc".into(),
            user_email: "=evil@x.com".into(),
            user_role: "owner".into(),
            action: "create".into(),
            resource_type: "project".into(),
            resource_name: Some("a,b \"q\"".into()),
            metadata: Some(r#"{"k":1}"#.into()),
            created_at: "2026-01-01T00:00:00.000Z".into(),
            ..Default::default()
        }
    }

    #[test]
    fn csv_guards_formulas_and_quotes() {
        let csv = to_delimited(&[log()], ',');
        assert!(csv.starts_with('\u{FEFF}'));
        let lines: Vec<&str> = csv.trim_start_matches('\u{FEFF}').split("\r\n").collect();
        assert_eq!(lines[0], "id,createdAt,userId,userEmail,userRole,action,resourceType,resourceId,resourceName,metadata");
        assert_eq!(
            lines[1],
            "-abc,2026-01-01T00:00:00.000Z,,'=evil@x.com,owner,create,project,,\"a,b \"\"q\"\"\",\"{\"\"k\"\":1}\""
        );
        let tsv = to_delimited(&[log()], '\t');
        assert!(tsv.contains("\t\"a,b \"\"q\"\"\"\t"));
    }

    #[test]
    fn json_parses_metadata() {
        let json: serde_json::Value = serde_json::from_str(&to_json(&[log()])).unwrap();
        assert_eq!(json[0]["metadata"]["k"], 1);
        assert_eq!(json[0]["userId"], serde_json::Value::Null);
    }

    #[test]
    fn scope_notes() {
        let none = Filters::default();
        assert_eq!(scope(&none, 1, Some(10_000)).0, "Export 1 entry");
        assert!(scope(&none, 5, None).1.starts_with("No filters"));
        let (title, note) = scope(&none, 12_000, Some(10_000));
        assert_eq!(title, "Export 10,000 entries");
        assert!(note.starts_with("Only the newest 10,000 of 12,000"));
    }
}
