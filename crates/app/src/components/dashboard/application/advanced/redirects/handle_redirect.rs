//! ≈ `advanced/redirects/handle-redirect.tsx`: diálogo para crear ou editar unha redirección.

use dokploy_api::routers::redirects;
use dokploy_api::schema::redirects::RedirectInput;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::advanced::{ServiceData, reload};
use crate::components::dashboard::shared::form_select::{FormSelect, FormSelectEvent, SelectOption};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::{dialog, form, sonner, switch};
use crate::globals::{color, radius};
use crate::utils::api::{self, error_message};

/// `redirectPresets`: (id, label, regex, permanent, replacement).
const PRESETS: &[(&str, &str, &str, bool, &str)] = &[
    ("to-www", "Redirect to www", "^https?://(?:www.)?(.+)", true, "https://www.${1}"),
    ("to-non-www", "Redirect to non-www", "^https?://www.(.+)", true, "https://${1}"),
];

pub struct HandleRedirect {
    service: Entity<ServiceData>,
    redirect_id: Option<String>,
    preset: Entity<FormSelect>,
    regex: Entity<InputState>,
    replacement: Entity<InputState>,
    permanent: bool,
    errors: [Option<SharedString>; 2],
    api_error: Option<SharedString>,
    pending: bool,
    _subscription: Subscription,
}

/// Abre o diálogo "Redirects".
pub fn open(service: Entity<ServiceData>, redirect_id: Option<String>, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| HandleRedirect::new(service, redirect_id, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(512.))
            .title(dialog::header(
                "Redirects",
                Some("Redirects are used to redirect requests to another url.".into()),
            ))
            .child(view.clone())
    });
}

impl HandleRedirect {
    fn new(service: Entity<ServiceData>, redirect_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let preset = FormSelect::build(
            "No preset selected",
            PRESETS.iter().map(|(id, label, ..)| SelectOption::new(*id, *label)).collect(),
            cx,
        );
        // `onPresetSelect`: enche o formulario co preset.
        let subscription = cx.subscribe_in(&preset, window, |this, select, _: &FormSelectEvent, window, cx| {
            let id = select.read(cx).selected().unwrap_or_default().to_string();
            if let Some((_, _, regex, permanent, replacement)) = PRESETS.iter().find(|p| p.0 == id) {
                form::set_value(&this.regex, *regex, window, cx);
                form::set_value(&this.replacement, *replacement, window, cx);
                this.permanent = *permanent;
                cx.notify();
            }
        });

        if let Some(id) = redirect_id.clone() {
            let request = api::call(cx, move |c| async move { redirects::one(&c, &id).await });
            cx.spawn_in(window, async move |this, cx| {
                if let Ok(r) = request.await {
                    this.update_in(cx, |this, window, cx| {
                        form::set_value(&this.regex, r.regex.clone(), window, cx);
                        form::set_value(&this.replacement, r.replacement.clone(), window, cx);
                        this.permanent = r.permanent;
                        cx.notify();
                    })
                    .ok();
                }
            })
            .detach();
        }

        Self {
            service,
            redirect_id,
            preset,
            regex: form::input_state("^http://localhost/(.*)", window, cx),
            replacement: form::input_state("http://mydomain/$1", window, cx),
            permanent: false,
            errors: [None, None],
            api_error: None,
            pending: false,
            _subscription: subscription,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (regex, replacement) = (form::value(&self.regex, cx), form::value(&self.replacement, cx));
        self.errors = [
            regex.is_empty().then(|| "Regex required".into()),
            replacement.is_empty().then(|| "Replacement required".into()),
        ];
        if self.errors.iter().any(Option::is_some) {
            cx.notify();
            return;
        }
        let editing = self.redirect_id.is_some();
        let input = RedirectInput {
            redirect_id: self.redirect_id.clone(),
            application_id: (!editing).then(|| self.service.read(cx).id.clone()),
            regex,
            replacement,
            permanent: self.permanent,
        };
        self.pending = true;
        self.api_error = None;
        cx.notify();
        let request = api::call(cx, move |c| async move {
            if editing { redirects::update(&c, &input).await } else { redirects::create(&c, &input).await }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success(if editing { "Redirect Updated" } else { "Redirect Created" }, None, cx);
                        reload(&this.service, cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        this.api_error = Some(error_message(&err).into());
                        sonner::error(
                            if editing { "Error updating the redirect" } else { "Error creating the redirect" },
                            cx,
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for HandleRedirect {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let label = |t: &'static str| form::label(t);
        let permanent = self.permanent;
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.api_error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(form::field(label("Presets"), self.preset.clone(), None, None))
            // `<Separator />`
            .child(div().h_px().w_full().bg(color::border()))
            .child(form::field(label("Regex"), form::input(&self.regex), None, self.errors[0].clone()))
            .child(form::field(label("Replacement"), form::input(&self.replacement), None, self.errors[1].clone()))
            .child(
                div()
                    .flex()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .p_3()
                    .mt_4()
                    .rounded(radius::lg())
                    .border_1()
                    .border_color(color::border())
                    .shadow_xs()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_0p5()
                            .child(form::label("Permanent"))
                            .child(form::description(
                                "Set the permanent option to true to apply a permanent redirection.",
                            )),
                    )
                    .child(switch::switch(
                        "redirect-permanent",
                        permanent,
                        false,
                        cx.listener(move |this, _, _, cx| {
                            this.permanent = !permanent;
                            cx.notify();
                        }),
                    )),
            )
            .child(
                div().flex().justify_end().child(
                    Button::new("submit-redirect")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child(if self.redirect_id.is_some() { "Update" } else { "Create" }),
                ),
            )
    }
}
