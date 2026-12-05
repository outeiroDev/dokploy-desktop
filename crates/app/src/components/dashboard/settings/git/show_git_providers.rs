//! ≈ `components/dashboard/settings/git/show-git-providers.tsx`: lista de provedores Git,
//! botóns de alta, compartir coa organización, editar e borrar.
//!
//! Os pasos OAuth ("Action Required" de GitHub e GitLab) ábrense no navegador do sistema
//! e rematan no panel web; ao volver á xanela a lista recárgase.

use std::rc::Rc;

use chrono::{DateTime, Local};
use dokploy_api::routers::git_provider;
use dokploy_api::schema::git_provider::GitProvider;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::bitbucket::edit_bitbucket_provider;
use super::dialog::{self, OnSaved};
use super::gitea::edit_gitea_provider;
use super::github::{DEFAULT_GITHUB_URL, add_github_provider, edit_github_provider};
use super::gitlab::{add_gitlab_provider, edit_gitlab_provider};
use super::{bitbucket::add_bitbucket_provider, gitea::add_gitea_provider};
use crate::components::shared::dialog_action;
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::card;
use crate::components::ui::icon::{Lucide, icon, trash_2};
use crate::components::ui::sonner;
use crate::components::ui::switch::switch;
use crate::globals::{color, radius};
use crate::utils::{api, session};

pub struct ShowGitProviders {
    /// `None` mentres carga (`isPending`).
    providers: Option<Vec<GitProvider>>,
    toggling: bool,
    removing: bool,
    _subscriptions: Vec<Subscription>,
}

impl ShowGitProviders {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let session = session::session(cx);
        let _subscriptions = vec![
            cx.observe(&session, |_, _, cx| cx.notify()),
            // Volver dun fluxo OAuth no navegador: `refetch`.
            cx.observe_window_activation(window, |this, window, cx| {
                if window.is_window_active() {
                    this.load(cx);
                }
            }),
        ];
        let mut this = Self {
            providers: None,
            toggling: false,
            removing: false,
            _subscriptions,
        };
        this.load(cx);
        this
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let request = api::call(cx, |c| async move { git_provider::get_all(&c).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(providers) => this.providers = Some(providers),
                    Err(err) => {
                        eprintln!("dokploy-desk: {err:#}");
                        this.providers.get_or_insert_default();
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn on_saved(cx: &mut Context<Self>) -> OnSaved {
        let weak = cx.entity().downgrade();
        Rc::new(move |_, cx| {
            weak.update(cx, |this, cx| this.load(cx)).ok();
        })
    }

    fn toggle_share(&mut self, provider: &GitProvider, checked: bool, cx: &mut Context<Self>) {
        self.toggling = true;
        let id = provider.git_provider_id.clone();
        let request = api::call(cx, move |c| async move { git_provider::toggle_share(&c, &id, checked).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.toggling = false;
                match result {
                    Ok(()) => {
                        sonner::success(
                            if checked { "Provider shared with organization" } else { "Provider unshared" },
                            None,
                            cx,
                        );
                        this.load(cx);
                    }
                    Err(_) => _ = sonner::error("Error updating sharing", cx),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    fn confirm_remove(&self, provider: &GitProvider, window: &mut Window, cx: &mut Context<Self>) {
        let description = if provider.shared_with_organization {
            "This provider is shared with the organization. Deleting it will remove access for all members. Are you sure?"
        } else {
            "Are you sure you want to delete this Git Provider?"
        };
        let id = provider.git_provider_id.clone();
        let weak = cx.entity().downgrade();
        dialog_action::confirm(window, cx, "Delete Git Provider", description, move |_, cx| {
            let id = id.clone();
            weak.update(cx, |this, cx| this.remove(id, cx)).ok();
        });
    }

    fn remove(&mut self, id: String, cx: &mut Context<Self>) {
        self.removing = true;
        let request = api::call(cx, move |c| async move { git_provider::remove(&c, &id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.removing = false;
                match result {
                    Ok(()) => {
                        sonner::success("Git Provider deleted successfully", None, cx);
                        this.load(cx);
                    }
                    Err(_) => _ = sonner::error("Error deleting Git Provider", cx),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        cx.notify();
    }

    /// `flex flex-wrap items-center gap-4 p-3.5 rounded-lg bg-background border w-full [&>button]:grow`
    fn add_buttons(cx: &mut Context<Self>) -> Div {
        let on_saved = Self::on_saved(cx);
        div().flex().items_center().bg(color::sidebar()).p_1().w_full().rounded(radius::lg()).child(
            div()
                .flex()
                .flex_wrap()
                .items_center()
                .gap_4()
                .p(px(14.))
                .rounded(radius::lg())
                .bg(color::background())
                .border_1()
                .border_color(color::border())
                .w_full()
                .child(add_github_provider::trigger())
                .child(add_gitlab_provider::trigger(on_saved.clone()))
                .child(add_bitbucket_provider::trigger(on_saved.clone()))
                .child(add_gitea_provider::trigger(on_saved)),
        )
    }

    fn row(&self, provider: &GitProvider, index: usize, is_org_admin: bool, cx: &mut Context<Self>) -> Div {
        let kind = provider.provider_type.as_str();
        let can_manage = provider.is_owner || is_org_admin;
        let github = provider.github.as_ref().filter(|_| kind == "github");
        let gitlab = provider.gitlab.as_ref().filter(|_| kind == "gitlab");
        let bitbucket = provider.bitbucket.as_ref().filter(|_| kind == "bitbucket");
        let gitea = provider.gitea.as_ref().filter(|_| kind == "gitea");
        let github_ready = github.is_some_and(|g| g.is_configured);
        let gitlab_ready = gitlab.is_some_and(|g| g.is_configured);
        let github_url = github
            .and_then(|g| g.github_url.clone())
            .filter(|u| u != DEFAULT_GITHUB_URL);
        let app_url = github.and_then(|g| g.github_app_name.clone()).unwrap_or_default();
        let on_saved = Self::on_saved(cx);

        let ghost_link = |id: &'static str, glyph: Lucide, url: String| {
            Button::new((id, index))
                .variant(Variant::Ghost)
                .size(Size::Icon)
                .on_click(move |_, _, cx| cx.open_url(&url))
                .child(icon(glyph).text_color(color::primary()))
        };
        let action_required = || badge(BadgeVariant::Outline, "Action Required");

        let left = div()
            .flex()
            .gap_2()
            .flex_row()
            .items_center()
            .child(dialog::provider_icon(kind, px(20.)))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(provider.name.clone()))
                    .when_some(github_url, |el, url| {
                        el.child(div().text_xs().text_color(color::muted_foreground()).child(url))
                    })
                    .child(
                        div()
                            .text_xs()
                            .text_color(color::muted_foreground())
                            .child(format_created_at(&provider.created_at)),
                    ),
            )
            .when(!provider.is_owner, |el| el.child(shared_badge()));

        let right = div()
            .flex()
            .flex_row()
            .gap_1()
            .items_center()
            .when(provider.is_owner, |el| {
                let checked = provider.shared_with_organization;
                let p = provider.clone();
                el.child(
                    div()
                        .id(("share-provider", index))
                        .flex()
                        .items_center()
                        .gap_1p5()
                        .mr_2()
                        .tooltip(|window, cx| Tooltip::new("Share with entire organization").build(window, cx))
                        .child(icon(Lucide::Users).text_color(color::muted_foreground()))
                        .child(switch(
                            ("share-switch", index),
                            checked,
                            self.toggling,
                            cx.listener(move |this, _, _, cx| this.toggle_share(&p, !checked, cx)),
                        )),
                )
            })
            .when(bitbucket.is_some_and(|b| b.is_deprecated), |el| {
                el.child(badge(BadgeVariant::Yellow, "Deprecated"))
            })
            .when_some(github.filter(|_| !github_ready), |el, g| {
                // Instalar a app: GitHub volve a `/api/providers/github/setup` do panel web.
                let url = format!("{app_url}/installations/new?state=gh_setup:{}", g.github_id);
                el.child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_1()
                        .items_center()
                        .child(action_required())
                        .child(ghost_link("github-install", Lucide::Import, url)),
                )
            })
            .when(github_ready, |el| el.child(ghost_link("github-app", Lucide::ExternalLink, app_url.clone())))
            .when_some(gitlab.filter(|_| !gitlab_ready), |el, g| {
                let url = format!("{}/api/providers/gitlab/authorize?gitlabId={}", api::base_url(cx), g.gitlab_id);
                el.child(
                    div()
                        .flex()
                        .flex_row()
                        .gap_1()
                        .items_center()
                        .child(action_required())
                        .child(ghost_link("gitlab-authorize", Lucide::Import, url)),
                )
            })
            .when(can_manage, |el| {
                let p = provider.clone();
                el.when_some(github.filter(|_| github_ready), |el, g| {
                    el.child(edit_github_provider::trigger(g.github_id.clone(), on_saved.clone()))
                })
                .when_some(gitlab, |el, g| {
                    el.child(edit_gitlab_provider::trigger(g.gitlab_id.clone(), on_saved.clone()))
                })
                .when_some(bitbucket, |el, b| {
                    el.child(edit_bitbucket_provider::trigger(b.bitbucket_id.clone(), on_saved.clone()))
                })
                .when_some(gitea, |el, g| {
                    el.child(edit_gitea_provider::trigger(g.gitea_id.clone(), on_saved.clone()))
                })
                .child(
                    Button::new(("delete-provider", index))
                        .variant(Variant::Ghost)
                        .size(Size::Icon)
                        .loading(self.removing)
                        .on_click(cx.listener(move |this, _, window, cx| this.confirm_remove(&p, window, cx)))
                        .when(!self.removing, |b| b.child(trash_2().text_color(color::primary()))),
                )
            });

        div().flex().items_center().justify_between().bg(color::sidebar()).p_1().w_full().rounded(radius::lg()).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .p(px(14.))
                .rounded(radius::lg())
                .bg(color::background())
                .border_1()
                .border_color(color::border())
                .w_full()
                .child(left)
                .child(right),
        )
    }
}

/// `formatDate(createdAt, "yyyy-MM-dd hh:mm:ss a")` en hora local.
fn format_created_at(created_at: &str) -> String {
    DateTime::parse_from_rfc3339(created_at)
        .map(|d| d.with_timezone(&Local).format("%Y-%m-%d %I:%M:%S %p").to_string())
        .unwrap_or_else(|_| created_at.to_string())
}

/// `<Badge variant="secondary" className="text-xs"><Users className="size-3 mr-1" />Shared</Badge>`
fn shared_badge() -> Div {
    div()
        .flex()
        .flex_shrink_0()
        .items_center()
        .px_2p5()
        .py_0p5()
        .rounded_full()
        .bg(color::secondary())
        .text_xs()
        .font_weight(FontWeight::MEDIUM)
        .child(icon(Lucide::Users).size_3().mr_1())
        .child("Shared")
}

impl Render for ShowGitProviders {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let (can_create, is_org_admin) = {
            let s = session::session(cx).read(cx);
            let role = s.auth.as_ref().map(|a| a.role.as_str());
            (s.permissions.can("gitProviders", "create"), matches!(role, Some("owner" | "admin")))
        };

        let content = match &self.providers {
            None => div()
                .flex()
                .flex_row()
                .gap_2()
                .items_center()
                .justify_center()
                .text_sm()
                .text_color(color::muted_foreground())
                .min_h(px(240.))
                .child("Loading...")
                .child(icon(Lucide::LoaderCircle).with_animation(
                    "git-providers-loading",
                    Animation::new(std::time::Duration::from_secs(1)).repeat(),
                    |icon, delta| icon.rotate(percentage(delta)),
                ))
                .into_any_element(),
            Some(providers) if providers.is_empty() => div()
                .flex()
                .flex_col()
                .items_center()
                .gap_3()
                .min_h(px(240.))
                .justify_center()
                .child(icon(Lucide::GitBranch).size_8().text_color(color::muted_foreground()))
                .child(
                    div()
                        .text_base()
                        .text_color(color::muted_foreground())
                        .text_center()
                        .child("No Git Providers configured"),
                )
                .when(can_create, |el| el.child(Self::add_buttons(cx)))
                .into_any_element(),
            Some(providers) => {
                let providers = providers.clone();
                let rows: Vec<Div> = providers
                    .iter()
                    .enumerate()
                    .map(|(i, p)| self.row(p, i, is_org_admin, cx))
                    .collect();
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .min_h(px(240.))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .child(div().text_base().font_weight(FontWeight::MEDIUM).child("Available Providers"))
                            .when(can_create, |el| el.child(Self::add_buttons(cx))),
                    )
                    .child(div().flex().flex_col().gap_4().children(rows))
                    .into_any_element()
            }
        };

        div().w_full().child(
            card::page_shell(
                div()
                    .flex()
                    .flex_col()
                    .child(
                        card::card_header()
                            .child(
                                div()
                                    .flex()
                                    .flex_row()
                                    .gap_2()
                                    .items_center()
                                    .text_xl()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(icon(Lucide::GitBranch).size_6().text_color(color::muted_foreground()))
                                    .child("Git Providers"),
                            )
                            .child(card::description("Connect your Git provider for authentication.")),
                    )
                    .child(
                        div()
                            .px_6()
                            .py_8()
                            .border_t_1()
                            .border_color(color::border())
                            .child(content),
                    ),
            )
            .w_full()
            .max_w(px(1024.))
            .mx_auto(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::format_created_at;

    #[test]
    fn keeps_unparseable_dates() {
        assert_eq!(format_created_at("nope"), "nope");
        assert_eq!(format_created_at("2025-09-08T10:49:51.399Z").len(), "2025-09-08 10:49:51 AM".len());
    }
}
