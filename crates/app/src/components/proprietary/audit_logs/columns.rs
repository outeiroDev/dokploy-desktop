//! ≈ `components/proprietary/audit-logs/columns.tsx`: columnas da táboa de audit logs
//! (`ACTION_CONFIG`, `RESOURCE_LABELS`, `MetadataCell`).

use std::cmp::Ordering;

use chrono::{DateTime, Local};
use dokploy_api::routers::proprietary::audit_log::AuditLog;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{self, Lucide, icon};
use crate::components::ui::table::{Column, Width};
use crate::globals::{color, radius};

/// `accessorKey` de cada columna (o `col.id` do menú "Columns").
pub const IDS: [&str; 7] = [
    "createdAt",
    "userEmail",
    "action",
    "resourceType",
    "resourceName",
    "userRole",
    "metadata",
];

/// As cabeceiras: Date, User e Action ordénanse (`ArrowUpDown`).
pub const COLUMNS: [Column; 7] = [
    Column::new("Date", Width::Fixed(180.)),
    Column::new("User", Width::Flex(2.)),
    Column::new("Action", Width::Fixed(150.)),
    Column::plain("Resource", Width::Flex(1.)),
    Column::plain("Name", Width::Flex(1.5)),
    Column::plain("Role", Width::Fixed(110.)),
    Column::plain("Metadata", Width::Fixed(110.)),
];

/// `getSortedRowModel` para as columnas ordenables (texto, `createdAt` en ISO).
pub fn compare(column: usize, a: &AuditLog, b: &AuditLog) -> Ordering {
    match column {
        0 => a.created_at.cmp(&b.created_at),
        1 => a.user_email.cmp(&b.user_email),
        2 => a.action.cmp(&b.action),
        _ => Ordering::Equal,
    }
}

/// Cores de Tailwind v4 (`<c>-500` e `<c>-400`) das insignias de acción.
fn tint(name: &str) -> (Hsla, Hsla) {
    let (c500, c400): (u32, u32) = match name {
        "emerald" => (0x00bc7d, 0x00d492),
        "blue" => (0x2b7fff, 0x51a2ff),
        "red" => (0xfb2c36, 0xff6467),
        "violet" => (0x8e51ff, 0xa684ff),
        "orange" => (0xff6900, 0xff8904),
        "teal" => (0x00bba7, 0x00d5be),
        "sky" => (0x00a6f4, 0x00bcff),
        _ => (0x62748e, 0x90a1b9),
    };
    (rgb(c500).into(), rgb(c400).into())
}

/// `ACTION_CONFIG[action]`: etiqueta, icona e cor.
pub fn action_config(action: &str) -> Option<(&'static str, Option<Lucide>, &'static str)> {
    Some(match action {
        "create" => ("Created", Some(Lucide::CirclePlus), "emerald"),
        "update" => ("Updated", Some(Lucide::RefreshCw), "blue"),
        // `Trash2` (sérvese con `icon::trash_2`).
        "delete" => ("Deleted", None, "red"),
        "deploy" => ("Deployed", Some(Lucide::Upload), "violet"),
        "cancel" => ("Cancelled", Some(Lucide::CircleX), "orange"),
        "redeploy" => ("Redeployed", Some(Lucide::RotateCcw), "violet"),
        "login" => ("Login", Some(Lucide::LogIn), "teal"),
        "logout" => ("Logout", Some(Lucide::LogOut), "slate"),
        "download" => ("Downloaded", Some(Lucide::Download), "sky"),
        _ => return None,
    })
}

/// `RESOURCE_LABELS[resourceType] ?? resourceType`
pub fn resource_label(resource_type: &str) -> &str {
    match resource_type {
        "project" => "Project",
        "service" => "Service",
        "environment" => "Environment",
        "deployment" => "Deployment",
        "user" => "User",
        "customRole" => "Custom Role",
        "domain" => "Domain",
        "certificate" => "Certificate",
        "registry" => "Registry",
        "server" => "Server",
        "sshKey" => "SSH Key",
        "gitProvider" => "Git Provider",
        "notification" => "Notification",
        "settings" => "Settings",
        "session" => "Session",
        "network" => "Network",
        "telemetryProvider" => "Logs & Metrics",
        "sandbox" => "Sandbox",
        other => other,
    }
}

/// `format(new Date(createdAt), "MMM d, yyyy HH:mm")` en hora local.
pub fn format_date(created_at: &str) -> String {
    DateTime::parse_from_rfc3339(created_at)
        .map(|d| d.with_timezone(&Local).format("%b %-d, %Y %H:%M").to_string())
        .unwrap_or_else(|_| created_at.to_string())
}

/// `JSON.stringify(JSON.parse(metadata), null, 2)` ou o texto tal cal.
pub fn format_metadata(metadata: &str) -> String {
    serde_json::from_str::<serde_json::Value>(metadata)
        .ok()
        .and_then(|v| serde_json::to_string_pretty(&v).ok())
        .unwrap_or_else(|| metadata.to_string())
}

/// `CSS text-transform: capitalize` (a columna Role).
pub fn capitalize(text: &str) -> String {
    text.split(' ')
        .map(|w| {
            let mut c = w.chars();
            match c.next() {
                Some(first) => first.to_uppercase().chain(c).collect(),
                None => String::new(),
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn muted(text: impl Into<SharedString>) -> Div {
    div().text_sm().text_color(color::muted_foreground()).child(text.into())
}

/// Celas dunha fila, na orde de `COLUMNS`.
pub fn cells(index: usize, log: &AuditLog) -> [AnyElement; 7] {
    [
        muted(format_date(&log.created_at)).whitespace_nowrap().into_any_element(),
        div().text_sm().truncate().child(log.user_email.clone()).into_any_element(),
        action_cell(&log.action),
        muted(resource_label(&log.resource_type).to_string()).truncate().into_any_element(),
        div()
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .truncate()
            .child(log.resource_name.clone().unwrap_or_else(|| "—".into()))
            .into_any_element(),
        muted(capitalize(&log.user_role)).into_any_element(),
        metadata_cell(index, log.metadata.clone()),
    ]
}

fn action_cell(action: &str) -> AnyElement {
    let Some((label, glyph, tone)) = action_config(action) else {
        return div().text_xs().text_color(color::muted_foreground()).child(action.to_string()).into_any_element();
    };
    let (c500, c400) = tint(tone);
    let glyph = match glyph {
        Some(g) => icon(g),
        None => icon::trash_2(),
    };
    // `inline-flex items-center gap-1.5 rounded-full border px-2.5 py-0.5 text-xs font-medium`
    div()
        .flex()
        .items_center()
        .gap_1p5()
        .rounded_full()
        .border_1()
        .border_color(color::alpha(c500, 0.2))
        .bg(color::alpha(c500, 0.1))
        .text_color(c400)
        .px_2p5()
        .py_0p5()
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap()
        .child(glyph.size_3().text_color(c400))
        .child(label)
        .into_any_element()
}

/// `MetadataCell`: "—" ou o botón "View" que abre o JSON nun diálogo.
fn metadata_cell(index: usize, metadata: Option<String>) -> AnyElement {
    let Some(metadata) = metadata.filter(|m| !m.is_empty()) else {
        return muted("—").into_any_element();
    };
    Button::new(("audit-metadata", index))
        .variant(Variant::Ghost)
        .size(Size::Sm)
        .h_7()
        .text_xs()
        .on_click(move |_, window, cx| open_metadata(format_metadata(&metadata), window, cx))
        .child(icon(Lucide::FileBraces).size_3p5())
        .child("View")
        .into_any_element()
}

/// `<DialogContent className="max-w-lg">` co `CodeEditor` de só lectura.
fn open_metadata(formatted: String, window: &mut Window, cx: &mut App) {
    let formatted: SharedString = formatted.into();
    window.open_dialog(cx, move |dialog, _, cx| {
        let mono = cx.theme().mono_font_family.clone();
        dialog.w(px(512.)).title("Metadata").child(
            div()
                .min_h(px(200.))
                .p_3()
                .rounded(radius::md())
                .border_1()
                .border_color(color::border())
                .bg(color::card())
                .font_family(mono)
                .text_xs()
                .child(formatted.clone()),
        )
    });
}

#[cfg(test)]
mod tests {
    use super::{action_config, capitalize, format_metadata, resource_label};

    #[test]
    fn labels() {
        assert_eq!(action_config("create").map(|c| c.0), Some("Created"));
        assert!(action_config("restore").is_none());
        assert_eq!(resource_label("sshKey"), "SSH Key");
        assert_eq!(resource_label("destination"), "destination");
        assert_eq!(capitalize("owner"), "Owner");
    }

    #[test]
    fn metadata_pretty_or_raw() {
        assert_eq!(format_metadata(r#"{"a":1}"#), "{\n  \"a\": 1\n}");
        assert_eq!(format_metadata("not json"), "not json");
    }
}
