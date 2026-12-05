//! `/dashboard/settings/git-providers` · `apps/dokploy/src/routes/dashboard/settings/git-providers.tsx`

use gpui_kit::*;

use crate::components::dashboard::settings::git::show_git_providers::ShowGitProviders;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| ShowGitProviders::new(window, cx)).into()
}
