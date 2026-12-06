//! ≈ `components/proprietary/sso/register-saml-dialog.tsx` (`RegisterSamlDialog`).
//!
//! Só o disparador: igual que en `register_oidc_dialog`, `sso.register` / `sso.update`
//! pasan por better-auth (`registerSSOProvider` / `updateSSOProvider`), que só acepta a
//! cookie de sesión do navegador. Rexistrar ou editar un provedor SAML ábrese na web.

use crate::components::ui::button::Button;

/// `<RegisterSamlDialog providerId?>{children}</RegisterSamlDialog>`: o botón abre a web.
pub fn register_saml_dialog(trigger: Button) -> Button {
    trigger.on_click(|_, _, cx| super::open_in_web(cx))
}
