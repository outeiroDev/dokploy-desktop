//! `/dashboard/settings/ssh-keys` · `apps/dokploy/src/routes/dashboard/settings/ssh-keys.tsx`
//!
//! `beforeLoad`: sen `sshKeys.read` volve a Home. A páxina só pinta `ShowDestinations`
//! (`flex flex-col gap-4 w-full`); o layout de settings vai por fóra.

use dokploy_api::routers::user;
use gpui_kit::*;

use crate::components::dashboard::settings::ssh_keys::show_ssh_keys::ShowSshKeys;
use crate::router::{self, Route};
use crate::utils::api;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| SshKeysPage::new(window, cx)).into()
}

struct SshKeysPage {
    ssh_keys: Entity<ShowSshKeys>,
    _before_load: Task<()>,
}

impl SshKeysPage {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let permissions = api::call(cx, |c| async move { user::get_permissions(&c).await });
        let before_load = cx.spawn_in(window, async move |this, cx| {
            // `if (permissions && !permissions.sshKeys.read)`: se falla a query, quédase.
            if let Ok(p) = permissions.await
                && !p.can("sshKeys", "read")
            {
                this.update_in(cx, |_, window, cx| router::navigate(Route::Home, window, cx)).ok();
            }
        });
        Self {
            ssh_keys: cx.new(ShowSshKeys::new),
            _before_load: before_load,
        }
    }
}

impl Render for SshKeysPage {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        div().flex().flex_col().gap_4().w_full().child(self.ssh_keys.clone())
    }
}
