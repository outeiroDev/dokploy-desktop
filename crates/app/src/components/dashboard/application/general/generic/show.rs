//! ≈ `components/dashboard/application/general/generic/show.tsx`: tarxeta "Provider"
//! coas pestanas Github, Gitlab, Bitbucket, Gitea, Docker, Git e Drop.

use std::rc::Rc;

use dokploy_api::routers::{application, bitbucket, gitea, github, gitlab};
use dokploy_api::schema::application::GitProviderAccount;
use gpui_kit::*;

use super::repo_provider_form::RepoProviderForm;
use super::save_docker_provider::SaveDockerProvider;
use super::save_drag_n_drop::SaveDragNDrop;
use super::save_git_provider::SaveGitProvider;
use super::unauthorized_git_provider::unauthorized_git_provider;
use super::{save_bitbucket_provider, save_gitea_provider, save_github_provider, save_gitlab_provider};
use crate::components::dashboard::application::application_query::{self, ApplicationQuery};
use crate::components::dashboard::application::form;
use crate::components::icons::data_tools_icons;
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::color;
use crate::router::{self, Route, Settings};
use crate::utils::api;

/// `TabState`
const TABS: [(&str, &str); 7] = [
    ("github", "Github"),
    ("gitlab", "Gitlab"),
    ("bitbucket", "Bitbucket"),
    ("gitea", "Gitea"),
    ("docker", "Docker"),
    ("git", "Git"),
    ("drop", "Drop"),
];

#[derive(Default)]
struct Accounts {
    github: Option<Vec<GitProviderAccount>>,
    gitlab: Option<Vec<GitProviderAccount>>,
    bitbucket: Option<Vec<GitProviderAccount>>,
    gitea: Option<Vec<GitProviderAccount>>,
}

impl Accounts {
    fn loaded(&self) -> bool {
        self.github.is_some() && self.gitlab.is_some() && self.bitbucket.is_some() && self.gitea.is_some()
    }

    fn get(&self, provider: &str) -> &[GitProviderAccount] {
        match provider {
            "github" => self.github.as_deref(),
            "gitlab" => self.gitlab.as_deref(),
            "bitbucket" => self.bitbucket.as_deref(),
            _ => self.gitea.as_deref(),
        }
        .unwrap_or_default()
    }
}

pub struct ShowProviderForm {
    application_id: String,
    query: Entity<ApplicationQuery>,
    accounts: Accounts,
    tab: Option<&'static str>,
    repo_forms: Vec<(&'static str, Entity<RepoProviderForm>)>,
    docker: Option<Entity<SaveDockerProvider>>,
    git: Option<Entity<SaveGitProvider>>,
    drop: Option<Entity<SaveDragNDrop>>,
    _sub: Subscription,
}

impl ShowProviderForm {
    pub fn new(application_id: String, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = application_query::get(&application_id, cx);
        macro_rules! load {
            ($field:ident, $call:expr) => {{
                let request = api::call(cx, $call);
                cx.spawn(async move |this, cx| {
                    let list = request.await.unwrap_or_default();
                    this.update(cx, |this, cx| {
                        this.accounts.$field = Some(list);
                        cx.notify();
                    })
                    .ok();
                })
                .detach();
            }};
        }
        load!(github, |c| async move { github::github_providers(&c).await });
        load!(gitlab, |c| async move { gitlab::gitlab_providers(&c).await });
        load!(bitbucket, |c| async move { bitbucket::bitbucket_providers(&c).await });
        load!(gitea, |c| async move { gitea::gitea_providers(&c).await });
        Self {
            _sub: cx.observe(&query, |_, _, cx| cx.notify()),
            application_id,
            query,
            accounts: Accounts::default(),
            tab: None,
            repo_forms: Vec::new(),
            docker: None,
            git: None,
            drop: None,
        }
    }

    fn disconnect(id: String, query: Entity<ApplicationQuery>, cx: &mut App) {
        let request = api::call(cx, move |c| async move { application::disconnect_git_provider(&c, &id).await });
        cx.spawn(async move |cx| {
            let result = request.await;
            cx.update(|cx| match result {
                Ok(()) => {
                    sonner::success("Repository disconnected successfully", None, cx);
                    application_query::refetch(&query, cx);
                }
                Err(err) => {
                    sonner::error(format!("Failed to disconnect repository: {err:#}"), cx);
                }
            });
        })
        .detach();
    }

    fn tab_content(&mut self, tab: &'static str, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let id = self.application_id.clone();
        match tab {
            "docker" => self
                .docker
                .get_or_insert_with(|| cx.new(|cx| SaveDockerProvider::new(id, window, cx)))
                .clone()
                .into_any_element(),
            "git" => self
                .git
                .get_or_insert_with(|| cx.new(|cx| SaveGitProvider::new(id, window, cx)))
                .clone()
                .into_any_element(),
            "drop" => self
                .drop
                .get_or_insert_with(|| cx.new(|cx| SaveDragNDrop::new(id, window, cx)))
                .clone()
                .into_any_element(),
            provider => {
                let accounts = self.accounts.get(provider).to_vec();
                if accounts.is_empty() {
                    return not_configured(provider).into_any_element();
                }
                if let Some((_, form)) = self.repo_forms.iter().find(|(p, _)| *p == provider) {
                    return form.clone().into_any_element();
                }
                let form = match provider {
                    "github" => save_github_provider::view(id, accounts, window, cx),
                    "gitlab" => save_gitlab_provider::view(id, accounts, window, cx),
                    "bitbucket" => save_bitbucket_provider::view(id, accounts, window, cx),
                    _ => save_gitea_provider::view(id, accounts, window, cx),
                };
                self.repo_forms.push((provider, form.clone()));
                form.into_any_element()
            }
        }
    }
}

fn provider_icon(provider: &str, size: Pixels) -> AnyElement {
    match provider {
        "github" => data_tools_icons::github_icon().size(size).into_any_element(),
        "drop" => icon(Lucide::CloudUpload).size(size).into_any_element(),
        other => data_tools_icons::git_icon(other, size)
            .map(IntoElement::into_any_element)
            .unwrap_or_else(|| div().into_any_element()),
    }
}

/// Mensaxe cando non hai contas do provedor configuradas.
fn not_configured(provider: &'static str) -> Div {
    let name = match provider {
        "github" => "GitHub",
        "gitlab" => "GitLab",
        "bitbucket" => "Bitbucket",
        _ => "Gitea",
    };
    div()
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_3()
        .min_h(px(220.))
        .child(provider_icon(provider, px(32.)))
        .child(
            div()
                .flex()
                .flex_wrap()
                .justify_center()
                .gap_1()
                .text_base()
                .text_color(color::muted_foreground())
                .child(format!("To deploy using {name}, you need to configure your account first. Please, go to"))
                .child(
                    div()
                        .id("git-providers-link")
                        .cursor_pointer()
                        .text_color(color::foreground())
                        .on_click(|_, window, cx| router::navigate(Route::Settings(Settings::GitProviders), window, cx))
                        .child("Settings"),
                )
                .child("to do so."),
        )
}

impl Render for ShowProviderForm {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let data = self.query.read(cx).data().cloned();
        let shell = card::card()
            .bg(transparent_black())
            .w_full()
            .child(form::section_header("Provider", "Select the source of your code", Lucide::GitBranch));

        if !self.accounts.loaded() {
            return shell.child(
                card::card_content().child(
                    div()
                        .flex()
                        .min_h(px(220.))
                        .items_center()
                        .justify_center()
                        .gap_2()
                        .text_color(color::muted_foreground())
                        .child(icon(Lucide::LoaderCircle))
                        .child("Loading providers..."),
                ),
            );
        }

        if let Some(app) = data.as_ref().filter(|a| {
            !a.has_git_provider_access.unwrap_or(true) && a.source_type() != "docker" && a.source_type() != "drop"
        }) {
            let weak = cx.entity().downgrade();
            let on_disconnect = Rc::new(move |_: &mut Window, cx: &mut App| {
                if let Some(this) = weak.upgrade() {
                    let (id, query) = {
                        let this = this.read(cx);
                        (this.application_id.clone(), this.query.clone())
                    };
                    Self::disconnect(id, query, cx);
                }
            });
            return card::card()
                .bg(transparent_black())
                .w_full()
                .child(form::section_header(
                    "Provider",
                    "Repository connection through unauthorized provider",
                    Lucide::GitBranch,
                ))
                .child(card::card_content().child(unauthorized_git_provider(app, on_disconnect)));
        }

        // `useState(application?.sourceType || "github")`
        if self.tab.is_none() && data.is_some() {
            let source = data.as_ref().map(|a| a.source_type().to_string()).unwrap_or_default();
            self.tab = Some(TABS.iter().find(|(v, _)| *v == source).map_or("github", |(v, _)| *v));
        }
        let current = self.tab.unwrap_or("github");
        let triggers = TABS.iter().map(|(value, title)| {
            let value: &'static str = value;
            let active = value == current;
            div()
                .id(SharedString::from(format!("provider-tab-{value}")))
                .flex()
                .items_center()
                .gap_2()
                .px_1()
                .py_1p5()
                .border_b_2()
                .border_color(if active { color::border() } else { transparent_black() })
                .text_sm()
                .font_weight(FontWeight::MEDIUM)
                .text_color(if active { color::foreground() } else { color::muted_foreground() })
                .cursor_pointer()
                .hover(|s| s.text_color(color::foreground()))
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.tab = Some(value);
                    cx.notify();
                }))
                .child(provider_icon(value, if value == "docker" || value == "drop" { px(20.) } else { px(16.) }))
                .child(*title)
        })
        .collect::<Vec<_>>();
        let content = self.tab_content(current, window, cx);
        shell.child(
            card::card_content()
                .child(div().id("provider-tabs").flex().gap_4().overflow_x_scroll().children(triggers))
                .child(div().w_full().p_2().child(content)),
        )
    }
}
