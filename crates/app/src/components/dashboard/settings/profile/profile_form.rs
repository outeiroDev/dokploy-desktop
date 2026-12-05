//! ≈ `components/dashboard/settings/profile/profile-form.tsx` (`ProfileForm`): nome, email,
//! contrasinal, avatar e, en cloud, "Allow Impersonation".
//!
//! Os botóns "Passkeys" e "Enable 2FA"/"Manage 2FA" (`ManagePasskeys`, `Enable2FA`,
//! `Configure2FA`) van contra better-auth (`authClient.passkey.*`, `authClient.twoFactor.*`
//! → `/api/auth/passkey/*`, `/api/auth/two-factor/*`), que só acepta a cookie de sesión e
//! precisa WebAuthn/QR no navegador: aquí abren a páxina de perfil na web.

use std::sync::Arc;

use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use dokploy_api::routers::user;

use super::avatar;
use crate::components::dashboard::settings::shell;
use crate::components::dashboard::shared::form;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::avatar as ui_avatar;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{sonner, switch};
use crate::globals::{color, radius};
use crate::utils::{api, remote_image, session};

/// `STRONG_PASSWORD_REGEX` de `@dokploy/server/utils/password-validation`.
pub fn is_strong_password(password: &str) -> bool {
    password.chars().count() >= 8
        && password.chars().any(|c| c.is_ascii_lowercase())
        && password.chars().any(|c| c.is_ascii_uppercase())
        && password.chars().any(|c| c.is_ascii_digit())
        && password.chars().any(|c| !c.is_ascii_alphanumeric())
}

pub const STRONG_PASSWORD_MESSAGE: &str = "Password must be at least 8 characters and include an uppercase letter, a lowercase letter, a number and a special character";

/// `z.string().email()` (forma básica: `local@dominio.tld`).
pub fn is_valid_email(email: &str) -> bool {
    let Some((local, domain)) = email.split_once('@') else {
        return false;
    };
    !local.is_empty()
        && !email.contains(char::is_whitespace)
        && domain.contains('.')
        && !domain.starts_with('.')
        && !domain.ends_with('.')
        && !domain.contains('@')
}

/// Botón que en Dokploy abre un diálogo de better-auth: aquí abre o perfil na web.
pub fn web_only_button(id: &'static str, variant: Variant, glyph: Lucide, label: &'static str, cx: &App) -> Stateful<Div> {
    let url = format!("{}/dashboard/settings/profile", api::base_url(cx));
    div()
        .id(id)
        .tooltip(|window, cx| Tooltip::new("Requires a browser session: opens Dokploy in the browser").build(window, cx))
        .child(
            Button::new(SharedString::from(format!("{id}-button")))
                .variant(variant)
                .on_click(move |_, _, cx| cx.open_url(&url))
                .child(icon(glyph).text_color(color::muted_foreground()))
                .child(label),
        )
}

pub struct ProfileForm {
    first_name: Entity<InputState>,
    last_name: Entity<InputState>,
    email: Entity<InputState>,
    current_password: Entity<InputState>,
    password: Entity<InputState>,
    /// Hex da cor (`<input type="color">`).
    color_hex: Entity<InputState>,
    image: String,
    allow_impersonation: bool,
    /// O formulario xa se encheu co `user.get`.
    filled: bool,
    gravatar: Option<String>,
    /// Vista previa do avatar subido (`data:`).
    uploaded: Option<Arc<Image>>,
    email_error: Option<&'static str>,
    password_error: Option<&'static str>,
    error: Option<SharedString>,
    saving: bool,
    _subscriptions: Vec<Subscription>,
}

impl ProfileForm {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let masked = |placeholder: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).masked(true).placeholder(placeholder))
        };
        let color_hex = cx.new(|cx| InputState::new(window, cx).placeholder("#000000"));
        let session = session::session(cx);
        let color_sub = cx.subscribe(&color_hex, |this, input, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                let value = input.read(cx).value().trim().to_string();
                if avatar::is_hex_color(&value) {
                    this.image = value;
                    cx.notify();
                }
            }
        });
        let session_sub = cx.observe_in(&session, window, |this, _, window, cx| this.fill(window, cx));
        // Repinta cando chegan as imaxes dos avatares.
        let images = remote_image::store(cx);
        let images_sub = cx.observe(&images, |_, _, cx| cx.notify());
        let mut this = Self {
            first_name: form_input("John", window, cx),
            last_name: form_input("Doe", window, cx),
            email: form_input("Email", window, cx),
            current_password: masked("Current Password", window, cx),
            password: masked("Password", window, cx),
            color_hex,
            image: String::new(),
            allow_impersonation: false,
            filled: false,
            gravatar: None,
            uploaded: None,
            email_error: None,
            password_error: None,
            error: None,
            saving: false,
            _subscriptions: vec![color_sub, session_sub, images_sub],
        };
        this.fill(window, cx);
        this
    }

    /// `form.reset(...)` cando chega `user.get` (só a primeira vez, para non pisar o que se edita).
    fn fill(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.filled {
            return;
        }
        let Some(user) = session::session(cx).read(cx).auth.as_ref().map(|a| a.user.clone()) else {
            return;
        };
        self.filled = true;
        let set = |state: &Entity<InputState>, value: String, window: &mut Window, cx: &mut Context<Self>| {
            state.update(cx, |s, cx| s.set_value(value, window, cx));
        };
        set(&self.first_name, user.first_name.clone().unwrap_or_default(), window, cx);
        set(&self.last_name, user.last_name.clone().unwrap_or_default(), window, cx);
        set(&self.email, user.email.clone(), window, cx);
        self.set_image(user.image.clone().unwrap_or_default(), window, cx);
        self.allow_impersonation = user.allow_impersonation;
        self.gravatar = (!user.email.is_empty())
            .then(|| format!("https://www.gravatar.com/avatar/{}", avatar::sha256_hex(&user.email)));
        cx.notify();
    }

    fn set_image(&mut self, image: String, window: &mut Window, cx: &mut Context<Self>) {
        self.uploaded = image.starts_with("data:").then(|| avatar::decode_data_url(&image)).flatten();
        if avatar::is_hex_color(&image) {
            let hex = image.clone();
            self.color_hex.update(cx, |s, cx| s.set_value(hex, window, cx));
        }
        self.image = image;
        cx.notify();
    }

    /// `<input type="file" accept="image/*">` + `FileReader.readAsDataURL` (máx. 2MB).
    fn pick_upload(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let receiver = cx.prompt_for_paths(PathPromptOptions {
            files: true,
            directories: false,
            multiple: false,
            prompt: None,
        });
        cx.spawn_in(window, async move |this, cx| {
            let Ok(Ok(Some(paths))) = receiver.await else { return };
            let Some(path) = paths.into_iter().next() else { return };
            let Ok(bytes) = std::fs::read(&path) else { return };
            this.update_in(cx, |this, window, cx| {
                if bytes.len() > 2 * 1024 * 1024 {
                    sonner::error("Image size must be less than 2MB", cx);
                    return;
                }
                let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("");
                this.set_image(avatar::to_data_url(name, &bytes), window, cx);
            })
            .ok();
        })
        .detach();
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.saving {
            return;
        }
        let email = form::value(&self.email, cx).trim().to_string();
        let password = form::value(&self.password, cx);
        let current_password = form::value(&self.current_password, cx);
        self.email_error = if !is_valid_email(&email) {
            Some("Please enter a valid email address")
        } else {
            None
        };
        self.password_error = (!password.is_empty() && !is_strong_password(&password)).then_some(STRONG_PASSWORD_MESSAGE);
        if self.email_error.is_some() || self.password_error.is_some() {
            cx.notify();
            return;
        }
        let first_name = form::value(&self.first_name, cx);
        let last_name = form::value(&self.last_name, cx);
        let input = user::UpdateUser {
            email: email.to_lowercase(),
            password: (!password.is_empty()).then_some(password),
            current_password: (!current_password.is_empty()).then_some(current_password),
            image: self.image.clone(),
            allow_impersonation: self.allow_impersonation,
            first_name: (!first_name.is_empty()).then_some(first_name),
            last_name: (!last_name.is_empty()).then_some(last_name),
        };
        self.saving = true;
        self.error = None;
        cx.notify();
        let request = api::call(cx, move |c| async move { user::update(&c, &input).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.saving = false;
                match result {
                    Ok(()) => {
                        // `refetch()` + o resto da app (sidebar, avatar) colle os datos novos.
                        session::reload(cx);
                        sonner::success("Profile Updated", None, cx);
                        this.password.update(cx, |s, cx| s.set_value("", window, cx));
                        this.current_password.update(cx, |s, cx| s.set_value("", window, cx));
                    }
                    Err(err) => {
                        let message = shell::error_message(&err);
                        sonner::error(format!("Error updating the profile: {message}"), cx);
                        this.error = Some(message.into());
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// Un elemento do `RadioGroup` de avatares (`h-12 w-12 rounded-full border`, marcado con
    /// `border-primary p-px`).
    fn avatar_option(
        &self,
        id: impl Into<ElementId>,
        value: String,
        content: impl IntoElement,
        cx: &mut Context<Self>,
    ) -> Stateful<Div> {
        let selected = avatar::avatar_type(&self.image) == value;
        div()
            .id(id.into())
            .size_12()
            .flex_shrink_0()
            .rounded_full()
            .overflow_hidden()
            .border_1()
            .border_color(if selected { color::primary() } else { color::border() })
            .when(selected, |el| el.p(px(1.)))
            .cursor_pointer()
            .hover(|s| s.border_color(color::primary()).p(px(1.)))
            .on_click(cx.listener(move |this, _, window, cx| {
                // Os valores "upload" e "color" seleccionan o seu tipo; o resto é a URL.
                if value != "upload" && value != "color" {
                    this.set_image(value.clone(), window, cx);
                }
            }))
            .child(content)
    }

    fn avatars(&self, cx: &mut Context<Self>) -> Div {
        let user = session::session(cx).read(cx).auth.as_ref().map(|a| a.user.clone());
        let full_name = user
            .as_ref()
            .map(|u| {
                format!(
                    "{} {}",
                    u.first_name.as_deref().unwrap_or("undefined"),
                    u.last_name.as_deref().unwrap_or("undefined")
                )
                .trim()
                .to_string()
            })
            .unwrap_or_else(|| "undefined undefined".into());
        let base = api::base_url(cx);

        // Sen avatar: as iniciais.
        let none = self.avatar_option(
            "avatar-none",
            String::new(),
            ui_avatar::fallback(ui_avatar::initials(&full_name), px(46.), px(23.)).rounded_full(),
            cx,
        );

        // Subir: a imaxe subida ou o "+".
        let upload_selected = avatar::avatar_type(&self.image) == "upload";
        let upload_content = match &self.uploaded {
            Some(image) => img(image.clone()).size_full().rounded_full().object_fit(ObjectFit::Cover).into_any_element(),
            None => div()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                .bg(color::alpha(color::muted(), 0.5))
                .child(icon(Lucide::Plus).size_5().text_color(color::muted_foreground()))
                .into_any_element(),
        };
        let upload = div()
            .id("avatar-upload")
            .size_12()
            .flex_shrink_0()
            .rounded_full()
            .overflow_hidden()
            .border_1()
            .border_dashed()
            .border_color(if upload_selected { color::primary() } else { color::muted_foreground() })
            .when(upload_selected, |el| el.p(px(1.)))
            .cursor_pointer()
            .hover(|s| s.border_color(color::primary()))
            .on_click(cx.listener(|this, _, window, cx| this.pick_upload(window, cx)))
            .child(upload_content);

        // Cor sólida: o círculo pintado coa cor e un popover co hex.
        let color_selected = avatar::avatar_type(&self.image) == "color";
        let solid = avatar::hex_to_hsla(&self.image);
        let color_hex = self.color_hex.clone();
        let color = Popover::new("avatar-color")
            .anchor(Anchor::TopLeft)
            .trigger(
                Button::new("avatar-color-trigger")
                    .variant(Variant::Ghost)
                    .size_12()
                    .p_0()
                    .rounded_full()
                    .border_color(if color_selected { color::primary() } else { color::border() })
                    .when_some(solid, |b, c| b.bg(c))
                    .when(solid.is_none(), |b| b.child(icon(Lucide::Palette).size_5().text_color(color::muted_foreground()))),
            )
            .content(move |_, _, _| {
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .w(px(200.))
                    .child(form::label("Color"))
                    .child(form::input(&color_hex))
            });

        let mut images = avatar::random_images();
        images.extend(self.gravatar.clone());
        let image_options = images.into_iter().enumerate().map(|(i, value)| {
            let url = if value.starts_with('/') { format!("{base}{value}") } else { value.clone() };
            let content = match remote_image::get(&url, cx) {
                Some(image) => img(image).size_full().rounded_full().object_fit(ObjectFit::Cover).into_any_element(),
                None => div().size_full().rounded_full().bg(color::muted()).into_any_element(),
            };
            self.avatar_option(("avatar-image", i), value, content, cx)
        });

        div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_2()
            .child(none)
            .child(upload)
            .child(color)
            .children(image_options)
    }
}

/// `<Input placeholder>` sen máscara.
fn form_input(placeholder: &'static str, window: &mut Window, cx: &mut App) -> Entity<InputState> {
    cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
}

impl Render for ProfileForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let session = session::session(cx);
        let (two_factor, is_cloud, loaded) = {
            let s = session.read(cx);
            (
                s.auth.as_ref().and_then(|a| a.user.two_factor_enabled).unwrap_or(false),
                s.is_cloud,
                s.auth.is_some(),
            )
        };

        let header = div()
            .flex()
            .flex_row()
            .flex_wrap()
            .gap_2()
            .justify_between()
            .items_center()
            .p_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(shell::title(Lucide::User, "Account"))
                    .child(crate::components::ui::card::description("Change the details of your profile here.")),
            )
            .child(
                div()
                    .flex()
                    .flex_row()
                    .flex_wrap()
                    .gap_2()
                    .child(web_only_button("passkeys", Variant::Secondary, Lucide::FingerprintPattern, "Passkeys", cx))
                    .child(if two_factor {
                        web_only_button("manage-2fa", Variant::Secondary, Lucide::KeyRound, "Manage 2FA", cx)
                    } else {
                        web_only_button("enable-2fa", Variant::Ghost, Lucide::FingerprintPattern, "Enable 2FA", cx)
                    }),
            );

        let body = if !loaded {
            shell::loading(px(300.)).into_any_element()
        } else {
            div()
                .flex()
                .flex_col()
                .gap_4()
                .child(form::item(form::label("First Name"), form::input(&self.first_name), None, None))
                .child(form::item(form::label("Last Name"), form::input(&self.last_name), None, None))
                .child(form::item(
                    form::label("Email"),
                    form::input(&self.email),
                    None,
                    self.email_error.map(SharedString::from),
                ))
                .child(form::item(
                    form::label("Current Password"),
                    form::input(&self.current_password),
                    None,
                    None,
                ))
                .child(form::item(
                    form::label("Password"),
                    form::input(&self.password),
                    None,
                    self.password_error.map(SharedString::from),
                ))
                .child(form::item(form::label("Avatar"), self.avatars(cx), None, None))
                .when(is_cloud, |el| {
                    let checked = self.allow_impersonation;
                    el.child(
                        div()
                            .flex()
                            .flex_row()
                            .items_center()
                            .justify_between()
                            .gap_4()
                            .p_3()
                            .mt_4()
                            .border_1()
                            .border_color(color::border())
                            .rounded(radius::lg())
                            .shadow_xs()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_0p5()
                                    .child(form::label("Allow Impersonation"))
                                    .child(form::description(
                                        "Enable this option to allow Dokploy Cloud administrators to temporarily access your account for troubleshooting and support purposes. This helps them quickly identify and resolve any issues you may encounter.",
                                    )),
                            )
                            .child(switch::switch(
                                "allow-impersonation",
                                checked,
                                false,
                                cx.listener(move |this, _, _, cx| {
                                    this.allow_impersonation = !checked;
                                    cx.notify();
                                }),
                            )),
                    )
                })
                .child(
                    div().flex().items_center().justify_end().gap_2().child(
                        Button::new("save-profile")
                            .loading(self.saving)
                            .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                            .child("Save"),
                    ),
                )
                .into_any_element()
        };

        shell::settings_card(
            shell::max_w_5xl(),
            div().flex().flex_col().child(header).child(
                shell::content()
                    .gap_2()
                    .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
                    .child(body),
            ),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::{is_strong_password, is_valid_email};

    #[test]
    fn password_like_dokploy() {
        assert!(is_strong_password("Abcdef1!"));
        assert!(!is_strong_password("abcdef1!"));
        assert!(!is_strong_password("Abcdefg!"));
        assert!(!is_strong_password("Abc1!"));
    }

    #[test]
    fn emails() {
        assert!(is_valid_email("a@b.co"));
        assert!(!is_valid_email("a@b"));
        assert!(!is_valid_email("ab.co"));
        assert!(!is_valid_email(""));
    }
}
