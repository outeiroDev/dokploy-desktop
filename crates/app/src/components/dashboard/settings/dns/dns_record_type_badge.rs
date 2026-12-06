//! ≈ `components/dashboard/settings/dns/dns-record-type-badge.tsx`: o tipo do rexistro
//! (`A`, `CNAME`...) nunha pílula de cor.
//!
//! `bg-<c>-500/10 text-<c>-300 ring-1 ring-inset ring-<c>-500/25` (as cores `dark:`),
//! coas cores de Tailwind en hex.

use gpui_kit::*;

use crate::globals::{color, radius};

/// `(500, 300)` de Tailwind para cada tipo; `None` = estilo neutro.
fn palette(kind: &str) -> Option<(u32, u32)> {
    Some(match kind {
        "A" => (0x3b82f6, 0x93c5fd),     // blue
        "AAAA" => (0x6366f1, 0xa5b4fc),  // indigo
        "CNAME" => (0x8b5cf6, 0xc4b5fd), // violet
        "MX" => (0xf59e0b, 0xfcd34d),    // amber
        "TXT" => (0x10b981, 0x6ee7b7),   // emerald
        "NS" => (0x06b6d4, 0x67e8f9),    // cyan
        "SRV" => (0xf43f5e, 0xfda4af),   // rose
        "CAA" => (0x14b8a6, 0x5eead4),   // teal
        "PTR" => (0xf97316, 0xfdba74),   // orange
        "SOA" => (0x64748b, 0xcbd5e1),   // slate
        _ => return None,
    })
}

/// `<DnsRecordTypeBadge type>`: `inline-flex h-6 min-w-16 rounded-md px-2 font-mono text-[11px] font-semibold`.
pub fn dns_record_type_badge(kind: &str) -> Div {
    let kind = kind.to_uppercase();
    let (bg, fg, ring) = match palette(&kind) {
        Some((c500, c300)) => {
            let base: Hsla = rgb(c500).into();
            (color::alpha(base, 0.1), rgb(c300).into(), color::alpha(base, 0.25))
        }
        // `bg-foreground/5 text-muted-foreground ring-foreground/15`
        None => (
            color::alpha(color::foreground(), 0.05),
            color::muted_foreground(),
            color::alpha(color::foreground(), 0.15),
        ),
    };
    div()
        .flex()
        .flex_none()
        .items_center()
        .justify_center()
        .h_6()
        .min_w_16()
        .px_2()
        .rounded(radius::md())
        .border_1()
        .border_color(ring)
        .bg(bg)
        .text_color(fg)
        .font_family("monospace")
        .text_size(px(11.))
        .font_weight(FontWeight::SEMIBOLD)
        .child(kind)
}
