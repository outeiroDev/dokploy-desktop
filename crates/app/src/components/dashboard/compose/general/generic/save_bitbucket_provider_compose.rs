//! ≈ `components/dashboard/compose/general/generic/save-bitbucket-provider-compose.tsx`
//! (implementación común con application en `application/general/generic/repo_provider_form.rs`).

use dokploy_api::schema::application::GitProviderAccount;
use gpui_kit::*;

use crate::components::dashboard::application::general::generic::repo_provider_form::{Provider, RepoProviderForm};

/// `<SaveBitbucketProviderCompose composeId>`
pub fn view(
    compose_id: String,
    accounts: Vec<GitProviderAccount>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<RepoProviderForm> {
    cx.new(|cx| RepoProviderForm::new_compose(Provider::Bitbucket, compose_id, accounts, window, cx))
}
