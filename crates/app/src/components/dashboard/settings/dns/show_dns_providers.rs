//! ≈ `components/dashboard/settings/dns/show-dns-providers.tsx`: lista dos provedores DNS
//! con ver dominios, editar e borrar (segundo os permisos `dnsProvider.*`).

use std::rc::Rc;

use dokploy_api::routers::dns_provider;
use dokploy_api::schema::dns_provider::DnsProvider;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::handle_dns_provider::{self, provider_label};
use crate::components::dashboard::settings::servers::OnChange;
use crate::components::dashboard::settings::servers::ui::{self, fetch, with_tooltip};
use crate::components::icons::dns_provider_icons::dns_provider_icon;
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{self, Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::router::{self, Route, Settings};
use crate::utils::session;

pub struct ShowDnsProviders {
    /// `None` mentres `dnsProvider.all` está pendente; se falla, `Some(None)` (lista baleira
    /// sen o estado "No DNS providers", coma `data?.length === 0` con `data` sen definir).
    providers: Option<Option<Vec<DnsProvider>>>,
    /// `removingId`
    removing_id: Option<String>,
    _session: Subscription,
}

impl ShowDnsProviders {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            providers: None,
            removing_id: None,
            _session: cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
        };
        this.refetch(cx);
        this
    }

    /// `refetch()` / `utils.dnsProvider.all.invalidate()`
    fn refetch(&mut self, cx: &mut Context<Self>) {
        fetch(cx, |c| async move { dns_provider::all(&c).await }, |this: &mut Self, r, _| {
            this.providers = Some(r.ok());
        });
    }

    fn on_saved(cx: &mut Context<Self>) -> OnChange {
        let weak = cx.entity().downgrade();
        Rc::new(move |_, cx| {
            weak.update(cx, |this, cx| this.refetch(cx)).ok();
        })
    }

    fn remove(&mut self, dns_provider_id: String, cx: &mut Context<Self>) {
        self.removing_id = Some(dns_provider_id.clone());
        fetch(
            cx,
            move |c| async move { dns_provider::remove(&c, &dns_provider_id).await },
            |this: &mut Self, r, cx| {
                this.removing_id = None;
                match r {
                    Ok(()) => {
                        sonner::success("DNS provider deleted", None, cx);
                        this.refetch(cx);
                    }
                    Err(_) => {
                        sonner::error("Error deleting the DNS provider", cx);
                    }
                }
            },
        );
        cx.notify();
    }

    fn provider_row(&self, index: usize, p: &DnsProvider, can_update: bool, can_delete: bool, cx: &mut Context<Self>) -> Stateful<Div> {
        let route = Route::Settings(Settings::DnsProvider {
            dns_provider_id: p.dns_provider_id.clone(),
        });
        let (row_route, eye_route) = (route.clone(), route);
        let on_saved = Self::on_saved(cx);
        let edit_id = p.dns_provider_id.clone();
        let delete_id = p.dns_provider_id.clone();
        let removing = self.removing_id.as_deref() == Some(p.dns_provider_id.as_str());
        let this = cx.entity().downgrade();

        // `<li className="group relative flex items-center gap-3 rounded-lg border px-4 py-3 hover:bg-muted/50">`
        // co `<Link>` cubrindo toda a fila.
        div()
            .id(("dns-provider", index))
            .flex()
            .items_center()
            .gap_3()
            .px_4()
            .py_3()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .bg(color::background())
            .cursor_pointer()
            .hover(|s| {
                s.border_color(color::alpha(color::foreground(), 0.2))
                    .bg(color::alpha(color::muted(), 0.5))
            })
            .on_click(move |_, window, cx| router::navigate(row_route.clone(), window, cx))
            .child(dns_provider_icon(&p.provider_type, px(28.)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_0p5()
                    .min_w_0()
                    .child(div().truncate().text_sm().font_weight(FontWeight::MEDIUM).child(p.name.clone()))
                    .child(
                        div()
                            .text_xs()
                            .text_color(color::muted_foreground())
                            .child(provider_label(&p.provider_type).to_string()),
                    ),
            )
            .child(
                div()
                    .ml_auto()
                    .flex()
                    .items_center()
                    .gap_1()
                    .child(with_tooltip(
                        ("dns-view-tip", index),
                        "View domains",
                        Button::new(("dns-view", index))
                            .variant(Variant::Ghost)
                            .size(Size::Icon)
                            .on_click(move |_, window, cx| {
                                cx.stop_propagation();
                                router::navigate(eye_route.clone(), window, cx);
                            })
                            .child(icon(Lucide::Eye).text_color(color::muted_foreground())),
                    ))
                    .when(can_update, |el| {
                        el.child(with_tooltip(
                            ("dns-edit-tip", index),
                            "Edit provider",
                            Button::new(("dns-edit", index))
                                .variant(Variant::Ghost)
                                .size(Size::Icon)
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    handle_dns_provider::open(Some(edit_id.clone()), on_saved.clone(), window, cx);
                                })
                                .child(icon(Lucide::SquarePen).text_color(color::muted_foreground())),
                        ))
                    })
                    .when(can_delete, |el| {
                        el.child(with_tooltip(
                            ("dns-delete-tip", index),
                            "Delete provider",
                            Button::new(("dns-delete", index))
                                .variant(Variant::Ghost)
                                .size(Size::Icon)
                                .loading(removing)
                                .on_click(move |_, window, cx| {
                                    cx.stop_propagation();
                                    let (this, id) = (this.clone(), delete_id.clone());
                                    dialog_action::confirm_destructive(
                                        window,
                                        cx,
                                        "Delete DNS Provider",
                                        "Domains that rely on this provider to manage their records will need to be updated manually. Are you sure?",
                                        move |_, cx| {
                                            let id = id.clone();
                                            this.update(cx, |this, cx| this.remove(id, cx)).ok();
                                        },
                                    );
                                })
                                .when(!removing, |b| b.child(icon::trash_2().text_color(color::muted_foreground()))),
                        ))
                    }),
            )
    }
}

impl Render for ShowDnsProviders {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let permissions = session::session(cx).read(cx).permissions.clone();
        let can_create = permissions.can("dnsProvider", "create");
        let can_update = permissions.can("dnsProvider", "update");
        let can_delete = permissions.can("dnsProvider", "delete");
        let vh = window.viewport_size().height;

        let content = match self.providers.clone() {
            None => div()
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .gap_2()
                .text_sm()
                .text_color(color::muted_foreground())
                .child("Loading...")
                .child(ui::spinner("dns-providers-loading")),
            Some(Some(providers)) if providers.is_empty() => div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .min_h(vh * 0.5)
                .child(icon(Lucide::Globe).size_8().text_color(color::muted_foreground()))
                .child(
                    div()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(color::muted_foreground())
                        .child("No DNS providers connected"),
                )
                .child(
                    div()
                        .max_w(px(384.))
                        .text_center()
                        .text_sm()
                        .text_color(color::muted_foreground())
                        .child("Add Cloudflare or Route53 credentials to manage domain records without leaving Dokploy."),
                ),
            Some(providers) => div().flex().flex_col().gap_2().children(
                providers
                    .unwrap_or_default()
                    .iter()
                    .enumerate()
                    .map(|(i, p)| self.provider_row(i, p, can_update, can_delete, cx)),
            ),
        };

        let add_button = can_create.then(|| {
            let on_saved = Self::on_saved(cx);
            Button::new("add-dns-provider")
                .on_click(move |_, window, cx| handle_dns_provider::open(None, on_saved.clone(), window, cx))
                .child(icon(Lucide::Plus))
                .child("Add Provider")
        });

        // `w-full max-w-5xl mx-auto` > `Card bg-sidebar p-2.5` > `rounded-xl bg-background shadow-md`
        div().w_full().max_w(px(1024.)).mx_auto().child(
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
                                    .flex_col()
                                    .flex_1()
                                    .gap_1p5()
                                    .child(card::icon_title(Lucide::Globe, "DNS Providers"))
                                    .child(card::description(
                                        "Connect a DNS provider so Dokploy can create the A/CNAME record for a domain instead of you setting it up by hand.",
                                    )),
                            )
                            .children(add_button),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .min_h(vh * 0.6)
                            .px_6()
                            .py_8()
                            .border_t_1()
                            .border_color(color::border())
                            .child(content),
                    ),
            ),
        )
    }
}
