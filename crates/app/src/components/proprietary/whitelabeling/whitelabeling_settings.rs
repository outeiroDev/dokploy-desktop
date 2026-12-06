//! ≈ `components/proprietary/whitelabeling/whitelabeling-settings.tsx` (`WhitelabelingSettings`):
//! Branding, logos para tema claro, CSS, ligazóns, páxinas de erro e "Forgot Password",
//! coa vista previa en vivo.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use dokploy_api::routers::proprietary::whitelabeling::{self, WhitelabelingConfig};
use gpui_kit::component::input::{Editor, EditorState, InputState, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use regex::Regex;

use super::whitelabeling_preview::{PreviewConfig, WhitelabelingPreview};
use crate::components::dashboard::application::form;
use crate::components::dashboard::settings::servers::ui;
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::switch::switch;
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::utils::api;

const URL_MESSAGE: &str = "Only http:// and https:// URLs are allowed";
const EMAIL_MESSAGE: &str = "Enter a valid email address";

/// `safeUrlField` (e os tres de tema claro con `dualModeBranding`).
const URL_FIELDS: [&str; 6] = ["logoUrl", "faviconUrl", "loginLogoUrl", "supportUrl", "docsUrl", "ogImageUrl"];
const LIGHT_FIELDS: [&str; 3] = ["logoLightUrl", "loginLogoLightUrl", "faviconLightUrl"];

static HTTP_URL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"(?i)^https?://").expect("regex"));
static EMAIL: LazyLock<Regex> = LazyLock::new(|| Regex::new(r"^[^\s@]+@[^\s@]+\.[^\s@]+$").expect("regex"));

/// Os campos de texto (`name`, etiqueta, placeholder, descrición).
struct Field {
    name: &'static str,
    label: &'static str,
    placeholder: &'static str,
    description: Option<&'static str>,
}

const fn field(
    name: &'static str,
    label: &'static str,
    placeholder: &'static str,
    description: Option<&'static str>,
) -> Field {
    Field {
        name,
        label,
        placeholder,
        description,
    }
}

const BRANDING: [Field; 6] = [
    field("appName", "Application Name", "Dokploy", Some("Replaces \"Dokploy\" across the entire interface.")),
    field(
        "appDescription",
        "Application Description",
        "The Open Source alternative to Netlify, Vercel, Heroku.",
        Some("Tagline shown on the login/onboarding pages. Defaults to the standard Dokploy description if empty."),
    ),
    field(
        "logoUrl",
        "Logo URL",
        "https://example.com/logo.svg",
        Some("Main logo shown in the sidebar and header. Recommended size: 128x128px."),
    ),
    field(
        "loginLogoUrl",
        "Login Page Logo URL",
        "https://example.com/login-logo.svg",
        Some("Logo displayed on the login page. If empty, the main logo is used."),
    ),
    field(
        "faviconUrl",
        "Favicon URL",
        "https://example.com/favicon.ico",
        Some("Browser tab icon. Supports .ico, .png, and .svg formats."),
    ),
    field(
        "ogImageUrl",
        "OG Image URL",
        "https://example.com/og.png",
        Some("Open Graph image used for link previews on social media and messaging platforms. Recommended size: 1200x630px."),
    ),
];

const LIGHT: [Field; 3] = [
    field("logoLightUrl", "Logo URL", "https://example.com/logo-light.svg", None),
    field("loginLogoLightUrl", "Login Page Logo URL", "https://example.com/login-logo-light.svg", None),
    field(
        "faviconLightUrl",
        "Favicon URL",
        "https://example.com/favicon-light.ico",
        Some("Follows the browser/OS theme, not the website theme."),
    ),
];

const LINKS: [Field; 3] = [
    field("footerText", "Footer Text", "Powered by Your Company", Some("Custom text displayed in the footer area.")),
    field(
        "supportUrl",
        "Support URL",
        "https://support.example.com",
        Some("Custom URL for the \"Support\" link in the sidebar."),
    ),
    field(
        "docsUrl",
        "Documentation URL",
        "https://docs.example.com",
        Some("Custom URL for the \"Documentation\" link in the sidebar."),
    ),
];

const ERROR_TITLE: Field = field("errorPageTitle", "Error Page Title", "Something went wrong", None);
const SUPPORT_EMAIL: Field = field(
    "supportEmail",
    "Support Email",
    "support@example.com",
    Some("Email address for the \"Get Support\" button. Required to enable the custom password reset flow."),
);

/// Valores do formulario (`FormSchema`): os textos por nome, `dualModeBranding` á parte.
pub type Values = BTreeMap<&'static str, String>;

/// `formSchema` (con `superRefine`): erros por campo.
pub fn validate(values: &Values, dual_mode_branding: bool) -> Vec<(&'static str, &'static str)> {
    let get = |k: &str| values.get(k).map(String::as_str).unwrap_or("");
    let mut errors = Vec::new();
    let mut urls: Vec<&'static str> = URL_FIELDS.to_vec();
    if dual_mode_branding {
        urls.extend(LIGHT_FIELDS);
    }
    for name in urls {
        let v = get(name);
        if !v.is_empty() && !HTTP_URL.is_match(v) {
            errors.push((name, URL_MESSAGE));
        }
    }
    let email = get("supportEmail").trim();
    if !email.is_empty() && !EMAIL.is_match(email) {
        errors.push(("supportEmail", EMAIL_MESSAGE));
    }
    errors
}

/// `onSubmit`: `values.x || null` (o email xa sen espazos, polo `.trim()` de zod).
pub fn to_config(values: &Values, dual_mode_branding: bool) -> WhitelabelingConfig {
    let get = |k: &str| {
        let v = values.get(k).cloned().unwrap_or_default();
        let v = if k == "supportEmail" { v.trim().to_string() } else { v };
        (!v.is_empty()).then_some(v)
    };
    WhitelabelingConfig {
        app_name: get("appName"),
        app_description: get("appDescription"),
        logo_url: get("logoUrl"),
        favicon_url: get("faviconUrl"),
        custom_css: get("customCss"),
        login_logo_url: get("loginLogoUrl"),
        support_url: get("supportUrl"),
        docs_url: get("docsUrl"),
        error_page_title: get("errorPageTitle"),
        error_page_description: get("errorPageDescription"),
        footer_text: get("footerText"),
        og_image_url: get("ogImageUrl"),
        password_reset_guide: get("passwordResetGuide"),
        support_email: get("supportEmail"),
        logo_light_url: get("logoLightUrl"),
        login_logo_light_url: get("loginLogoLightUrl"),
        favicon_light_url: get("faviconLightUrl"),
        dual_mode_branding,
    }
}

/// `form.reset({ x: data.x ?? "" })`
pub fn from_config(c: &WhitelabelingConfig) -> Values {
    let pairs: [(&'static str, &Option<String>); 17] = [
        ("appName", &c.app_name),
        ("appDescription", &c.app_description),
        ("logoUrl", &c.logo_url),
        ("faviconUrl", &c.favicon_url),
        ("customCss", &c.custom_css),
        ("loginLogoUrl", &c.login_logo_url),
        ("supportUrl", &c.support_url),
        ("docsUrl", &c.docs_url),
        ("errorPageTitle", &c.error_page_title),
        ("errorPageDescription", &c.error_page_description),
        ("footerText", &c.footer_text),
        ("ogImageUrl", &c.og_image_url),
        ("passwordResetGuide", &c.password_reset_guide),
        ("supportEmail", &c.support_email),
        ("logoLightUrl", &c.logo_light_url),
        ("loginLogoLightUrl", &c.login_logo_light_url),
        ("faviconLightUrl", &c.favicon_light_url),
    ];
    pairs.into_iter().map(|(k, v)| (k, v.clone().unwrap_or_default())).collect()
}

pub struct WhitelabelingSettings {
    /// `isLoading` de `whitelabeling.get`.
    is_loading: bool,
    inputs: BTreeMap<&'static str, Entity<InputState>>,
    error_page_description: Entity<TextareaState>,
    password_reset_guide: Entity<TextareaState>,
    custom_css: Entity<EditorState>,
    dual_mode_branding: bool,
    errors: Vec<(&'static str, &'static str)>,
    is_updating: bool,
    is_resetting: bool,
    preview: Entity<WhitelabelingPreview>,
    _subs: Vec<Subscription>,
}

impl WhitelabelingSettings {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let mut inputs = BTreeMap::new();
        let mut subs = Vec::new();
        for f in BRANDING.iter().chain(LIGHT.iter()).chain(LINKS.iter()).chain([&ERROR_TITLE, &SUPPORT_EMAIL]) {
            let state = form::input_state(f.placeholder, window, cx);
            subs.push(cx.observe(&state, |_, _, cx| cx.notify()));
            inputs.insert(f.name, state);
        }
        let textarea = |placeholder: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| TextareaState::new(window, cx).placeholder(placeholder).rows(3))
        };
        let error_page_description = textarea(
            "We're sorry, but an unexpected error occurred. Please try again later.",
            window,
            cx,
        );
        let password_reset_guide = textarea(
            "To reset your password, please contact your administrator. They will help you regain access to your account.",
            window,
            cx,
        );
        let custom_css = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("css")
                .soft_wrap(true)
                .placeholder("/* Click 'Load Default Styles' to start with the base theme variables */")
        });
        let mut this = Self {
            is_loading: true,
            inputs,
            error_page_description,
            password_reset_guide,
            custom_css,
            dual_mode_branding: false,
            errors: Vec::new(),
            is_updating: false,
            is_resetting: false,
            preview: cx.new(|_| WhitelabelingPreview::new()),
            _subs: subs,
        };
        this.refetch(window, cx);
        this
    }

    /// `refetch()` + o `useEffect` que fai `form.reset(data)`.
    fn refetch(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let request = api::call(cx, |c| async move { whitelabeling::get(&c).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.is_loading = false;
                if let Ok(Some(config)) = result {
                    this.reset_form(&config, window, cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn reset_form(&mut self, config: &WhitelabelingConfig, window: &mut Window, cx: &mut Context<Self>) {
        let values = from_config(config);
        for (name, state) in &self.inputs {
            form::set_input(state, values.get(name).cloned().unwrap_or_default(), window, cx);
        }
        let set_area = |state: &Entity<TextareaState>, v: String, window: &mut Window, cx: &mut Context<Self>| {
            state.update(cx, |s, cx| s.set_value(v, window, cx));
        };
        set_area(&self.error_page_description, values["errorPageDescription"].clone(), window, cx);
        set_area(&self.password_reset_guide, values["passwordResetGuide"].clone(), window, cx);
        let css = values["customCss"].clone();
        self.custom_css.update(cx, |s, cx| s.set_value(css, window, cx));
        self.dual_mode_branding = config.dual_mode_branding;
        self.errors.clear();
    }

    fn values(&self, cx: &App) -> Values {
        let mut values: Values = self.inputs.iter().map(|(k, s)| (*k, s.read(cx).value().to_string())).collect();
        values.insert("errorPageDescription", self.error_page_description.read(cx).value().to_string());
        values.insert("passwordResetGuide", self.password_reset_guide.read(cx).value().to_string());
        values.insert("customCss", self.custom_css.read(cx).value().to_string());
        values
    }

    fn error_for(&self, name: &str) -> Option<&'static str> {
        self.errors.iter().find(|(f, _)| *f == name).map(|(_, e)| *e)
    }

    /// `form.handleSubmit(onSubmit)`
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.is_updating {
            return;
        }
        let values = self.values(cx);
        self.errors = validate(&values, self.dual_mode_branding);
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }
        self.is_updating = true;
        let config = to_config(&values, self.dual_mode_branding);
        let request = api::call(cx, move |c| async move { whitelabeling::update(&c, &config).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.is_updating = false;
                match result {
                    Ok(()) => {
                        sonner::success("Whitelabeling settings updated", None, cx);
                        this.refetch(window, cx);
                    }
                    Err(err) => {
                        let msg = ui::message(&err);
                        sonner::error(
                            if msg.is_empty() { "Failed to update whitelabeling settings".into() } else { msg },
                            cx,
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// `handleReset`
    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.is_resetting = true;
        let request = api::call(cx, |c| async move { whitelabeling::reset(&c).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.is_resetting = false;
                match result {
                    Ok(()) => {
                        sonner::success("Whitelabeling settings reset to defaults", None, cx);
                        this.refetch(window, cx);
                    }
                    Err(err) => {
                        let msg = ui::message(&err);
                        sonner::error(
                            if msg.is_empty() { "Failed to reset whitelabeling settings".into() } else { msg },
                            cx,
                        );
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// `FormField` cun `<Input>`.
    fn input_field(&self, f: &Field) -> Div {
        form::item()
            .child(form::label(f.label))
            .child(form::text_input(&self.inputs[f.name]))
            .when_some(f.description, |el, d| el.child(form::description(d)))
            .when_some(self.error_for(f.name), |el, e| el.child(form::message(e)))
    }

    fn textarea_field(label: &'static str, state: &Entity<TextareaState>, description: Option<&'static str>) -> Div {
        form::item()
            .child(form::label(label))
            .child(Textarea::new(state).min_h(px(80.)))
            .when_some(description, |el, d| el.child(form::description(d)))
    }
}

/// `<Card className="bg-transparent">` con título e descrición.
fn section(title: &'static str, description: &'static str, content: Div) -> Div {
    div()
        .flex()
        .flex_col()
        .rounded(radius::xl())
        .border_1()
        .border_color(color::alpha(color::foreground(), 0.1))
        .text_sm()
        .child(card::card_header().child(card::card_title(title)).child(card::description(description)))
        .child(card::card_content().flex().flex_col().gap_4().child(content))
}

impl Render for WhitelabelingSettings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.is_loading {
            return div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .min_h(window.viewport_size().height * 0.25)
                .child(ui::spin("whitelabeling-loading", icon(Lucide::LoaderCircle).size_6().text_color(color::muted_foreground())))
                .child(div().text_sm().text_color(color::muted_foreground()).child("Loading whitelabeling settings..."))
                .into_any_element();
        }

        // `<WhitelabelingPreview config={form.watch()} />`
        let values = self.values(cx);
        let preview = PreviewConfig {
            app_name: values["appName"].clone(),
            logo_url: values["logoUrl"].clone(),
            logo_light_url: values["logoLightUrl"].clone(),
            dual_mode_branding: self.dual_mode_branding,
            footer_text: values["footerText"].clone(),
        };
        self.preview.update(cx, |p, cx| p.set_config(preview, cx));

        let dual = self.dual_mode_branding;
        let branding = div().flex().flex_col().gap_4().children(BRANDING.iter().map(|f| self.input_field(f)));
        let light = div()
            .flex()
            .flex_col()
            .rounded(radius::xl())
            .border_1()
            .border_color(color::alpha(color::foreground(), 0.1))
            .text_sm()
            .child(
                card::card_header().child(
                    div()
                        .flex()
                        .items_center()
                        .justify_between()
                        .gap_4()
                        .child(
                            div()
                                .flex()
                                .flex_col()
                                .gap_1p5()
                                .child(card::card_title("Light Mode Logos"))
                                .child(card::description(
                                    "Use separate logos for light and dark themes. When enabled, the logos in Branding are used for dark mode.",
                                )),
                        )
                        .child(switch(
                            "dual-mode-branding",
                            dual,
                            false,
                            cx.listener(move |this, _, _, cx| {
                                this.dual_mode_branding = !dual;
                                // `form.clearErrors([...light fields])` ao apagalo.
                                if dual {
                                    this.errors.retain(|(f, _)| !LIGHT_FIELDS.contains(f));
                                }
                                cx.notify();
                            }),
                        )),
                ),
            )
            // `gridTemplateRows: dualModeBranding ? "1fr" : "0fr"`
            .when(dual, |el| {
                el.child(
                    card::card_content()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .children(LIGHT.iter().map(|f| self.input_field(f))),
                )
            });
        let appearance = form::item()
            .child(
                div().flex().items_center().justify_between().child(form::label("Custom CSS")).child(
                    Button::new("load-default-css")
                        .variant(Variant::Outline)
                        .size(Size::Sm)
                        .on_click(cx.listener(|this, _, window, cx| {
                            this.custom_css.update(cx, |s, cx| s.set_value(DEFAULT_CSS_TEMPLATE, window, cx));
                        }))
                        .child("Load Default Styles"),
                ),
            )
            .child(
                div()
                    .h(px(350.))
                    .rounded(radius::md())
                    .border_1()
                    .border_color(color::border())
                    .font_family("monospace")
                    .child(Editor::new(&self.custom_css).h_full()),
            )
            .child(form::description(
                "Inject custom CSS styles globally. Click \"Load Default Styles\" to get the base theme CSS variables as a starting point.",
            ));
        let links = div().flex().flex_col().gap_4().children(LINKS.iter().map(|f| self.input_field(f)));
        let error_pages = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(self.input_field(&ERROR_TITLE))
            .child(Self::textarea_field("Error Page Description", &self.error_page_description, None));
        let forgot = div()
            .flex()
            .flex_col()
            .gap_4()
            .child(Self::textarea_field(
                "Password Reset Guide",
                &self.password_reset_guide,
                Some("Instructions shown to users when they click \"Lost your password?\" on the login page."),
            ))
            .child(self.input_field(&SUPPORT_EMAIL));

        let actions = div()
            .flex()
            .items_center()
            .justify_between()
            .child(
                Button::new("reset-whitelabeling")
                    .variant(Variant::Outline)
                    .loading(self.is_resetting)
                    .on_click(cx.listener(|_, _, window, cx| {
                        let this = cx.entity().downgrade();
                        dialog_action::confirm_destructive(
                            window,
                            cx,
                            "Reset Whitelabeling",
                            "Are you sure you want to reset all whitelabeling settings to their defaults? This action cannot be undone.",
                            move |window, cx| {
                                this.update(cx, |this, cx| this.reset(window, cx)).ok();
                            },
                        );
                    }))
                    .when(!self.is_resetting, |b| b.child(icon(Lucide::RotateCcw)))
                    .child("Reset to Defaults"),
            )
            .child(
                Button::new("save-whitelabeling")
                    .loading(self.is_updating)
                    .disabled(self.is_updating)
                    .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                    .child("Save Changes"),
            );

        div()
            .flex()
            .flex_col()
            .gap_6()
            .child(section(
                "Branding",
                "Customize the application name, logos, and favicon to match your brand identity.",
                branding,
            ))
            .child(light)
            .child(section(
                "Appearance",
                "Customize the look and feel of the application with custom CSS.",
                appearance,
            ))
            .child(section("Links", "Customize the footer text and sidebar links.", links))
            .child(section("Error Pages", "Customize the error page messages shown to users.", error_pages))
            .child(section(
                "Forgot Password",
                "Customize the password reset flow on the login page. When a support email is set, the \"Lost your password?\" link shows your guide and a \"Get Support\" button instead of the default Dokploy reset guide.",
                forgot,
            ))
            .child(actions)
            .child(self.preview.clone())
            .into_any_element()
    }
}

/// `DEFAULT_CSS_TEMPLATE`
const DEFAULT_CSS_TEMPLATE: &str = r#"/* ============================================
   Dokploy Default Theme - CSS Variables
   Modify these values to customize your instance.

   Theme colors use the oklch() color format
   (Tailwind CSS v4). You can use any valid CSS
   color, e.g. oklch(0.6 0.2 250), #3b82f6 or
   hsl(217 91% 60%).

   Chart colors (--chart-*) are the exception:
   they are still declared as raw HSL triples
   (H S% L%) because they get wrapped in hsl(...)
   where they are used.
   ============================================ */

/* ---------- Light Mode ---------- */
:root {
  --background: oklch(1 0 0);
  --foreground: oklch(0.145 0 0);

  --card: oklch(1 0 0);
  --card-foreground: oklch(0.145 0 0);

  --popover: oklch(1 0 0);
  --popover-foreground: oklch(0.145 0 0);

  --primary: oklch(0.205 0 0);
  --primary-foreground: oklch(0.985 0 0);

  --secondary: oklch(0.97 0 0);
  --secondary-foreground: oklch(0.205 0 0);

  --muted: oklch(0.97 0 0);
  --muted-foreground: oklch(0.556 0 0);

  --accent: oklch(0.97 0 0);
  --accent-foreground: oklch(0.205 0 0);

  --destructive: oklch(0.577 0.245 27.325);

  --border: oklch(0.922 0 0);
  --input: oklch(0.922 0 0);
  --ring: oklch(0.708 0 0);
  --radius: 0.625rem;

  /* Sidebar */
  --sidebar: oklch(0.985 0 0);
  --sidebar-foreground: oklch(0.145 0 0);
  --sidebar-primary: oklch(0.205 0 0);
  --sidebar-primary-foreground: oklch(0.985 0 0);
  --sidebar-accent: oklch(0.97 0 0);
  --sidebar-accent-foreground: oklch(0.205 0 0);
  --sidebar-border: oklch(0.922 0 0);
  --sidebar-ring: oklch(0.708 0 0);

  /* Charts (raw HSL triples: H S% L%) */
  --chart-1: 173 58% 39%;
  --chart-2: 12 76% 61%;
  --chart-3: 197 37% 24%;
  --chart-4: 43 74% 66%;
  --chart-5: 27 87% 67%;
}

/* ---------- Dark Mode ---------- */
.dark {
  --background: oklch(0.145 0 0);
  --foreground: oklch(0.985 0 0);

  --card: oklch(0.205 0 0);
  --card-foreground: oklch(0.985 0 0);

  --popover: oklch(0.205 0 0);
  --popover-foreground: oklch(0.985 0 0);

  --primary: oklch(0.922 0 0);
  --primary-foreground: oklch(0.205 0 0);

  --secondary: oklch(0.269 0 0);
  --secondary-foreground: oklch(0.985 0 0);

  --muted: oklch(0.269 0 0);
  --muted-foreground: oklch(0.708 0 0);

  --accent: oklch(0.269 0 0);
  --accent-foreground: oklch(0.985 0 0);

  --destructive: oklch(0.704 0.191 22.216);

  --border: oklch(1 0 0 / 10%);
  --input: oklch(1 0 0 / 15%);
  --ring: oklch(0.556 0 0);

  /* Sidebar */
  --sidebar: oklch(0.205 0 0);
  --sidebar-foreground: oklch(0.985 0 0);
  --sidebar-primary: oklch(0.488 0.243 264.376);
  --sidebar-primary-foreground: oklch(0.985 0 0);
  --sidebar-accent: oklch(0.269 0 0);
  --sidebar-accent-foreground: oklch(0.985 0 0);
  --sidebar-border: oklch(1 0 0 / 10%);
  --sidebar-ring: oklch(0.556 0 0);

  /* Charts (raw HSL triples: H S% L%) */
  --chart-1: 220 70% 50%;
  --chart-2: 340 75% 55%;
  --chart-3: 30 80% 55%;
  --chart-4: 280 65% 60%;
  --chart-5: 160 60% 45%;
}

/* ---------- Custom Styles ---------- */
/* Add your own CSS rules below */
"#;

#[cfg(test)]
mod tests {
    use super::{Values, from_config, to_config, validate};

    fn values(pairs: &[(&'static str, &str)]) -> Values {
        pairs.iter().map(|(k, v)| (*k, v.to_string())).collect()
    }

    #[test]
    fn validation_like_zod() {
        let v = values(&[("logoUrl", "ftp://x"), ("supportEmail", " a@b.co "), ("logoLightUrl", "javascript:x")]);
        assert_eq!(validate(&v, false), vec![("logoUrl", "Only http:// and https:// URLs are allowed")]);
        assert_eq!(validate(&v, true).len(), 2);
        let v = values(&[("docsUrl", "HTTPS://docs.io"), ("supportEmail", "nope")]);
        assert_eq!(validate(&v, false), vec![("supportEmail", "Enter a valid email address")]);
    }

    #[test]
    fn empty_strings_become_null() {
        let v = values(&[("appName", "Acme"), ("footerText", ""), ("supportEmail", " s@acme.io ")]);
        let c = to_config(&v, true);
        assert_eq!(c.app_name.as_deref(), Some("Acme"));
        assert_eq!(c.footer_text, None);
        assert_eq!(c.support_email.as_deref(), Some("s@acme.io"));
        assert!(c.dual_mode_branding);
        assert_eq!(from_config(&c)["footerText"], "");
    }
}
