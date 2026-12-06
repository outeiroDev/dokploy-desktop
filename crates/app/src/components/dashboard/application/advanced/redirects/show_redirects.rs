//! ≈ `advanced/redirects/show-redirects.tsx`: redireccións (middleware de Traefik) da aplicación.

use dokploy_api::routers::redirects;
use dokploy_api::schema::redirects::Redirect;
use gpui_kit::*;

use super::handle_redirect;
use crate::components::dashboard::application::advanced::{ServiceData, reload};
use crate::components::dashboard::shared::layout;
use crate::components::shared::dialog_action;
use crate::components::ui::button::Button;
use crate::components::ui::card;
use crate::components::ui::icon::Lucide;
use crate::utils::api::{self, OnError};

pub struct ShowRedirects {
    service: Entity<ServiceData>,
    removing: bool,
    _observe: Subscription,
}

impl ShowRedirects {
    pub fn new(service: Entity<ServiceData>, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe(&service, |_, _, cx| cx.notify());
        Self {
            service,
            removing: false,
            _observe: observe,
        }
    }

    fn add_button(&self, id: &'static str) -> Button {
        let service = self.service.clone();
        Button::new(id)
            .on_click(move |_, window, cx| handle_redirect::open(service.clone(), None, window, cx))
            .child("Add Redirect")
    }

    fn delete(&mut self, redirect_id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.removing = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { redirects::delete(&c, &redirect_id).await });
        api::mutate(
            request,
            "Redirect deleted successfully",
            OnError::Toast("Error deleting redirect"),
            window,
            cx,
            |this, _, _, cx| {
                this.removing = false;
                reload(&this.service, cx);
            },
        );
    }

    fn row(&self, ix: usize, p: &Redirect, cx: &Context<Self>) -> Div {
        let (service, id) = (self.service.clone(), p.redirect_id.clone());
        let this = cx.entity().downgrade();
        let delete_id = p.redirect_id.clone();
        layout::list_row(
            [
                layout::detail("Regex", p.regex.clone()),
                layout::detail("Replacement", p.replacement.clone()),
                layout::detail("Permanent", if p.permanent { "Yes" } else { "No" }),
            ],
            div()
                .flex()
                .gap_4()
                .child(
                    layout::edit_button(("redirect-edit", ix))
                        .on_click(move |_, window, cx| handle_redirect::open(service.clone(), Some(id.clone()), window, cx)),
                )
                .child(layout::delete_button(("redirect-delete", ix)).loading(self.removing).on_click(
                    move |_, window, cx| {
                        let (this, id) = (this.clone(), delete_id.clone());
                        dialog_action::confirm(
                            window,
                            cx,
                            "Delete Redirect",
                            "Are you sure you want to delete this redirect?",
                            move |window, cx| {
                                this.update(cx, |this, cx| this.delete(id.clone(), window, cx)).ok();
                            },
                        );
                    },
                )),
        )
    }
}

impl Render for ShowRedirects {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let redirects: Option<Vec<Redirect>> = self
            .service
            .read(cx)
            .list_value("redirects")
            .map(|v| serde_json::from_value(v).unwrap_or_default());
        let has_redirects = redirects.as_ref().is_some_and(|p| !p.is_empty());

        let body = match &redirects {
            Some(list) if list.is_empty() => layout::empty_state(
                Lucide::Split,
                "No redirects configured",
                Some(self.add_button("add-redirect-empty").into_any_element()),
            ),
            _ => div()
                .flex()
                .flex_col()
                .pt_2()
                .child(
                    div().flex().flex_col().gap_6().children(
                        redirects
                            .iter()
                            .flatten()
                            .enumerate()
                            .map(|(ix, p)| self.row(ix, p, cx)),
                    ),
                ),
        };

        let mut header = card::card_header()
            .flex_row()
            .flex_wrap()
            .justify_between()
            .gap_4()
            .child(layout::header_text(
                "Redirects",
                "If you want to redirect requests to this application use the following config to setup the redirects",
            ));
        if has_redirects {
            header = header.child(self.add_button("add-redirect"));
        }
        layout::card()
            .child(header)
            .child(card::card_content().flex().flex_col().gap_4().child(body))
    }
}
