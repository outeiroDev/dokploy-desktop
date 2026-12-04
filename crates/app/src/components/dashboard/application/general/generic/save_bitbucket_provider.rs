//! ≈ `components/dashboard/application/general/generic/save-bitbucket-provider.tsx`
//! (implementación común en `repo_provider_form.rs`).

use gpui_kit::*;

use super::repo_provider_form::{Provider, RepoProviderForm};
use dokploy_api::schema::application::GitProviderAccount;

/// `<SaveBitbucketProvider applicationId>`
pub fn view(
    application_id: String,
    accounts: Vec<GitProviderAccount>,
    window: &mut Window,
    cx: &mut App,
) -> Entity<RepoProviderForm> {
    cx.new(|cx| RepoProviderForm::new(Provider::Bitbucket, application_id, accounts, window, cx))
}
