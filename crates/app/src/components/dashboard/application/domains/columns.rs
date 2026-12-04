//! ≈ `domains/columns.tsx`: columnas da vista en táboa dos dominios
//! (orde, filtro por host, visibilidade e paxinación como `useReactTable`).

use std::cmp::Ordering;

use chrono::{DateTime, Local};
use dokploy_api::schema::domain::Domain;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::*;

use super::show_domains::ValidationState;
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::table::Column as Width;
use crate::globals::color;

/// Columnas de `createColumns` (o `id` é o que mostra o menú "Columns").
#[derive(Clone, Copy, PartialEq, Eq, Hash, Debug)]
pub enum Column {
    /// Só en compose.
    ServiceName,
    Host,
    Path,
    Port,
    CustomEntrypoint,
    Https,
    Certificate,
    CreatedAt,
    Status,
    Actions,
}

impl Column {
    pub fn all(compose: bool) -> Vec<Self> {
        let mut all = vec![
            Self::Host,
            Self::Path,
            Self::Port,
            Self::CustomEntrypoint,
            Self::Https,
            Self::Certificate,
            Self::CreatedAt,
            Self::Status,
            Self::Actions,
        ];
        if compose {
            all.insert(0, Self::ServiceName);
        }
        all
    }

    /// `column.id`
    pub fn id(self) -> &'static str {
        match self {
            Self::ServiceName => "serviceName",
            Self::Host => "host",
            Self::Path => "path",
            Self::Port => "port",
            Self::CustomEntrypoint => "customEntrypoint",
            Self::Https => "https",
            Self::Certificate => "certificate",
            Self::CreatedAt => "createdAt",
            Self::Status => "status",
            Self::Actions => "actions",
        }
    }

    /// `className="capitalize"` sobre o id.
    pub fn menu_label(self) -> String {
        let id = self.id();
        let mut chars = id.chars();
        chars
            .next()
            .map(|c| c.to_uppercase().collect::<String>() + chars.as_str())
            .unwrap_or_default()
    }

    /// `enableHiding: false` só en "actions".
    pub fn can_hide(self) -> bool {
        self != Self::Actions
    }

    /// Cabeceira: as ordenables son un botón fantasma con `ArrowUpDown`.
    pub fn header(self) -> (&'static str, bool) {
        match self {
            Self::ServiceName => ("Service", false),
            Self::Host => ("Host", true),
            Self::Path => ("Path", true),
            Self::Port => ("Port", true),
            Self::CustomEntrypoint => ("Entrypoint", false),
            Self::Https => ("Protocol", false),
            Self::Certificate => ("Certificate", false),
            Self::CreatedAt => ("Created", true),
            Self::Status => ("Status", false),
            Self::Actions => ("Actions", false),
        }
    }

    pub fn width(self) -> Width {
        match self {
            Self::Host => Width::flex(2.),
            Self::Certificate => Width::flex(1.5),
            Self::Actions => Width::fixed(150.),
            Self::Status => Width::fixed(100.),
            _ => Width::flex(1.),
        }
    }

    /// Comparación para `getSortedRowModel` (só columnas ordenables).
    pub fn compare(self, a: &Domain, b: &Domain) -> Ordering {
        match self {
            Self::Host => a.host.cmp(&b.host),
            Self::Path => a.path.cmp(&b.path),
            Self::Port => a.port.cmp(&b.port),
            Self::CreatedAt => a.created_at.cmp(&b.created_at),
            _ => Ordering::Equal,
        }
    }
}

/// `new Date(createdAt).toLocaleDateString()` en en-US: `12/4/2026`.
pub fn locale_date(iso: Option<&str>) -> String {
    iso.and_then(|s| DateTime::parse_from_rfc3339(s).ok())
        .map(|d| d.with_timezone(&Local).format("%-m/%-d/%Y").to_string())
        .unwrap_or_else(|| "Invalid Date".into())
}

/// `<a href="http(s)://host/path" target="_blank">host <ExternalLink/></a>`
pub fn host_link(id: impl Into<ElementId>, d: &Domain, icon_size: Pixels) -> Stateful<Div> {
    let url = domain_url(d);
    div()
        .id(id)
        .flex()
        .items_center()
        .gap_2()
        .font_weight(FontWeight::MEDIUM)
        .cursor_pointer()
        .hover(|s| s.underline())
        .on_click(move |_, _, cx| cx.open_url(&url))
        .child(d.host.clone())
        .child(icon(Lucide::ExternalLink).size(icon_size).flex_shrink_0())
}

/// `${https ? "https" : "http"}://${host}${path}`
pub fn domain_url(d: &Domain) -> String {
    format!(
        "{}://{}{}",
        if d.https { "https" } else { "http" },
        d.host,
        d.path.clone().unwrap_or_default()
    )
}

/// Os textos do distintivo de validación DNS (curtos na táboa, longos nas tarxetas).
pub struct ValidationTexts {
    pub loading: &'static str,
    pub mismatch: &'static str,
    pub valid: &'static str,
    /// `None`: mostra o erro.
    pub invalid: Option<&'static str>,
    pub validate: &'static str,
    /// Prefixo para o CDN (`Behind X` ou `X`).
    pub cdn_prefix: &'static str,
}

pub const SHORT: ValidationTexts = ValidationTexts {
    loading: "Checking...",
    mismatch: "IP mismatch",
    valid: "Valid",
    invalid: Some("Invalid"),
    validate: "Validate",
    cdn_prefix: "",
};

pub const LONG: ValidationTexts = ValidationTexts {
    loading: "Checking DNS...",
    mismatch: "Not pointing to this server",
    valid: "DNS Valid",
    invalid: None,
    validate: "Validate DNS",
    cdn_prefix: "Behind ",
};

/// O distintivo clicable que valida o DNS, coa súa cor e tooltip.
pub fn validation_badge(
    id: impl Into<ElementId>,
    state: Option<&ValidationState>,
    texts: &ValidationTexts,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let yellow: Hsla = rgb(0xefb100).into();
    let (fg, glyph, label): (Hsla, Lucide, String) = match state {
        Some(s) if s.is_loading => (yellow, Lucide::LoaderCircle, texts.loading.into()),
        Some(s) if s.ip_mismatch => (yellow, Lucide::TriangleAlert, texts.mismatch.into()),
        Some(s) if s.is_valid == Some(true) => (
            color::green_500(),
            Lucide::CircleCheck,
            match (&s.message, &s.cdn_provider) {
                (Some(_), Some(cdn)) => format!("{}{cdn}", texts.cdn_prefix),
                _ => texts.valid.into(),
            },
        ),
        Some(s) if s.error.is_some() => (
            color::red_500(),
            Lucide::CircleX,
            texts.invalid.map(str::to_string).unwrap_or_else(|| s.error.clone().unwrap_or_default()),
        ),
        _ => (yellow, Lucide::RefreshCw, texts.validate.into()),
    };
    let tip: SharedString = match state {
        Some(s) if s.is_valid == Some(true) && s.message.is_some() => s.message.clone().unwrap_or_default().into(),
        Some(s) if s.error.is_some() => format!("Error:\n{}", s.error.clone().unwrap_or_default()).into(),
        _ => "Click to validate DNS configuration".into(),
    };
    icon_badge(BadgeVariant::Outline, Some(glyph), label)
        .bg(color::alpha(fg, 0.1))
        .text_color(fg)
        .id(id)
        .cursor_pointer()
        .on_click(on_click)
        .tooltip(move |window, cx| Tooltip::new(tip.clone()).build(window, cx))
}

/// `<Badge variant><Icon className="size-3 mr-1" />{label}</Badge>`: o `badge` de `ui`
/// pon o texto primeiro, aquí a icona vai diante.
pub fn icon_badge(variant: BadgeVariant, glyph: Option<Lucide>, label: impl Into<SharedString>) -> Div {
    let base = div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .justify_center()
        .overflow_hidden()
        .rounded_full()
        .px_2p5()
        .py_0p5()
        .border_1()
        .border_color(transparent_black())
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .whitespace_nowrap();
    let styled = match variant {
        BadgeVariant::Outline => base.border_color(color::border()).text_color(color::foreground()),
        BadgeVariant::Secondary => base.bg(color::secondary()).text_color(color::foreground()),
        other => return badge(other, label),
    };
    styled
        .children(glyph.map(|g| icon(g).size_3().mr_1()))
        .child(label.into())
}
