//! ≈ `advanced/security/show-security.tsx`: basic auth da aplicación.

use dokploy_api::routers::security;
use dokploy_api::schema::security::Security;
use gpui_kit::component::input::InputState;
use gpui_kit::*;

use super::handle_security;
use crate::components::dashboard::application::advanced::{ServiceData, reload};
use crate::components::dashboard::shared::layout;
use crate::components::shared::dialog_action;
use crate::components::ui::button::Button;
use crate::components::ui::icon::Lucide;
use crate::components::ui::{card, form};
use crate::globals::{color, radius};
use crate::utils::api::{self, OnError};

struct Row {
    security_id: String,
    username: Entity<InputState>,
    /// `ToggleVisibilityInput`
    password: Entity<InputState>,
}

pub struct ShowSecurity {
    service: Entity<ServiceData>,
    rows: Option<Vec<Row>>,
    removing: bool,
    _observe: Subscription,
}

impl ShowSecurity {
    pub fn new(service: Entity<ServiceData>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let observe = cx.observe_in(&service, window, |this, _, window, cx| this.sync(window, cx));
        let mut this = Self {
            service,
            rows: None,
            removing: false,
            _observe: observe,
        };
        this.sync(window, cx);
        this
    }

    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(list) = self.service.read(cx).list_value("security") else {
            return;
        };
        let list: Vec<Security> = serde_json::from_value(list).unwrap_or_default();
        let rows = list
            .into_iter()
            .map(|s| {
                let username = cx.new(|cx| {
                    let mut state = InputState::new(window, cx);
                    state.set_value(s.username.clone(), window, cx);
                    state.set_disabled(true, cx);
                    state
                });
                let password = cx.new(|cx| {
                    let mut state = InputState::new(window, cx).masked(true);
                    state.set_value(s.password.clone(), window, cx);
                    state.set_disabled(true, cx);
                    state
                });
                Row {
                    security_id: s.security_id,
                    username,
                    password,
                }
            })
            .collect();
        self.rows = Some(rows);
        cx.notify();
    }

    fn add_button(&self, id: &'static str) -> Button {
        let service = self.service.clone();
        Button::new(id)
            .on_click(move |_, window, cx| handle_security::open(service.clone(), None, window, cx))
            .child("Add Security")
    }

    fn delete(&mut self, security_id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.removing = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { security::delete(&c, &security_id).await });
        api::mutate(
            request,
            "Security deleted successfully",
            OnError::Toast("Error deleting security"),
            window,
            cx,
            |this, _, _, cx| {
                this.removing = false;
                reload(&this.service, cx);
            },
        );
    }

    fn row(&self, ix: usize, row: &Row, cx: &Context<Self>) -> Div {
        let (service, id) = (self.service.clone(), row.security_id.clone());
        let this = cx.entity().downgrade();
        let delete_id = row.security_id.clone();
        let field = |label: &'static str, control: AnyElement| {
            div().flex().flex_col().gap_2().flex_1().child(form::label(label)).child(control)
        };
        div()
            .flex()
            .w_full()
            .items_center()
            .justify_between()
            .gap_10()
            .p_4()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .child(
                div()
                    .flex()
                    .flex_1()
                    .gap_8()
                    .child(field("Username", form::input(&row.username).disabled(true).into_any_element()))
                    .child(field(
                        "Password",
                        form::input(&row.password).mask_toggle().disabled(true).into_any_element(),
                    )),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .gap_2()
                    .child(
                        layout::edit_button(("security-edit", ix))
                            .on_click(move |_, window, cx| handle_security::open(service.clone(), Some(id.clone()), window, cx)),
                    )
                    .child(layout::delete_button(("security-delete", ix)).loading(self.removing).on_click(
                        move |_, window, cx| {
                            let (this, id) = (this.clone(), delete_id.clone());
                            dialog_action::confirm(
                                window,
                                cx,
                                "Delete Security",
                                "Are you sure you want to delete this security?",
                                move |window, cx| {
                                    this.update(cx, |this, cx| this.delete(id.clone(), window, cx)).ok();
                                },
                            );
                        },
                    )),
            )
    }
}

impl Render for ShowSecurity {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let has_rows = self.rows.as_ref().is_some_and(|r| !r.is_empty());
        let body = match &self.rows {
            Some(rows) if rows.is_empty() => layout::empty_state(
                Lucide::LockKeyhole,
                "No security configured",
                Some(self.add_button("add-security-empty").into_any_element()),
            ),
            _ => div().flex().flex_col().pt_2().child(
                div().flex().flex_col().gap_6().children(
                    self.rows
                        .iter()
                        .flatten()
                        .enumerate()
                        .map(|(ix, r)| self.row(ix, r, cx)),
                ),
            ),
        };
        let mut header = card::card_header()
            .flex_row()
            .flex_wrap()
            .justify_between()
            .gap_4()
            .child(layout::header_text("Security", "Add basic auth to your application"));
        if has_rows {
            header = header.child(self.add_button("add-security"));
        }
        layout::card()
            .child(header)
            .child(card::card_content().flex().flex_col().gap_4().child(body))
    }
}
