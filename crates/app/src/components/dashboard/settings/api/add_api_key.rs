//! ≈ `components/dashboard/settings/api/add-api-key.tsx` (`AddApiKey`): diálogo para xerar
//! unha API key e, ao creala, outro que a amosa unha soa vez para copiala.
//!
//! O segredo só vive no diálogo de éxito (nin se garda nin se rexistra): ao pechalo pérdese,
//! como en Dokploy.

use dokploy_api::routers::{organization, user};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::shared::select_field;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::{form, sonner, switch};
use crate::globals::{color, radius};
use crate::utils::{api, session};

/// `API_KEY_NAME_MAX_LENGTH` de `lib/api-keys.ts`.
pub const API_KEY_NAME_MAX_LENGTH: usize = 32;

const DAY: u64 = 60 * 60 * 24;
/// `EXPIRATION_OPTIONS` (segundos).
const EXPIRATION_OPTIONS: [(u64, &str); 6] = [
    (0, "Never"),
    (DAY, "1 day"),
    (DAY * 7, "7 days"),
    (DAY * 30, "30 days"),
    (DAY * 90, "90 days"),
    (DAY * 365, "1 year"),
];
/// `TIME_WINDOW_OPTIONS` (ms).
const TIME_WINDOW_OPTIONS: [(u64, &str); 6] = [
    (60 * 1000, "1 minute"),
    (5 * 60 * 1000, "5 minutes"),
    (15 * 60 * 1000, "15 minutes"),
    (30 * 60 * 1000, "30 minutes"),
    (60 * 60 * 1000, "1 hour"),
    (24 * 60 * 60 * 1000, "1 day"),
];
/// `REFILL_INTERVAL_OPTIONS` (ms).
const REFILL_INTERVAL_OPTIONS: [(u64, &str); 6] = [
    (60 * 60 * 1000, "1 hour"),
    (6 * 60 * 60 * 1000, "6 hours"),
    (12 * 60 * 60 * 1000, "12 hours"),
    (24 * 60 * 60 * 1000, "1 day"),
    (7 * 24 * 60 * 60 * 1000, "7 days"),
    (30 * 24 * 60 * 60 * 1000, "30 days"),
];

fn options(list: &[(u64, &'static str)]) -> Vec<(String, &'static str)> {
    list.iter().map(|(v, l)| (v.to_string(), *l)).collect()
}

/// `apiKeyNameSchema`
pub fn validate_name(name: &str) -> Option<String> {
    if name.is_empty() {
        Some("Name is required".into())
    } else if name.chars().count() > API_KEY_NAME_MAX_LENGTH {
        Some(format!("Name must be at most {API_KEY_NAME_MAX_LENGTH} characters"))
    } else {
        None
    }
}

/// `Number.parseInt(value, 10)` dun `<Input type="number">` (baleiro → `null`).
fn parse_number(raw: &str) -> Option<u64> {
    let digits: String = raw.trim().chars().take_while(char::is_ascii_digit).collect();
    digits.parse().ok()
}

pub struct AddApiKey {
    name: Entity<InputState>,
    prefix: Entity<InputState>,
    expires_in: Entity<select_field::State>,
    organization: Entity<select_field::State>,
    rate_limit_enabled: bool,
    rate_limit_time_window: Entity<select_field::State>,
    rate_limit_max: Entity<InputState>,
    remaining: Entity<InputState>,
    refill_amount: Entity<InputState>,
    refill_interval: Entity<select_field::State>,
    name_error: Option<String>,
    organization_error: Option<&'static str>,
    pending: bool,
}

/// `<DialogTrigger>Generate New Key</DialogTrigger>`
pub fn open(window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| AddApiKey::new(window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(576.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Generate API Key"))
                    .child(form::description(
                        "Create a new API key for accessing the API. You can set an expiration date and a custom prefix for better organization.",
                    )),
            )
            .child(view.clone())
    });
}

impl AddApiKey {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let input = |placeholder: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        let organization = select_field::state("", Vec::<(String, String)>::new(), window, cx);
        // `api.organization.all.useQuery()`
        let request = api::call(cx, |c| async move { organization::all(&c).await });
        let target = organization.clone();
        cx.spawn_in(window, async move |_, cx| {
            if let Ok(orgs) = request.await {
                cx.update(|window, cx| {
                    select_field::set_options(&target, orgs.into_iter().map(|o| (o.id, o.name)), window, cx);
                })
                .ok();
            }
        })
        .detach();
        Self {
            name: input("My API Key", window, cx),
            prefix: input("my_app", window, cx),
            expires_in: select_field::state("0", options(&EXPIRATION_OPTIONS), window, cx),
            organization,
            rate_limit_enabled: false,
            rate_limit_time_window: select_field::state("", options(&TIME_WINDOW_OPTIONS), window, cx),
            rate_limit_max: input("100", window, cx),
            remaining: input("Leave empty for unlimited", window, cx),
            refill_amount: input("Amount to refill", window, cx),
            refill_interval: select_field::state("", options(&REFILL_INTERVAL_OPTIONS), window, cx),
            name_error: None,
            organization_error: None,
            pending: false,
        }
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let name = form::value(&self.name, cx);
        let organization_id = select_field::value(&self.organization, cx);
        self.name_error = validate_name(&name);
        self.organization_error = organization_id.is_empty().then_some("Organization is required");
        if self.name_error.is_some() || self.organization_error.is_some() {
            cx.notify();
            return;
        }
        let number = |state: &Entity<InputState>, cx: &App| parse_number(&form::value(state, cx)).filter(|n| *n > 0);
        let select_number = |state: &Entity<select_field::State>, cx: &App| {
            select_field::value(state, cx).parse::<u64>().ok().filter(|n| *n > 0)
        };
        let prefix = form::value(&self.prefix, cx);
        let input = user::CreateApiKey {
            name,
            prefix: (!prefix.is_empty()).then_some(prefix),
            expires_in: select_number(&self.expires_in, cx),
            metadata: user::ApiKeyMetadata { organization_id },
            rate_limit_enabled: self.rate_limit_enabled,
            rate_limit_time_window: select_number(&self.rate_limit_time_window, cx),
            rate_limit_max: number(&self.rate_limit_max, cx),
            remaining: number(&self.remaining, cx),
            refill_amount: number(&self.refill_amount, cx),
            refill_interval: select_number(&self.refill_interval, cx),
        };
        self.pending = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { user::create_api_key(&c, &input).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(created) => {
                        window.close_dialog(cx);
                        session::reload(cx);
                        open_success(created.key, window, cx);
                    }
                    Err(_) => {
                        sonner::error("Failed to generate API key", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

/// `space-y-4 rounded-lg border p-4` cun `<h3 className="text-lg font-medium">`.
fn section(title: &'static str) -> Div {
    div()
        .flex()
        .flex_col()
        .gap_4()
        .p_4()
        .border_1()
        .border_color(color::border())
        .rounded(radius::lg())
        .child(div().text_lg().font_weight(FontWeight::MEDIUM).child(title))
}

impl Render for AddApiKey {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_cloud = session::session(cx).read(cx).is_cloud;
        let enabled = self.rate_limit_enabled;

        let rate_limiting = if is_cloud {
            section("Rate Limiting").gap_2().child(form::description("API keys are limited to 300 requests per minute."))
        } else {
            section("Rate Limiting")
                .child(
                    div()
                        .flex()
                        .flex_row()
                        .items_center()
                        .justify_between()
                        .p_3()
                        .border_1()
                        .border_color(color::border())
                        .rounded(radius::lg())
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_0p5()
                                .child(form::label("Enable Rate Limiting"))
                                .child(form::description("Limit the number of requests within a time window")),
                        )
                        .child(switch::switch(
                            "rate-limit-enabled",
                            enabled,
                            false,
                            cx.listener(move |this, _, _, cx| {
                                this.rate_limit_enabled = !enabled;
                                cx.notify();
                            }),
                        )),
                )
                .when(enabled, |el| {
                    el.child(form::field(
                        form::label("Time Window"),
                        select_field::select(&self.rate_limit_time_window, "Select time window"),
                        Some("The duration in which requests are counted"),
                        None,
                    ))
                    .child(form::field(
                        form::label("Maximum Requests"),
                        form::input(&self.rate_limit_max),
                        Some("Maximum number of requests allowed within the time window"),
                        None,
                    ))
                })
        };

        div()
            .id("add-api-key-form")
            .flex()
            .flex_col()
            .gap_4()
            .max_h(px(560.))
            .overflow_y_scroll()
            .child(form::field(
                form::label("Name"),
                form::input(&self.name),
                Some("Maximum 32 characters"),
                self.name_error.clone().map(SharedString::from),
            ))
            .child(form::field(form::label("Prefix"), form::input(&self.prefix), None, None))
            .child(form::field(
                form::label("Expiration"),
                select_field::select(&self.expires_in, "Select expiration time"),
                None,
                None,
            ))
            .child(form::field(
                form::label("Organization"),
                select_field::select(&self.organization, "Select organization"),
                None,
                self.organization_error.map(SharedString::from),
            ))
            .child(rate_limiting)
            .child(
                section("Request Limiting")
                    .child(form::field(
                        form::label("Total Request Limit"),
                        form::input(&self.remaining),
                        Some("Total number of requests allowed (leave empty for unlimited)"),
                        None,
                    ))
                    .child(form::field(
                        form::label("Refill Amount"),
                        form::input(&self.refill_amount),
                        Some("Number of requests to add on each refill"),
                        None,
                    ))
                    .child(form::field(
                        form::label("Refill Interval"),
                        select_field::select(&self.refill_interval, "Select refill interval"),
                        Some("How often to refill the request limit"),
                        None,
                    )),
            )
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_3()
                    .pt_4()
                    .child(
                        Button::new("cancel-api-key")
                            .variant(Variant::Outline)
                            .on_click(|_, window, cx| window.close_dialog(cx))
                            .child("Cancel"),
                    )
                    .child(
                        Button::new("generate-api-key-submit")
                            .loading(self.pending)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .child("Generate"),
                    ),
            )
    }
}

/// "API Key Generated Successfully": a única vez que se ve a key.
fn open_success(key: String, window: &mut Window, cx: &mut App) {
    let key: SharedString = key.into();
    window.open_dialog(cx, move |dialog, _, _| {
        let copy = key.clone();
        dialog
            .w(px(576.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("API Key Generated Successfully"))
                    .child(form::description("Please copy your API key now. You won't be able to see it again!")),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .mt_4()
                    // `<CodeEditor className="font-mono text-sm break-all" readOnly>`
                    .child(
                        div()
                            .p_3()
                            .rounded(radius::md())
                            .border_1()
                            .border_color(color::border())
                            .bg(color::alpha(color::input(), 0.3))
                            .font_family("monospace")
                            .text_sm()
                            .child(key.clone()),
                    )
                    .child(
                        div()
                            .flex()
                            .justify_end()
                            .gap_3()
                            .child(
                                Button::new("copy-api-key")
                                    .on_click(move |_, _, cx| {
                                        cx.write_to_clipboard(ClipboardItem::new_string(copy.to_string()));
                                        sonner::success("API key copied to clipboard", None, cx);
                                    })
                                    .child("Copy to Clipboard"),
                            )
                            .child(
                                Button::new("close-api-key")
                                    .variant(Variant::Outline)
                                    .on_click(|_, window, cx| window.close_dialog(cx))
                                    .child("Close"),
                            ),
                    ),
            )
    });
}

#[cfg(test)]
mod tests {
    use super::{parse_number, validate_name};

    #[test]
    fn name_rules() {
        assert!(validate_name("").is_some());
        assert!(validate_name("CLI").is_none());
        assert!(validate_name(&"x".repeat(33)).is_some());
    }

    #[test]
    fn numbers_like_parse_int() {
        assert_eq!(parse_number(""), None);
        assert_eq!(parse_number("100"), Some(100));
        assert_eq!(parse_number("12abc"), Some(12));
    }
}
