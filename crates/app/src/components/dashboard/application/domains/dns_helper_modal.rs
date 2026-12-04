//! ≈ `domains/dns-helper-modal.tsx`: guía para crear o rexistro A do dominio.

use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};

/// O dominio do que se mostra a guía.
#[derive(Clone)]
pub struct DnsDomain {
    pub host: String,
    pub https: bool,
    pub path: Option<String>,
}

/// O disparador: botón fantasma coa icona `HelpCircle`.
pub fn dns_helper_button(id: impl Into<ElementId>, domain: DnsDomain, server_ip: Option<String>) -> Button {
    Button::new(id)
        .variant(Variant::Ghost)
        .size(Size::Icon)
        .on_click(move |_, window, cx| open(domain.clone(), server_ip.clone(), window, cx))
        .child(icon(Lucide::CircleQuestionMark))
}

/// `<DialogContent className="sm:max-w-2xl">`
pub fn open(domain: DnsDomain, server_ip: Option<String>, window: &mut Window, cx: &mut App) {
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(672.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_lg()
                            .font_weight(FontWeight::SEMIBOLD)
                            .child(icon(Lucide::Server).size_5())
                            .child("DNS Configuration Guide"),
                    )
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child(format!(
                                "Follow these steps to configure your DNS records for {}",
                                domain.host
                            )),
                    ),
            )
            .child(body(&domain, server_ip.clone()))
    });
}

fn step(title: &'static str, content: impl IntoElement) -> Div {
    div()
        .flex()
        .flex_col()
        .p_4()
        .rounded(radius::lg())
        .border_1()
        .border_color(color::border())
        .child(div().mb_2().font_weight(FontWeight::MEDIUM).child(title))
        .child(content)
}

fn body(domain: &DnsDomain, server_ip: Option<String>) -> Div {
    let name = domain.host.split('.').next().unwrap_or_default().to_string();
    let ip = server_ip.clone().filter(|ip| !ip.is_empty());
    let url = format!(
        "{}{}{}",
        if domain.https { "https://" } else { "http://" },
        domain.host,
        domain.path.clone().filter(|p| !p.is_empty()).unwrap_or_else(|| "/".into())
    );
    let bullet = |text: String| {
        div()
            .flex()
            .gap_2()
            .text_sm()
            .child("•")
            .child(div().flex_1().min_w_0().child(text))
    };

    div()
        .flex()
        .flex_col()
        .gap_4()
        .child(alert_block(
            AlertType::Info,
            "To make your domain accessible, you need to configure your DNS records with your domain provider (e.g., Cloudflare, GoDaddy, NameCheap).",
        ))
        .child(
            div()
                .flex()
                .flex_col()
                .gap_6()
                .child(step(
                    "1. Add A Record",
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .text_sm()
                                .text_color(color::muted_foreground())
                                .child("Create an A record that points your domain to the server's IP address:"),
                        )
                        .child(
                            div()
                                .flex()
                                .items_center()
                                .justify_between()
                                .gap_2()
                                .p_3()
                                .rounded(radius::md())
                                .bg(color::muted())
                                .child(
                                    div()
                                        .flex()
                                        .flex_col()
                                        .text_sm()
                                        .child(div().font_weight(FontWeight::MEDIUM).child("Type: A"))
                                        .child(format!("Name: @ or {name}"))
                                        .child(format!(
                                            "Value: {}",
                                            ip.clone().unwrap_or_else(|| "Your server IP".into())
                                        )),
                                )
                                .child(
                                    Button::new("dns-copy-ip")
                                        .variant(Variant::Ghost)
                                        .size(Size::Icon)
                                        .disabled(ip.is_none())
                                        .on_click(move |_, _, cx| {
                                            cx.write_to_clipboard(ClipboardItem::new_string(
                                                server_ip.clone().unwrap_or_default(),
                                            ));
                                            sonner::success("Copied to clipboard!", None, cx);
                                        })
                                        .child(icon(Lucide::Copy)),
                                ),
                        ),
                ))
                .child(step(
                    "2. Verify Configuration",
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .child(
                            div()
                                .text_sm()
                                .text_color(color::muted_foreground())
                                .child("After configuring your DNS records:"),
                        )
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .child(bullet("Wait for DNS propagation (usually 15-30 minutes)".into()))
                                .child(bullet(format!("Test your domain by visiting: {url}")))
                                .child(bullet("Use a DNS lookup tool to verify your records".into())),
                        ),
                )),
        )
}
