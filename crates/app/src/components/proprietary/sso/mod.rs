//! ≈ `apps/dokploy/src/components/proprietary/sso/`
//!
//! `sign-in-with-sso.tsx` é da páxina de login (fóra de alcance: a app usa API key).

pub mod forward_auth_servers;
pub mod register_oidc_dialog;
pub mod register_saml_dialog;
pub mod scim_dialog;
pub mod sso_settings;

use gpui_kit::App;

use crate::utils::api;

/// Abre `/dashboard/settings/sso` no navegador (para o que precisa a sesión web).
pub fn open_in_web(cx: &mut App) {
    let url = format!("{}/dashboard/settings/sso", api::base_url(cx));
    cx.open_url(&url);
}

/// `useUrl()`: a URL do panel (`protocol//host`), aquí a do cliente.
pub fn base_url(cx: &App) -> String {
    api::base_url(cx)
}
