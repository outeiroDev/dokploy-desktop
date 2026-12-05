//! Pezas pequenas que repiten os compoñentes de servidores: spinner, cabeceira dos
//! diálogos, `StatusRow` (`gpu-support.tsx`), os estados de `security/section-header.tsx`
//! e un `fetch` para as queries. Primitivas locais desta feature.

use std::future::Future;
use std::sync::Arc;

use dokploy_api::Client;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use gpui_kit::component::Icon;

use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::api;

/// `<Loader2 className="animate-spin" />`
pub fn spinner(id: impl Into<ElementId>) -> AnimationElement<Icon> {
    spin(id, icon(Lucide::LoaderCircle))
}

/// `animate-spin` sobre unha icona xa estilada (`size-5 text-muted-foreground`...).
pub fn spin(id: impl Into<ElementId>, icon: Icon) -> AnimationElement<Icon> {
    icon.with_animation(
        id,
        Animation::new(std::time::Duration::from_secs(1)).repeat(),
        |icon, delta| icon.rotate(percentage(delta)),
    )
}

/// Lanza unha query e aplica o resultado na vista (`cx.notify()` incluído).
pub fn fetch<V, F, T, Fut>(
    cx: &mut Context<V>,
    request: F,
    apply: impl FnOnce(&mut V, anyhow::Result<T>, &mut Context<V>) + 'static,
) where
    V: 'static,
    F: FnOnce(Arc<Client>) -> Fut + 'static,
    T: Send + 'static,
    Fut: Future<Output = dokploy_api::Result<T>> + Send + 'static,
{
    let request = api::call(cx, request);
    cx.spawn(async move |this, cx| {
        let result = request.await;
        this.update(cx, |view, cx| {
            apply(view, result, cx);
            cx.notify();
        })
        .ok();
    })
    .detach();
}

/// Mensaxe dun erro da API (o `error.message` de tRPC).
pub fn message(err: &anyhow::Error) -> SharedString {
    format!("{err:#}").into()
}

/// `DialogHeader`: `DialogTitle` (`text-lg font-semibold`) e `DialogDescription`.
pub fn dialog_header(title: impl IntoElement, description: Option<&'static str>) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_2()
        .child(div().flex().items_center().gap_2().text_lg().font_weight(FontWeight::SEMIBOLD).child(title))
        .when_some(description, |el, d| {
            el.child(
                div()
                    .text_sm()
                    .font_weight(FontWeight::NORMAL)
                    .text_color(color::muted_foreground())
                    .child(d),
            )
        })
}

/// Contedor con tooltip (`<Tooltip><TooltipTrigger asChild>...`).
pub fn with_tooltip(id: impl Into<ElementId>, text: impl Into<SharedString>, child: impl IntoElement) -> Stateful<Div> {
    let text: SharedString = text.into();
    div()
        .id(id.into())
        .tooltip(move |window, cx| Tooltip::new(text.clone()).build(window, cx))
        .child(child)
}

/// `copy(text); toast.success(message)`
pub fn copy(text: impl Into<String>, message: &'static str, cx: &mut App) {
    cx.write_to_clipboard(ClipboardItem::new_string(text.into()));
    sonner::success(message, None, cx);
}

/// `rounded-lg border p-4`
pub fn bordered() -> Div {
    div().rounded(radius::lg()).border_1().border_color(color::border()).p_4()
}

/// `StatusRow` de `gpu-support.tsx` con icona: texto verde/vermello e `CheckCircle2`/`XCircle`.
pub fn status_row(label: impl Into<SharedString>, is_enabled: bool, description: Option<String>) -> Div {
    let fg = if is_enabled { color::green_500() } else { color::red_500() };
    let text = description.unwrap_or_else(|| if is_enabled { "Installed".into() } else { "Not Installed".into() });
    div()
        .flex()
        .items_center()
        .justify_between()
        .child(div().text_sm().child(label.into()))
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .child(div().text_sm().text_color(fg).child(text))
                .child(icon(if is_enabled { Lucide::CircleCheck } else { Lucide::CircleX }).text_color(fg)),
        )
}

/// `StatusRow showIcon={false}`: só o valor en `text-muted-foreground`.
pub fn value_row(label: impl Into<SharedString>, value: impl Into<SharedString>) -> Div {
    div()
        .flex()
        .items_center()
        .justify_between()
        .child(div().text_sm().child(label.into()))
        .child(div().text_sm().text_color(color::muted_foreground()).child(value.into()))
}

/// Bloque `border rounded-lg p-4` con `h3` e descrición (`Status`, `Prerequisites`...).
pub fn status_block(title: &'static str, description: impl Into<SharedString>, rows: Vec<Div>) -> Div {
    bordered()
        .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).mb_1().child(title))
        .child(div().text_sm().text_color(color::muted_foreground()).mb_4().child(description.into()))
        .child(div().flex().flex_col().gap_2p5().children(rows))
}

/// `z.union([z.ipv4(), z.ipv6()])`
pub fn is_ip(s: &str) -> bool {
    s.parse::<std::net::IpAddr>().is_ok()
}

/// `z.union([z.ipv4(), z.ipv6(), z.cidrv4(), z.cidrv6()])`
pub fn is_ip_or_cidr(s: &str) -> bool {
    match s.split_once('/') {
        None => is_ip(s),
        Some((ip, bits)) => {
            let Ok(bits) = bits.parse::<u8>() else { return false };
            match ip.parse::<std::net::IpAddr>() {
                Ok(std::net::IpAddr::V4(_)) => bits <= 32,
                Ok(std::net::IpAddr::V6(_)) => bits <= 128,
                Err(_) => false,
            }
        }
    }
}

/// `value.toLocaleString()` (en-US): separador de miles.
pub fn locale_number(n: i64) -> String {
    let digits = n.unsigned_abs().to_string();
    let mut out = String::new();
    for (i, c) in digits.chars().enumerate() {
        if i > 0 && (digits.len() - i) % 3 == 0 {
            out.push(',');
        }
        out.push(c);
    }
    if n < 0 { format!("-{out}") } else { out }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn ip_validation_matches_zod() {
        assert!(is_ip("203.0.113.10"));
        assert!(is_ip("::1"));
        assert!(!is_ip("203.0.113"));
        assert!(is_ip_or_cidr("198.51.100.0/24"));
        assert!(is_ip_or_cidr("2001:db8::/32"));
        assert!(!is_ip_or_cidr("198.51.100.0/33"));
        assert!(!is_ip_or_cidr("foo/24"));
    }

    #[test]
    fn locale_numbers() {
        assert_eq!(locale_number(0), "0");
        assert_eq!(locale_number(1234), "1,234");
        assert_eq!(locale_number(1234567), "1,234,567");
    }
}
