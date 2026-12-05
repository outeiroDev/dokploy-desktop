//! `/dashboard/settings/profile` · `apps/dokploy/src/routes/dashboard/settings/profile.tsx`
//!
//! Pendente: `LinkingAccount` (só cloud; `authClient.linkSocial`/`unlinkAccount` de
//! better-auth, que precisa a cookie de sesión) e `TransferOwnership` (`ownershipTransfer.*`).

use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::settings::api::show_api_keys::ShowApiKeys;
use crate::components::dashboard::settings::profile::delete_account::DeleteAccount;
use crate::components::dashboard::settings::profile::profile_form::ProfileForm;
use crate::utils::session;

pub fn page(window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| Page::new(window, cx)).into()
}

struct Page {
    profile_form: Entity<ProfileForm>,
    api_keys: Entity<ShowApiKeys>,
    delete_account: Entity<DeleteAccount>,
    _session: Subscription,
}

impl Page {
    fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let session = session::session(cx);
        Self {
            profile_form: cx.new(|cx| ProfileForm::new(window, cx)),
            api_keys: cx.new(ShowApiKeys::new),
            delete_account: cx.new(DeleteAccount::new),
            _session: cx.observe(&session, |_, _, cx| cx.notify()),
        }
    }
}

impl Render for Page {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let can_read_api = session::session(cx).read(cx).permissions.can("api", "read");
        // `<div className="h-full rounded-xl max-w-5xl mx-auto flex flex-col gap-4">`
        div().w_full().child(
            div()
                .flex()
                .flex_col()
                .gap_4()
                .max_w(rems(64.))
                .mx_auto()
                .child(self.profile_form.clone())
                .when(can_read_api, |el| el.child(self.api_keys.clone()))
                .child(self.delete_account.clone()),
        )
    }
}
