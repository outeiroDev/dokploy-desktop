//! ≈ `components/dashboard/settings/certificates/show-certificates.tsx`: lista dos
//! certificados con caducidade, cadea despregable, editar e borrar.

use std::collections::HashSet;
use std::rc::Rc;

use chrono::Utc;
use dokploy_api::routers::certificate;
use dokploy_api::schema::certificate::Certificate;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::handle_certificate;
use super::utils::{self, Status};
use crate::components::dashboard::settings::servers::OnChange;
use crate::components::dashboard::settings::servers::ui::{self, fetch};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{self, Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::utils::session;

fn yellow_500() -> Hsla {
    rgb(0xefb100).into()
}

/// `className` do estado: `text-red-500`, `text-yellow-500` ou `text-muted-foreground`.
fn status_color(status: Status) -> Hsla {
    match status {
        Status::Expired => color::red_500(),
        Status::Warning => yellow_500(),
        Status::Valid | Status::Unknown => color::muted_foreground(),
    }
}

pub struct ShowCertificates {
    /// `None` mentres `certificates.all` está pendente.
    certificates: Option<Vec<Certificate>>,
    removing: bool,
    /// `expandedChains`
    expanded_chains: HashSet<String>,
    _session: Subscription,
}

impl ShowCertificates {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            certificates: None,
            removing: false,
            expanded_chains: HashSet::new(),
            _session: cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
        };
        this.refetch(cx);
        this
    }

    fn refetch(&mut self, cx: &mut Context<Self>) {
        fetch(cx, |c| async move { certificate::all(&c).await }, |this: &mut Self, r, _| {
            this.certificates = Some(r.unwrap_or_default());
        });
    }

    fn on_saved(cx: &mut Context<Self>) -> OnChange {
        let weak = cx.entity().downgrade();
        Rc::new(move |_, cx| {
            weak.update(cx, |this, cx| this.refetch(cx)).ok();
        })
    }

    fn remove(&mut self, certificate_id: String, cx: &mut Context<Self>) {
        self.removing = true;
        fetch(cx, move |c| async move { certificate::remove(&c, &certificate_id).await }, |this: &mut Self, r, cx| {
            this.removing = false;
            match r {
                Ok(()) => {
                    sonner::success("Certificate deleted successfully", None, cx);
                    this.refetch(cx);
                }
                Err(_) => {
                    sonner::error("Error deleting certificate", cx);
                }
            }
        });
        cx.notify();
    }

    /// `<HandleCertificate />` sen `certificateId`: "Add Certificate".
    fn add_button(cx: &mut Context<Self>) -> Button {
        let on_saved = Self::on_saved(cx);
        Button::new("add-certificate")
            .on_click(move |_, window, cx| handle_certificate::open(None, on_saved.clone(), window, cx))
            .child(icon(Lucide::Plus))
            .child("Add Certificate")
    }

    fn chain(&self, index: usize, cert: &Certificate, count: usize, cx: &mut Context<Self>) -> Div {
        let id = cert.certificate_id.clone();
        let expanded = self.expanded_chains.contains(&id);
        let muted = color::muted_foreground();
        div()
            .flex()
            .flex_col()
            .gap_1p5()
            .mt_1()
            .child(
                div()
                    .id(("toggle-chain", index))
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_1p5()
                    .py_0p5()
                    .rounded(radius::sm())
                    .bg(color::alpha(color::muted(), 0.5))
                    .hover(|s| s.bg(color::muted()))
                    .cursor_pointer()
                    .on_click(cx.listener(move |this, _, _, cx| {
                        if !this.expanded_chains.remove(&id) {
                            this.expanded_chains.insert(id.clone());
                        }
                        cx.notify();
                    }))
                    .child(
                        icon(if expanded { Lucide::ChevronDown } else { Lucide::ChevronRight })
                            .size_3()
                            .text_color(muted),
                    )
                    .child(icon(Lucide::Link).size_3().text_color(muted))
                    .child(div().text_xs().text_color(muted).child(format!("Chain ({count} certificates)"))),
            )
            .when(expanded, |el| {
                let details = utils::get_certificate_chain_expiration_details(&cert.certificate_data, Utc::now());
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .pl_2()
                        .border_l_2()
                        .border_color(color::muted())
                        .children(details.into_iter().map(|c| {
                            div()
                                .flex()
                                .flex_col()
                                .gap_1()
                                .p_2()
                                .rounded(radius::md())
                                .bg(color::alpha(color::muted(), 0.3))
                                .child(div().text_xs().font_weight(FontWeight::MEDIUM).text_color(muted).child(c.label))
                                .when_some(c.common_name, |el, cn| {
                                    el.child(
                                        div()
                                            .text_xs()
                                            .text_color(color::alpha(muted, 0.8))
                                            .child(format!("CN: {cn}")),
                                    )
                                })
                                .child(
                                    div()
                                        .text_xs()
                                        .text_color(status_color(c.expiration.status))
                                        .child(c.expiration.message),
                                )
                        })),
                )
            })
    }

    fn row(&self, index: usize, cert: &Certificate, can_update: bool, can_delete: bool, cx: &mut Context<Self>) -> Div {
        let data = &cert.certificate_data;
        let expiration = utils::get_expiration_status(data, Utc::now());
        let (is_chain, count) = utils::get_certificate_chain_info(data);
        let common_name = utils::extract_leaf_common_name(data);
        let muted = color::muted_foreground();
        let on_saved = Self::on_saved(cx);
        let edit_id = cert.certificate_id.clone();
        let delete_id = cert.certificate_id.clone();
        let this = cx.entity().downgrade();
        let server = match &cert.server {
            Some(s) => format!("{} ({})", s.name, s.ip_address),
            None => "Dokploy (Local)".into(),
        };
        div()
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .p_1()
            .rounded(radius::lg())
            .bg(color::sidebar())
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .w_full()
                    .p(px(14.))
                    .rounded(radius::lg())
                    .bg(color::background())
                    .border_1()
                    .border_color(color::border())
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(
                                div()
                                    .text_sm()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(format!("{}. {}", index + 1, cert.name)),
                            )
                            .when_some(common_name, |el, cn| {
                                el.child(div().text_xs().text_color(muted).child(format!("CN: {cn}")))
                            })
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1()
                                    .text_xs()
                                    .text_color(muted)
                                    .child(icon(Lucide::Server).size_3())
                                    .child(server),
                            )
                            .when(is_chain, |el| el.child(self.chain(index, cert, count, cx)))
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_1p5()
                                    .text_xs()
                                    .text_color(status_color(expiration.status))
                                    .when(expiration.status != Status::Valid, |el| {
                                        el.child(icon(Lucide::CircleAlert).size_3())
                                    })
                                    .child(expiration.message.clone())
                                    .when(cert.auto_renew == Some(true) && expiration.status != Status::Valid, |el| {
                                        el.child(
                                            div()
                                                .ml_1()
                                                .text_xs()
                                                .text_color(color::emerald_500())
                                                .child("(Auto-renewal enabled)"),
                                        )
                                    }),
                            ),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_1()
                            .when(can_update, |el| {
                                el.child(
                                    Button::new(("edit-certificate", index))
                                        .variant(Variant::Ghost)
                                        .size(Size::Icon)
                                        .on_click(move |_, window, cx| {
                                            handle_certificate::open(Some(edit_id.clone()), on_saved.clone(), window, cx)
                                        })
                                        .child(icon(Lucide::SquarePen).size_3p5().text_color(color::primary())),
                                )
                            })
                            .when(can_delete, |el| {
                                el.child(
                                    Button::new(("delete-certificate", index))
                                        .variant(Variant::Ghost)
                                        .size(Size::Icon)
                                        .loading(self.removing)
                                        .on_click(move |_, window, cx| {
                                            let (this, id) = (this.clone(), delete_id.clone());
                                            dialog_action::confirm_destructive(
                                                window,
                                                cx,
                                                "Delete Certificate",
                                                "Are you sure you want to delete this certificate?",
                                                move |_, cx| {
                                                    let id = id.clone();
                                                    this.update(cx, |this, cx| this.remove(id, cx)).ok();
                                                },
                                            );
                                        })
                                        .when(!self.removing, |b| b.child(icon::trash_2().text_color(color::primary()))),
                                )
                            }),
                    ),
            )
    }
}

impl Render for ShowCertificates {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let permissions = session::session(cx).read(cx).permissions.clone();
        let can_create = permissions.can("certificate", "create");
        let can_update = permissions.can("certificate", "update");
        let can_delete = permissions.can("certificate", "delete");
        let min_h = window.viewport_size().height * 0.25;

        let content = match self.certificates.clone() {
            None => div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .min_h(min_h)
                .text_sm()
                .text_color(color::muted_foreground())
                .child("Loading...")
                .child(ui::spinner("certificates-loading")),
            Some(certs) if certs.is_empty() => div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .min_h(min_h)
                .child(icon(Lucide::ShieldCheck).size_8().text_color(color::muted_foreground()))
                .child(
                    div()
                        .text_base()
                        .text_center()
                        .text_color(color::muted_foreground())
                        .child("You don't have any certificates created"),
                )
                .when(can_create, |el| el.child(Self::add_button(cx))),
            Some(certs) => div()
                .flex()
                .flex_col()
                .gap_4()
                .min_h(min_h)
                .child(div().flex().flex_col().gap_4().children(
                    certs.iter().enumerate().map(|(i, c)| self.row(i, c, can_update, can_delete, cx)),
                ))
                .when(can_create, |el| {
                    el.child(div().flex().flex_wrap().gap_2().w_full().justify_end().child(Self::add_button(cx)))
                }),
        };

        div().w_full().child(
            card::card()
                .h_full()
                .bg(color::sidebar())
                .p_2p5()
                .w_full()
                .max_w(px(1024.))
                .mx_auto()
                .child(
                    card::inner()
                        .child(
                            card::card_header()
                                .child(card::icon_title(Lucide::ShieldCheck, "Certificates"))
                                .child(card::description("Create certificates in the Traefik directory"))
                                .child(alert_block(
                                    AlertType::Warning,
                                    "Certificates are created in the Traefik directory. Traefik uses these certificates to secure your applications. Using invalid certificates can break your Traefik instance, preventing access to your applications.",
                                )),
                        )
                        .child(div().px_6().py_8().border_t_1().border_color(color::border()).child(content)),
                ),
        )
    }
}
