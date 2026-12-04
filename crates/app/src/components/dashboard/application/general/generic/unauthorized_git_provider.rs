//! ≈ `components/dashboard/application/general/generic/unauthorized-git-provider.tsx`:
//! o repositorio está conectado cun provedor ao que o usuario non ten acceso.

use dokploy_api::schema::application::Application;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::icons::data_tools_icons;
use crate::components::shared::dialog_action;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};
use crate::utils::Callback;

/// `getRepositoryInfo()`: (repo, rama, propietario).
fn repository_info(app: &Application) -> (Option<String>, Option<String>, Option<String>) {
    match app.source_type() {
        "github" => (app.repository.clone(), app.branch.clone(), app.owner.clone()),
        "gitlab" => (app.gitlab_repository.clone(), app.gitlab_branch.clone(), app.gitlab_owner.clone()),
        "bitbucket" => (app.bitbucket_repository.clone(), app.bitbucket_branch.clone(), app.bitbucket_owner.clone()),
        "gitea" => (app.gitea_repository.clone(), app.gitea_branch.clone(), app.gitea_owner.clone()),
        "git" => (app.custom_git_url.clone(), app.custom_git_branch.clone(), None),
        _ => (None, None, None),
    }
}

fn info(label: &'static str, value: String) -> Div {
    div()
        .child(
            div()
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(color::muted_foreground())
                .child(label),
        )
        .child(div().text_sm().child(value))
}

/// `<UnauthorizedGitProvider service onDisconnect>`
pub fn unauthorized_git_provider(app: &Application, on_disconnect: Callback) -> Div {
    let source = app.source_type().to_string();
    let provider_icon = match source.as_str() {
        "github" => data_tools_icons::github_icon().size_5().text_color(color::muted_foreground()).into_any_element(),
        "gitlab" | "bitbucket" | "gitea" | "git" => data_tools_icons::git_icon(&source, px(20.))
            .map(IntoElement::into_any_element)
            .unwrap_or_else(|| div().into_any_element()),
        _ => icon(Lucide::GitBranch).size_5().text_color(color::muted_foreground()).into_any_element(),
    };
    let (repo, branch, owner) = repository_info(app);
    let mut chars = source.chars();
    let capitalized: String = chars.next().map(|c| c.to_uppercase().chain(chars).collect()).unwrap_or_default();

    div()
        .flex()
        .flex_col()
        .gap_4()
        // `<Alert>`
        .child(
            div()
                .flex()
                .gap_3()
                .p_4()
                .rounded(radius::lg())
                .border_1()
                .border_color(color::border())
                .text_sm()
                .child(icon(Lucide::CircleAlert))
                .child(div().text_color(color::muted_foreground()).child(format!(
                    "This application is connected to a {source} repository through a git provider that you don't have access to. You can see basic repository information below, but cannot modify the configuration."
                ))),
        )
        .child(
            div()
                .flex()
                .flex_col()
                .rounded(radius::xl())
                .border_2()
                .border_dashed()
                .border_color(color::alpha(color::muted_foreground(), 0.2))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .p_6()
                        .child(provider_icon)
                        .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(format!("{capitalized} Repository"))),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_3()
                        .px_6()
                        .pb_6()
                        .when_some(owner, |el, v| el.child(info("Owner:", v)))
                        .when_some(repo, |el, v| el.child(info("Repository:", v)))
                        .when_some(branch, |el, v| el.child(info("Branch:", v)))
                        .child(
                            div()
                                .pt_4()
                                .border_t_1()
                                .border_color(color::border())
                                .child(
                                    Button::new("disconnect-repository")
                                        .variant(Variant::Secondary)
                                        .full_width()
                                        .on_click(move |_, window, cx| {
                                            let on_disconnect = on_disconnect.clone();
                                            dialog_action::confirm(
                                                window,
                                                cx,
                                                "Disconnect Repository",
                                                "Are you sure you want to disconnect this repository?",
                                                move |window, cx| on_disconnect(window, cx),
                                            );
                                        })
                                        .child(icon(Lucide::Unlink).mr_2())
                                        .child("Disconnect Repository"),
                                )
                                .child(
                                    div()
                                        .mt_2()
                                        .text_xs()
                                        .text_color(color::muted_foreground())
                                        .child("Disconnecting will allow you to configure a new repository with your own git providers."),
                                ),
                        ),
                ),
        )
}
