//! `/dashboard/settings/ssh-keys` · `apps/dokploy/src/routes/dashboard/settings/ssh-keys.tsx`

use gpui_kit::*;

use crate::components::shared::placeholder::Placeholder;
use crate::router::{Route, Settings};

pub fn page(_: &mut Window, cx: &mut App) -> AnyView {
    Placeholder::view(Route::Settings(Settings::SshKeys), &["dashboard/settings/ssh-keys"], cx)
}
