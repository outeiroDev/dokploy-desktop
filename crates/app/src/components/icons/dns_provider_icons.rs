//! ≈ `components/icons/dns-provider-icons.tsx` (`dnsProviderIcons`). Os SVG están en
//! `crates/app/assets/dns-provider-icons/`.
//!
//! Varios usan `fill="currentColor"` (Cloudflare, Infomaniak, OVH e o texto de Route53)
//! mesturado con cores propias: pintámolos como imaxe co `currentColor` substituído
//! pola cor de texto do tema escuro (`foreground`).

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use gpui_kit::*;

use crate::components::ui::icon::{Lucide, icon};
use crate::globals::color;
use crate::utils::session::image_from_bytes;

/// `--foreground` do tema escuro (`oklch(0.985 0 0)`).
const CURRENT_COLOR: &str = "#fafafa";

static ICONS: LazyLock<HashMap<&'static str, Arc<Image>>> = LazyLock::new(|| {
    let svg = |bytes: &[u8]| {
        let svg = String::from_utf8_lossy(bytes).replace("currentColor", CURRENT_COLOR);
        image_from_bytes(svg.into_bytes()).expect("svg")
    };
    HashMap::from([
        ("cloudflare", svg(include_bytes!("../../../assets/dns-provider-icons/cloudflare.svg"))),
        ("route53", svg(include_bytes!("../../../assets/dns-provider-icons/route53.svg"))),
        ("porkbun", svg(include_bytes!("../../../assets/dns-provider-icons/porkbun.svg"))),
        ("infomaniak", svg(include_bytes!("../../../assets/dns-provider-icons/infomaniak.svg"))),
        ("ovh", svg(include_bytes!("../../../assets/dns-provider-icons/ovh.svg"))),
    ])
});

/// `<ProviderIcon className="size-…" />`. Un tipo descoñecido (non pasa en v0.31.8)
/// pinta un `Globe`.
pub fn dns_provider_icon(provider_type: &str, size: Pixels) -> AnyElement {
    match ICONS.get(provider_type) {
        Some(image) => img(image.clone())
            .size(size)
            .flex_shrink_0()
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
        None => icon(Lucide::Globe)
            .size(size)
            .text_color(color::muted_foreground())
            .into_any_element(),
    }
}
