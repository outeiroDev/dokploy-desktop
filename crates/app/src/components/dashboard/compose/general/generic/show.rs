//! ≈ `components/dashboard/compose/general/generic/show.tsx`: tarxeta "Provider" do
//! compose coas pestanas GitHub, GitLab, Bitbucket, Gitea, Git e Raw (editor do compose),
//! e o botón "Preview Compose" na cabeceira.

use std::rc::Rc;

use dokploy_api::routers::{bitbucket, compose, gitea, github, gitlab};
use dokploy_api::schema::application::{Application, GitProviderAccount};
use gpui_kit::*;

use super::{
    save_bitbucket_provider_compose, save_git_provider_compose, save_gitea_provider_compose,
    save_github_provider_compose, save_gitlab_provider_compose,
};
use crate::components::dashboard::application::general::generic::repo_provider_form::RepoProviderForm;
use crate::components::dashboard::application::general::generic::save_git_provider::SaveGitProvider;
use crate::components::dashboard::application::general::generic::unauthorized_git_provider::unauthorized_git_provider;
use crate::components::dashboard::compose::compose_query::{self, ComposeQuery};
use crate::components::dashboard::compose::general::compose_file_editor::ComposeFileEditor;
use crate::components::dashboard::compose::general::show_converted_compose;
use crate::components::icons::data_tools_icons;
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::color;
use crate::router::{self, Route, Settings};
use crate::utils::api;

/// `TabState`
const TABS: [(&str, &str); 6] = [
    ("github", "GitHub"),
    ("gitlab", "GitLab"),
    ("bitbucket", "Bitbucket"),
    ("gitea", "Gitea"),
    ("git", "Git"),
    ("raw", "Raw"),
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

pub struct ShowProviderFormCompose {
    compose_id: String,
    query: Entity<ComposeQuery>,
    accounts: Accounts,
    tab: Option<&'static str>,
    repo_forms: Vec<(&'static str, Entity<RepoProviderForm>)>,
    git: Option<Entity<SaveGitProvider>>,
    raw: Option<Entity<ComposeFileEditor>>,
    _sub: Subscription,
}

impl ShowProviderFormCompose {
    pub fn new(compose_id: String, _: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = compose_query::get(&compose_id, cx);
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
            compose_id,
            query,
            accounts: Accounts::default(),
            tab: None,
            repo_forms: Vec::new(),
            git: None,
            raw: None,
        }
    }

    fn disconnect(id: String, query: Entity<ComposeQuery>, cx: &mut App) {
        let request = api::call(cx, move |c| async move { compose::disconnect_git_provider(&c, &id).await });
        cx.spawn(async move |cx| {
            let result = request.await;
            cx.update(|cx| match result {
                Ok(()) => {
                    sonner::success("Repository disconnected successfully", None, cx);
                    compose_query::refetch(&query, cx);
                }
                Err(err) => {
                    sonner::error(format!("Failed to disconnect repository: {err:#}"), cx);
                }
            });
        })
        .detach();
    }

    fn tab_content(&mut self, tab: &'static str, window: &mut Window, cx: &mut Context<Self>) -> AnyElement {
        let id = self.compose_id.clone();
        match tab {
            "git" => self
                .git
                .get_or_insert_with(|| save_git_provider_compose::view(id, window, cx))
                .clone()
                .into_any_element(),
            "raw" => self
                .raw
                .get_or_insert_with(|| cx.new(|cx| ComposeFileEditor::new(id, window, cx)))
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
                    "github" => save_github_provider_compose::view(id, accounts, window, cx),
                    "gitlab" => save_gitlab_provider_compose::view(id, accounts, window, cx),
                    "bitbucket" => save_bitbucket_provider_compose::view(id, accounts, window, cx),
                    _ => save_gitea_provider_compose::view(id, accounts, window, cx),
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
        "raw" => icon(Lucide::Code).size(size).into_any_element(),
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
        .child(div().text_color(color::muted_foreground()).child(provider_icon(provider, px(32.))))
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
                        .id("compose-git-providers-link")
                        .cursor_pointer()
                        .text_color(color::foreground())
                        .on_click(|_, window, cx| router::navigate(Route::Settings(Settings::GitProviders), window, cx))
                        .child("Settings"),
                )
                .child("to do so."),
        )
}

/// `CardHeader` con título, descrición e, á dereita, `extra` + a icona `GitBranch`.
fn header(subtitle: &'static str, extra: Option<AnyElement>) -> Div {
    div()
        .flex()
        .items_start()
        .justify_between()
        .p_6()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_2()
                .child(div().text_base().font_weight(FontWeight::MEDIUM).child("Provider"))
                .child(card::description(subtitle)),
        )
        .child(
            div()
                .flex()
                .items_center()
                .gap_2()
                .children(extra)
                .child(icon(Lucide::GitBranch).size_6().text_color(color::muted_foreground())),
        )
}

impl Render for ShowProviderFormCompose {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let data = self.query.read(cx).data().cloned();
        // `Card className="group relative w-full bg-transparent"`
        let shell = card::card().bg(transparent_black()).w_full();

        if !self.accounts.loaded() {
            return shell.child(header("Select the source of your code", None)).child(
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

        // `compose && !compose.hasGitProviderAccess && compose.sourceType !== "raw"`
        if let Some(compose) = data
            .as_ref()
            .filter(|c| !c.has_git_provider_access.unwrap_or(true) && c.source_type.as_deref() != Some("raw"))
        {
            // `UnauthorizedGitProvider` le os mesmos campos que en application.
            let service: Application = self
                .query
                .read(cx)
                .raw()
                .and_then(|raw| serde_json::from_value(raw.clone()).ok())
                .unwrap_or_else(|| Application {
                    name: compose.name.clone(),
                    source_type: compose.source_type.clone(),
                    ..Default::default()
                });
            let weak = cx.entity().downgrade();
            let on_disconnect = Rc::new(move |_: &mut Window, cx: &mut App| {
                if let Some(this) = weak.upgrade() {
                    let (id, query) = {
                        let this = this.read(cx);
                        (this.compose_id.clone(), this.query.clone())
                    };
                    Self::disconnect(id, query, cx);
                }
            });
            return shell
                .child(header("Repository connection through unauthorized provider", None))
                .child(card::card_content().child(unauthorized_git_provider(&service, on_disconnect)));
        }

        // `useState(compose?.sourceType || "github")`
        if self.tab.is_none() && data.is_some() {
            let source = data.as_ref().map(|c| c.source_type().to_string()).unwrap_or_default();
            self.tab = Some(TABS.iter().find(|(v, _)| *v == source).map_or("github", |(v, _)| *v));
        }
        let current = self.tab.unwrap_or("github");
        let triggers = TABS
            .iter()
            .map(|(value, title)| {
                let value: &'static str = value;
                let active = value == current;
                div()
                    .id(SharedString::from(format!("compose-provider-tab-{value}")))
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
                    .child(provider_icon(value, px(16.)))
                    .child(*title)
            })
            .collect::<Vec<_>>();
        let content = self.tab_content(current, window, cx);
        let preview = show_converted_compose::trigger(self.compose_id.clone()).into_any_element();
        shell.child(header("Select the source of your code", Some(preview))).child(
            card::card_content()
                .child(div().id("compose-provider-tabs").flex().gap_4().overflow_x_scroll().children(triggers))
                .child(div().w_full().p_2().flex().flex_col().gap_4().child(content)),
        )
    }
}
