//! ≈ `components/dashboard/compose/general/generic/save-git-provider-compose.tsx`
//! (implementación común con application en `application/general/generic/save_git_provider.rs`).

use gpui_kit::*;

use crate::components::dashboard::application::general::generic::save_git_provider::SaveGitProvider;

/// `<SaveGitProviderCompose composeId>`
pub fn view(compose_id: String, window: &mut Window, cx: &mut App) -> Entity<SaveGitProvider> {
    cx.new(|cx| SaveGitProvider::new_compose(compose_id, window, cx))
}
