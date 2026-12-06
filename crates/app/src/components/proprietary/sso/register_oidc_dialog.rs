//! ≈ `components/proprietary/sso/register-oidc-dialog.tsx` (`RegisterOidcDialog`).
//!
//! Só o disparador: `sso.register` e `sso.update` chaman no servidor a
//! `auth.registerSSOProvider` / `auth.updateSSOProvider` de better-auth cos headers da
//! petición, e better-auth só recoñece a sesión pola cookie do navegador (a `x-api-key`
//! non abre sesión aí). Coa API key fallarían sempre, así que rexistrar ou editar un
//! provedor OIDC ábrese na web.

use crate::components::ui::button::Button;

/// `<RegisterOidcDialog providerId?>{children}</RegisterOidcDialog>`: o botón abre a web.
pub fn register_oidc_dialog(trigger: Button) -> Button {
    trigger.on_click(|_, _, cx| super::open_in_web(cx))
}
