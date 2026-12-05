//! ≈ `components/dashboard/settings/git/gitea/` + `utils/gitea-utils.ts`.

pub mod add_gitea_provider;
pub mod edit_gitea_provider;

/// `getGiteaOAuthUrl`: en Dokploy é unha ruta relativa ao panel; aquí vai coa URL base
/// e ábrese no navegador do sistema (precisa sesión iniciada no panel web).
pub fn get_gitea_oauth_url(base_url: &str, gitea_id: &str) -> String {
    let id = super::dialog::encode_uri_component(gitea_id);
    format!("{base_url}/api/providers/gitea/authorize?giteaId={id}")
}
