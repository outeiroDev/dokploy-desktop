//! ≈ `components/proprietary/sso/scim-dialog.tsx` (`ScimDialog`): URL do endpoint SCIM 2.0,
//! lista de provedores SCIM e borrado.
//!
//! "Generate" abre a web: `scim.generateToken` chama a `auth.generateSCIMToken` de
//! better-auth cos headers da petición, e better-auth só recoñece a sesión pola cookie do
//! navegador (coa `x-api-key` falla sempre). Por iso tampouco se pinta aquí o bloque do
//! token recén creado (`justCreatedToken`): o token só se ve na web, unha vez.

use dokploy_api::routers::proprietary::scim::{self, ScimProvider};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::*;

use crate::components::dashboard::application::form;
use crate::components::dashboard::settings::servers::ui::{self, fetch};
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{self, Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};

/// Abre o diálogo (`<ScimDialog>{children}</ScimDialog>`).
pub fn open(window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| ScimDialog::new(window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(560.))
            .title(ui::dialog_header(
                div().flex().items_center().gap_2().child(icon(Lucide::KeyRound).size_5()).child("SCIM provisioning"),
                Some(
                    "Automatically provision, update, and deactivate users from your identity provider (Okta, Entra ID, etc.). Configure the SCIM endpoint below in your IdP.",
                ),
            ))
            .child(view.clone())
    });
}

pub struct ScimDialog {
    /// `scim.listProviders` (`None` = `isPending`).
    providers: Option<Vec<ScimProvider>>,
    new_provider_id: Entity<InputState>,
    is_deleting: bool,
    _subs: Vec<Subscription>,
}

impl ScimDialog {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let new_provider_id = form::input_state("okta, entra, jumpcloud...", window, cx);
        let subs = vec![cx.observe(&new_provider_id, |_, _, cx| cx.notify())];
        let mut this = Self {
            providers: None,
            new_provider_id,
            is_deleting: false,
            _subs: subs,
        };
        this.refetch(cx);
        this
    }

    fn refetch(&mut self, cx: &mut Context<Self>) {
        fetch(cx, |c| async move { scim::list_providers(&c).await }, |this: &mut Self, r, _| {
            this.providers = Some(r.unwrap_or_default());
        });
    }

    /// `handleDelete(providerId)`
    fn delete(&mut self, provider_id: String, cx: &mut Context<Self>) {
        self.is_deleting = true;
        fetch(cx, move |c| async move { scim::delete_provider(&c, &provider_id).await }, |this: &mut Self, r, cx| {
            this.is_deleting = false;
            match r {
                Ok(()) => {
                    sonner::success("SCIM provider removed", None, cx);
                    this.refetch(cx);
                }
                Err(err) => {
                    sonner::error(ui::message(&err), cx);
                }
            }
        });
        cx.notify();
    }

    fn provider_row(&self, index: usize, provider: &ScimProvider, cx: &mut Context<Self>) -> Div {
        let this = cx.entity().downgrade();
        let id = provider.provider_id.clone();
        div()
            .flex()
            .items_center()
            .gap_2()
            .rounded(radius::md())
            .border_1()
            .border_color(color::border())
            .bg(color::alpha(color::muted(), 0.3))
            .px_3()
            .py_2()
            .child(div().flex_1().font_family("monospace").text_sm().child(provider.provider_id.clone()))
            .child(
                Button::new(("delete-scim-provider", index))
                    .variant(Variant::Ghost)
                    .size(Size::IconSm)
                    .disabled(self.is_deleting)
                    .on_click(move |_, window, cx| {
                        let (this, id) = (this.clone(), id.clone());
                        dialog_action::confirm_destructive(
                            window,
                            cx,
                            "Remove SCIM provider",
                            format!(
                                "Remove \"{id}\"? Existing provisioned users will stay but the IdP will no longer be able to sync."
                            ),
                            move |_, cx| {
                                let id = id.clone();
                                this.update(cx, |this, cx| this.delete(id, cx)).ok();
                            },
                        );
                    })
                    .child(icon::trash_2().size_3p5().text_color(color::destructive())),
            )
    }
}

fn small_label(text: &'static str) -> Div {
    div().text_xs().font_weight(FontWeight::MEDIUM).text_color(color::muted_foreground()).child(text)
}

impl Render for ScimDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let scim_url = format!("{}/api/auth/scim/v2", super::base_url(cx));
        let has_id = !self.new_provider_id.read(cx).value().trim().is_empty();
        let list = match self.providers.clone() {
            None => div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .py_4()
                .child(ui::spinner("scim-loading"))
                .child(div().text_sm().text_color(color::muted_foreground()).child("Loading..."))
                .into_any_element(),
            Some(providers) if providers.is_empty() => div()
                .rounded(radius::md())
                .border_1()
                .border_dashed()
                .border_color(color::border())
                .bg(color::alpha(color::muted(), 0.3))
                .px_3()
                .py_4()
                .text_center()
                .text_sm()
                .text_color(color::muted_foreground())
                .child("No SCIM providers configured yet.")
                .into_any_element(),
            Some(providers) => div()
                .flex()
                .flex_col()
                .gap_2()
                .children(providers.iter().enumerate().map(|(i, p)| self.provider_row(i, p, cx)))
                .into_any_element(),
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .py_2()
            .child(
                div().flex().flex_col().gap_1().child(small_label("SCIM 2.0 endpoint URL")).child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(
                            div()
                                .flex_1()
                                .rounded(radius::md())
                                .bg(color::muted())
                                .px_2()
                                .py_1p5()
                                .font_family("monospace")
                                .text_xs()
                                .child(scim_url.clone()),
                        )
                        .child(
                            Button::new("copy-scim-url")
                                .variant(Variant::Outline)
                                .size(Size::IconSm)
                                .on_click(move |_, _, cx| ui::copy(scim_url.clone(), "Endpoint URL copied", cx))
                                .child(icon(Lucide::Copy).size_3p5()),
                        ),
                ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(form::label("Generate token for a new provider"))
                    .child(
                        div()
                            .flex()
                            .gap_2()
                            .child(div().flex_1().child(form::text_input(&self.new_provider_id).font_family("monospace")))
                            .child(
                                Button::new("generate-scim-token")
                                    .size(Size::Sm)
                                    .disabled(!has_id)
                                    // Ver a cabeceira: o token só se pode xerar na web.
                                    .on_click(|_, _, cx| super::open_in_web(cx))
                                    .child(icon(Lucide::Plus))
                                    .child("Generate"),
                            ),
                    )
                    .child(div().text_xs().text_color(color::muted_foreground()).child(
                        "Choose a unique identifier for this IdP connection (lowercase, alphanumeric, dashes).",
                    )),
            )
            .child(div().flex().flex_col().gap_2().child(form::label("Existing providers")).child(list))
            .child(
                div().flex().justify_end().child(
                    Button::new("close-scim")
                        .variant(Variant::Outline)
                        .on_click(|_, window, cx| window.close_dialog(cx))
                        .child("Close"),
                ),
            )
    }
}
