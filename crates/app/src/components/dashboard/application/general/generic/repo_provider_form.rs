//! Implementación común de `save-github-provider.tsx`, `save-gitlab-provider.tsx`,
//! `save-bitbucket-provider.tsx` e `save-gitea-provider.tsx`: os catro formularios
//! son iguais salvo nomes de campos, procedures e a ligazón ao repositorio.
//! Cada ficheiro `save_<x>_provider.rs` só escolle o `Provider`.
//!
//! Tamén serve para compose (`compose/general/generic/save-<x>-provider-compose.tsx`):
//! cambian `buildPath` por `composePath` e a mutation (`compose.update` con `sourceType`).

use dokploy_api::routers::{application, bitbucket, compose, gitea, github, gitlab};
use dokploy_api::schema::application::{Application, GitBranch, GitProviderAccount, GitRepository};
use dokploy_api::schema::compose::Compose;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Value, json};

use crate::components::dashboard::application::application_query::{self, ApplicationQuery};
use crate::components::dashboard::application::combobox::{ComboOption, Combobox, ComboboxEvent};
use crate::components::dashboard::application::list_input::ListInput;
use crate::components::dashboard::compose::compose_query::{self, ComposeQuery};
use crate::components::icons::data_tools_icons;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::select::{Select, SelectEvent};
use crate::components::ui::{form, sonner, switch, tooltip};
use crate::globals::color;
use crate::utils::api;

/// `VALID_BRANCH_REGEX = /^[a-zA-Z0-9._\-/#]+$/`
pub fn valid_branch(branch: &str) -> bool {
    !branch.is_empty()
        && branch
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '.' | '_' | '-' | '/' | '#'))
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Provider {
    Github,
    Gitlab,
    Bitbucket,
    Gitea,
}

impl Provider {
    /// `"github"`, `"gitlab"`... (tamén o prefixo dos campos `<x>Id`).
    pub fn key(self) -> &'static str {
        match self {
            Self::Github => "github",
            Self::Gitlab => "gitlab",
            Self::Bitbucket => "bitbucket",
            Self::Gitea => "gitea",
        }
    }

    /// Sufixo de `application.save<X>Provider`.
    fn procedure(self) -> &'static str {
        match self {
            Self::Github => "Github",
            Self::Gitlab => "Gitlab",
            Self::Bitbucket => "Bitbucket",
            Self::Gitea => "Gitea",
        }
    }

    fn account_label(self) -> &'static str {
        match self {
            Self::Github => "Github Account",
            Self::Gitlab => "Gitlab Account",
            Self::Bitbucket => "Bitbucket Account",
            Self::Gitea => "Gitea Account",
        }
    }

    fn account_placeholder(self) -> &'static str {
        match self {
            Self::Github => "Select a Github Account",
            Self::Gitlab => "Select a Gitlab Account",
            Self::Bitbucket => "Select a Bitbucket Account",
            Self::Gitea => "Select a Gitea Account",
        }
    }

    fn select_account_first(self) -> &'static str {
        match self {
            Self::Github => "Select a GitHub account first",
            Self::Gitlab => "Select a GitLab account first",
            Self::Bitbucket => "Select a Bitbucket account first",
            Self::Gitea => "Select a Gitea account first",
        }
    }

    /// Texto do erro nas versións de compose (con maiúscula).
    fn compose_save_error(self) -> &'static str {
        match self {
            Self::Github => "Error saving the Github provider",
            Self::Gitlab => "Error saving the Gitlab provider",
            Self::Bitbucket => "Error saving the Bitbucket provider",
            Self::Gitea => "Error saving the Gitea provider",
        }
    }

    fn save_error(self) -> &'static str {
        match self {
            Self::Github => "Error saving the github provider",
            Self::Gitlab => "Error saving the gitlab provider",
            Self::Bitbucket => "Error saving the Bitbucket provider",
            Self::Gitea => "Error saving the Gitea provider",
        }
    }
}

/// Servizo dono do formulario: a query que se le e se refresca ao gardar.
#[derive(Clone)]
pub enum Owner {
    /// `application.save<X>Provider`
    Application(Entity<ApplicationQuery>),
    /// `compose.update({ ..., sourceType })`
    Compose(Entity<ComposeQuery>),
}

impl Owner {
    pub fn is_compose(&self) -> bool {
        matches!(self, Self::Compose(_))
    }

    /// Os valores gardados do provedor (`form.reset(...)`), se xa cargou a query.
    fn saved(&self, provider: Provider, cx: &App) -> Option<Saved> {
        match self {
            Self::Application(q) => q.read(cx).data().map(|a| Saved::from_application(a, provider)),
            Self::Compose(q) => q.read(cx).data().map(|c| Saved::from_compose(c, provider)),
        }
    }

    pub fn refetch(&self, cx: &mut App) {
        match self {
            Self::Application(q) => application_query::refetch(q, cx),
            Self::Compose(q) => compose_query::refetch(q, cx),
        }
    }
}

/// Campos do provedor tal como están gardados no servizo.
struct Saved {
    account: Option<String>,
    owner: Option<String>,
    repo: Option<String>,
    branch: Option<String>,
    /// `buildPath` (application) ou `composePath` (compose).
    path: String,
    gitlab_project_id: Option<i64>,
    gitlab_path_namespace: Option<String>,
    bitbucket_slug: Option<String>,
    trigger_type: Option<String>,
    watch_paths: Vec<String>,
    enable_submodules: bool,
}

impl Saved {
    fn from_application(app: &Application, provider: Provider) -> Self {
        let (account, owner, repo, branch, path) = match provider {
            Provider::Github => (&app.github_id, &app.owner, &app.repository, &app.branch, &app.build_path),
            Provider::Gitlab => (
                &app.gitlab_id,
                &app.gitlab_owner,
                &app.gitlab_repository,
                &app.gitlab_branch,
                &app.gitlab_build_path,
            ),
            Provider::Bitbucket => (
                &app.bitbucket_id,
                &app.bitbucket_owner,
                &app.bitbucket_repository,
                &app.bitbucket_branch,
                &app.bitbucket_build_path,
            ),
            Provider::Gitea => (&app.gitea_id, &app.gitea_owner, &app.gitea_repository, &app.gitea_branch, &app.gitea_build_path),
        };
        Self {
            account: account.clone(),
            owner: owner.clone(),
            repo: repo.clone(),
            branch: branch.clone(),
            path: path.clone().unwrap_or_else(|| "/".into()),
            gitlab_project_id: app.gitlab_project_id,
            gitlab_path_namespace: app.gitlab_path_namespace.clone(),
            bitbucket_slug: app.bitbucket_repository_slug.clone(),
            trigger_type: app.trigger_type.clone(),
            watch_paths: app.watch_paths.clone().unwrap_or_default(),
            enable_submodules: app.enable_submodules.unwrap_or(false),
        }
    }

    fn from_compose(c: &Compose, provider: Provider) -> Self {
        let (account, owner, repo, branch) = match provider {
            Provider::Github => (&c.github_id, &c.owner, &c.repository, &c.branch),
            Provider::Gitlab => (&c.gitlab_id, &c.gitlab_owner, &c.gitlab_repository, &c.gitlab_branch),
            Provider::Bitbucket => (&c.bitbucket_id, &c.bitbucket_owner, &c.bitbucket_repository, &c.bitbucket_branch),
            Provider::Gitea => (&c.gitea_id, &c.gitea_owner, &c.gitea_repository, &c.gitea_branch),
        };
        Self {
            account: account.clone(),
            owner: owner.clone(),
            repo: repo.clone(),
            branch: branch.clone(),
            path: c.compose_path.clone().unwrap_or_default(),
            gitlab_project_id: c.gitlab_project_id,
            gitlab_path_namespace: c.gitlab_path_namespace.clone(),
            bitbucket_slug: c.bitbucket_repository_slug.clone(),
            trigger_type: c.trigger_type.clone(),
            watch_paths: c.watch_paths.clone().unwrap_or_default(),
            enable_submodules: c.enable_submodules.unwrap_or(false),
        }
    }
}

/// `repository: { owner, repo, id?, gitlabPathNamespace?, slug? }`
#[derive(Clone, Default, PartialEq)]
struct Repo {
    owner: String,
    repo: String,
    /// GitLab: id do proxecto.
    id: Option<i64>,
    /// GitLab: `gitlabPathNamespace`; Bitbucket: `slug`.
    extra: String,
}

pub struct RepoProviderForm {
    provider: Provider,
    /// `applicationId` ou `composeId`.
    service_id: String,
    owner: Owner,
    accounts: Vec<GitProviderAccount>,
    account: Entity<Select>,
    repo: Repo,
    repositories: Option<Vec<GitRepository>>,
    repositories_error: Option<SharedString>,
    loading_repositories: bool,
    branch: String,
    branches: Option<Vec<GitBranch>>,
    loading_branches: bool,
    /// `gitea.getGiteaUrl`
    gitea_url: Option<String>,
    repo_combo: Entity<Combobox>,
    branch_combo: Entity<Combobox>,
    build_path: Entity<InputState>,
    trigger_type: Entity<Select>,
    watch_paths: Entity<ListInput>,
    enable_submodules: bool,
    errors: Vec<(&'static str, String)>,
    saving: bool,
    loaded: bool,
    _subs: Vec<Subscription>,
}

impl RepoProviderForm {
    pub fn new(
        provider: Provider,
        application_id: String,
        accounts: Vec<GitProviderAccount>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let owner = Owner::Application(application_query::get(&application_id, cx));
        Self::with_owner(provider, application_id, owner, accounts, window, cx)
    }

    /// `<Save<X>ProviderCompose composeId>`
    pub fn new_compose(
        provider: Provider,
        compose_id: String,
        accounts: Vec<GitProviderAccount>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let owner = Owner::Compose(compose_query::get(&compose_id, cx));
        Self::with_owner(provider, compose_id, owner, accounts, window, cx)
    }

    fn with_owner(
        provider: Provider,
        service_id: String,
        owner: Owner,
        accounts: Vec<GitProviderAccount>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let account = cx.new(|_| {
            Select::new("", 960.)
                .placeholder(provider.account_placeholder())
                .options(accounts.iter().map(|a| (a.id.clone(), a.git_provider.name.clone())))
        });
        let repo_combo = cx.new(|cx| Combobox::new("Search repository...", "No repositories found.", window, cx));
        let branch_combo = cx.new(|cx| Combobox::new("Search branch...", "No branch found.", window, cx));
        let build_path = form::input_state(if owner.is_compose() { "docker-compose.yml" } else { "/" }, window, cx);
        let trigger_type = cx.new(|_| {
            Select::new("push", 960.)
                .placeholder("Select a trigger type")
                .options([("push", "On Push"), ("tag", "On Tag")])
        });
        let watch_paths = cx.new(|cx| {
            ListInput::new(
                &format!("{}-watch-paths", provider.key()),
                "Enter a path to watch (e.g., src/**, dist/*.js)",
                // compose: botón secundario "Add"
                !owner.is_compose(),
                window,
                cx,
            )
        });
        let on_load = |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            if !this.loaded
                && let Some(saved) = this.owner.saved(this.provider, cx)
            {
                this.loaded = true;
                this.reset(saved, window, cx);
            }
        };
        let load_sub = match &owner {
            Owner::Application(q) => cx.observe_in(q, window, move |this, _, window, cx| on_load(this, window, cx)),
            Owner::Compose(q) => cx.observe_in(q, window, move |this, _, window, cx| on_load(this, window, cx)),
        };
        let subs = vec![
            load_sub,
            cx.subscribe(&account, |this, _, _: &SelectEvent, cx| {
                // Cambiar de conta borra repositorio e rama.
                this.repo = Repo::default();
                this.branch.clear();
                this.load_repositories(cx);
                this.sync(cx);
            }),
            cx.subscribe(&repo_combo, |this, _, e: &ComboboxEvent, cx| {
                let ComboboxEvent::Select(value) = e;
                if let Some(repo) = this.repositories.as_ref().and_then(|list| {
                    list.iter().find(|r| this.repo_value(r) == value.as_ref()).cloned()
                }) {
                    this.repo = Repo {
                        owner: repo.owner_name(),
                        repo: repo.name.clone(),
                        id: repo.id,
                        extra: match this.provider {
                            Provider::Gitlab => repo.url.clone().unwrap_or_default(),
                            Provider::Bitbucket => repo.slug.clone().unwrap_or_default(),
                            _ => String::new(),
                        },
                    };
                    this.branch.clear();
                    this.load_branches(cx);
                    this.sync(cx);
                }
            }),
            cx.subscribe(&branch_combo, |this, _, e: &ComboboxEvent, cx| {
                let ComboboxEvent::Select(value) = e;
                this.branch = value.to_string();
                this.sync(cx);
            }),
            cx.observe(&trigger_type, |_, _, cx| cx.notify()),
        ];
        let mut this = Self {
            provider,
            service_id,
            owner: owner.clone(),
            accounts,
            account,
            repo: Repo::default(),
            repositories: None,
            repositories_error: None,
            loading_repositories: false,
            branch: String::new(),
            branches: None,
            loading_branches: false,
            gitea_url: None,
            repo_combo,
            branch_combo,
            build_path,
            trigger_type,
            watch_paths,
            enable_submodules: false,
            errors: Vec::new(),
            saving: false,
            loaded: false,
            _subs: subs,
        };
        if let Some(saved) = owner.saved(provider, cx) {
            this.loaded = true;
            this.reset(saved, window, cx);
        } else {
            this.sync(cx);
        }
        this
    }

    fn account_id(&self, cx: &App) -> String {
        self.account.read(cx).value().to_string()
    }

    /// Valor de cada repositorio na lista (`CommandItem value`).
    fn repo_value(&self, repo: &GitRepository) -> String {
        match self.provider {
            Provider::Gitlab => repo.url.clone().unwrap_or_default(),
            _ => format!("{}/{}", repo.owner_name(), repo.name),
        }
    }

    /// `form.reset(...)` cos datos do servizo.
    fn reset(&mut self, saved: Saved, window: &mut Window, cx: &mut Context<Self>) {
        let account = saved.account.unwrap_or_default();
        self.account.update(cx, |s, cx| {
            // `Select` só emite `Change` ao escoller: aquí poñemos o valor directamente.
            *s = Select::new(account.clone(), 960.)
                .placeholder(self.provider.account_placeholder())
                .options(self.accounts.iter().map(|a| (a.id.clone(), a.git_provider.name.clone())));
            cx.notify();
        });
        self.repo = Repo {
            owner: saved.owner.unwrap_or_default(),
            repo: saved.repo.unwrap_or_default(),
            id: saved.gitlab_project_id.filter(|_| self.provider == Provider::Gitlab),
            extra: match self.provider {
                Provider::Gitlab => saved.gitlab_path_namespace.unwrap_or_default(),
                Provider::Bitbucket => saved.bitbucket_slug.unwrap_or_default(),
                _ => String::new(),
            },
        };
        self.branch = saved.branch.unwrap_or_default();
        form::set_value(&self.build_path, saved.path, window, cx);
        let trigger = saved.trigger_type.unwrap_or_else(|| "push".into());
        self.trigger_type.update(cx, |s, cx| {
            *s = Select::new(trigger, 960.)
                .placeholder("Select a trigger type")
                .options([("push", "On Push"), ("tag", "On Tag")]);
            cx.notify();
        });
        self.watch_paths.update(cx, |w, cx| w.set_items(saved.watch_paths, cx));
        self.enable_submodules = saved.enable_submodules;
        self.load_repositories(cx);
        self.load_branches(cx);
        self.sync(cx);
    }

    fn load_repositories(&mut self, cx: &mut Context<Self>) {
        let account = self.account_id(cx);
        self.repositories = None;
        self.repositories_error = None;
        if account.is_empty() {
            self.loading_repositories = false;
            return;
        }
        self.loading_repositories = true;
        let provider = self.provider;
        if provider == Provider::Gitea {
            let id = account.clone();
            let request = api::call(cx, move |c| async move { gitea::get_gitea_url(&c, &id).await });
            cx.spawn(async move |this, cx| {
                if let Ok(url) = request.await {
                    this.update(cx, |this, cx| {
                        this.gitea_url = Some(url);
                        cx.notify();
                    })
                    .ok();
                }
            })
            .detach();
        }
        let request = api::call(cx, move |c| async move {
            match provider {
                Provider::Github => github::get_github_repositories(&c, &account).await,
                Provider::Gitlab => gitlab::get_gitlab_repositories(&c, &account).await,
                Provider::Bitbucket => bitbucket::get_bitbucket_repositories(&c, &account).await,
                Provider::Gitea => gitea::get_gitea_repositories(&c, &account).await,
            }
        });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.loading_repositories = false;
                match result {
                    Ok(list) => this.repositories = Some(list),
                    Err(err) => this.repositories_error = Some(format!("{err:#}").into()),
                }
                this.sync(cx);
            })
            .ok();
        })
        .detach();
    }

    fn load_branches(&mut self, cx: &mut Context<Self>) {
        let account = self.account_id(cx);
        self.branches = None;
        let repo_name = match self.provider {
            Provider::Bitbucket if !self.repo.extra.is_empty() => self.repo.extra.clone(),
            _ => self.repo.repo.clone(),
        };
        if account.is_empty() || self.repo.owner.is_empty() || repo_name.is_empty() {
            self.loading_branches = false;
            return;
        }
        self.loading_branches = true;
        let (provider, owner, id) = (self.provider, self.repo.owner.clone(), self.repo.id.unwrap_or(0));
        let request = api::call(cx, move |c| async move {
            match provider {
                Provider::Github => github::get_github_branches(&c, &account, &owner, &repo_name).await,
                Provider::Gitlab => gitlab::get_gitlab_branches(&c, &account, &owner, &repo_name, id).await,
                Provider::Bitbucket => bitbucket::get_bitbucket_branches(&c, &account, &owner, &repo_name).await,
                Provider::Gitea => gitea::get_gitea_branches(&c, &account, &owner, &repo_name).await,
            }
        });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.loading_branches = false;
                this.branches = Some(result.unwrap_or_default());
                this.sync(cx);
            })
            .ok();
        })
        .detach();
    }

    /// Actualiza os textos e opcións dos dous combobox co estado actual.
    fn sync(&mut self, cx: &mut Context<Self>) {
        let has_account = !self.account_id(cx).is_empty();
        let repo_trigger = if self.repo.owner.is_empty() {
            "Select repository".to_string()
        } else if self.loading_repositories {
            "Loading....".to_string()
        } else {
            self.repo.repo.clone()
        };
        let repo_notice = if !has_account {
            Some(self.provider.select_account_first().into())
        } else if self.loading_repositories {
            Some("Loading Repositories....".into())
        } else {
            None
        };
        let repo_options: Vec<ComboOption> = self
            .repositories
            .iter()
            .flatten()
            .map(|r| ComboOption {
                value: self.repo_value(r).into(),
                label: r.name.clone().into(),
                detail: Some(r.owner_name().into()),
            })
            .collect();
        let selected_repo = self
            .repositories
            .iter()
            .flatten()
            .find(|r| match self.provider {
                Provider::Gitlab => r.url.as_deref() == Some(self.repo.extra.as_str()),
                _ => r.name == self.repo.repo && r.owner_name() == self.repo.owner,
            })
            .map(|r| SharedString::from(self.repo_value(r)));
        self.repo_combo.update(cx, |c, cx| {
            c.set_trigger(repo_trigger, cx);
            c.set_notice(repo_notice, cx);
            c.set_options(repo_options, cx);
            c.set_selected(selected_repo, cx);
        });

        let branch_trigger = if self.loading_branches {
            "Loading....".to_string()
        } else if self.branch.is_empty() {
            "Select branch".to_string()
        } else {
            self.branch.clone()
        };
        let branch_notice = if self.loading_branches {
            Some("Loading Branches....".into())
        } else if self.repo.owner.is_empty() {
            Some("Select a repository".into())
        } else {
            None
        };
        let branch_options: Vec<ComboOption> = self
            .branches
            .iter()
            .flatten()
            .map(|b| ComboOption {
                value: b.name.clone().into(),
                label: b.name.clone().into(),
                detail: None,
            })
            .collect();
        let selected_branch = (!self.branch.is_empty()).then(|| SharedString::from(self.branch.clone()));
        self.branch_combo.update(cx, |c, cx| {
            c.set_trigger(branch_trigger, cx);
            c.set_notice(branch_notice, cx);
            c.set_options(branch_options, cx);
            c.set_selected(selected_branch, cx);
        });
        cx.notify();
    }

    /// URL de "View Repository" (só se hai repositorio). `account_url`: `githubUrl`/`gitlabUrl`
    /// da conta escollida (os servidores propios non están en github.com).
    fn repository_url(&self, account_url: Option<String>) -> Option<String> {
        if self.repo.owner.is_empty() || self.repo.repo.is_empty() {
            return None;
        }
        Some(match self.provider {
            Provider::Github => {
                let base = account_url.unwrap_or_else(|| "https://github.com".into());
                format!("{base}/{}/{}", self.repo.owner, self.repo.repo)
            }
            Provider::Gitlab => {
                let base = account_url
                    .map(|u| u.trim_end_matches('/').to_string())
                    .filter(|u| !u.is_empty())
                    .unwrap_or_else(|| "https://gitlab.com".into());
                format!("{base}/{}", self.repo.extra)
            }
            Provider::Bitbucket => format!(
                "https://bitbucket.org/{}/{}",
                self.repo.owner,
                if self.repo.extra.is_empty() { &self.repo.repo } else { &self.repo.extra }
            ),
            Provider::Gitea => format!(
                "{}/{}/{}",
                self.gitea_url.clone().unwrap_or_default(),
                self.repo.owner,
                self.repo.repo
            ),
        })
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let account = self.account_id(cx);
        let build_path = form::value_trimmed(&self.build_path, cx);
        let mut errors = Vec::new();
        if build_path.is_empty() {
            // compose: `composePath: z.string().min(1)` (mensaxe por defecto de zod).
            let message = if self.owner.is_compose() {
                "Too small: expected string to have >=1 characters"
            } else {
                "Path is required"
            };
            errors.push(("buildPath", message.to_string()));
        }
        if self.repo.owner.is_empty() || self.repo.repo.is_empty() {
            errors.push(("repository", "Repository is required".to_string()));
        }
        if self.branch.is_empty() {
            errors.push(("branch", "Branch is required".to_string()));
        } else if !valid_branch(&self.branch) {
            errors.push(("branch", "Invalid branch name".to_string()));
        }
        if account.is_empty() {
            let name = match self.provider {
                Provider::Github => "Github",
                Provider::Gitlab => "Gitlab",
                Provider::Bitbucket => "Bitbucket",
                Provider::Gitea => "Gitea",
            };
            errors.push(("account", format!("{name} Provider is required")));
        }
        self.errors = errors;
        if !self.errors.is_empty() || self.saving {
            cx.notify();
            return;
        }
        let watch_paths: Vec<String> = self.watch_paths.read(cx).items().to_vec();
        let (repo, branch, id) = (self.repo.clone(), self.branch.clone(), self.service_id.clone());
        if self.owner.is_compose() {
            let mut input: Value = match self.provider {
                Provider::Github => json!({
                    "branch": branch, "repository": repo.repo, "owner": repo.owner, "githubId": account,
                    "triggerType": self.trigger_type.read(cx).value().to_string(),
                }),
                Provider::Gitlab => json!({
                    "gitlabBranch": branch, "gitlabRepository": repo.repo, "gitlabOwner": repo.owner,
                    "gitlabId": account, "gitlabProjectId": repo.id, "gitlabPathNamespace": repo.extra,
                }),
                Provider::Bitbucket => json!({
                    "bitbucketBranch": branch, "bitbucketRepository": repo.repo,
                    "bitbucketRepositorySlug": if repo.extra.is_empty() { repo.repo.clone() } else { repo.extra.clone() },
                    "bitbucketOwner": repo.owner, "bitbucketId": account,
                }),
                Provider::Gitea => json!({
                    "giteaBranch": branch, "giteaRepository": repo.repo, "giteaOwner": repo.owner, "giteaId": account,
                }),
            };
            if let Some(map) = input.as_object_mut() {
                map.insert("composeId".into(), id.into());
                map.insert("composePath".into(), build_path.into());
                map.insert("sourceType".into(), self.provider.key().into());
                map.insert("watchPaths".into(), watch_paths.into());
                map.insert("enableSubmodules".into(), self.enable_submodules.into());
            }
            let request = api::call(cx, move |c| async move { compose::update(&c, &input).await });
            self.finish_submit(request, self.provider.compose_save_error(), cx);
            return;
        }
        let input: Value = match self.provider {
            Provider::Github => json!({
                "branch": branch, "repository": repo.repo, "applicationId": id, "owner": repo.owner,
                "buildPath": build_path, "githubId": account, "watchPaths": watch_paths,
                "triggerType": self.trigger_type.read(cx).value().to_string(),
                "enableSubmodules": self.enable_submodules,
            }),
            Provider::Gitlab => json!({
                "gitlabBranch": branch, "gitlabRepository": repo.repo, "gitlabOwner": repo.owner,
                "gitlabBuildPath": build_path, "gitlabId": account, "applicationId": id,
                "gitlabProjectId": repo.id, "gitlabPathNamespace": repo.extra,
                "watchPaths": watch_paths, "enableSubmodules": self.enable_submodules,
            }),
            Provider::Bitbucket => json!({
                "bitbucketBranch": branch, "bitbucketRepository": repo.repo,
                "bitbucketRepositorySlug": if repo.extra.is_empty() { repo.repo.clone() } else { repo.extra.clone() },
                "bitbucketOwner": repo.owner, "bitbucketBuildPath": build_path, "bitbucketId": account,
                "applicationId": id, "watchPaths": watch_paths, "enableSubmodules": self.enable_submodules,
            }),
            Provider::Gitea => json!({
                "giteaBranch": branch, "giteaRepository": repo.repo, "giteaOwner": repo.owner,
                "giteaBuildPath": build_path, "giteaId": account, "applicationId": id,
                "watchPaths": watch_paths, "enableSubmodules": self.enable_submodules,
            }),
        };
        let procedure = self.provider.procedure();
        let request = api::call(cx, move |c| async move { application::save_provider(&c, procedure, &input).await });
        self.finish_submit(request, self.provider.save_error(), cx);
    }

    /// Envía a mutation e amosa o toast; ao gardar refresca a query do servizo.
    fn finish_submit(
        &mut self,
        request: impl std::future::Future<Output = anyhow::Result<()>> + 'static,
        error: &'static str,
        cx: &mut Context<Self>,
    ) {
        self.saving = true;
        cx.notify();
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.saving = false;
                match result {
                    Ok(()) => {
                        sonner::success("Service Provider Saved", None, cx);
                        this.owner.refetch(cx);
                    }
                    Err(_) => {
                        sonner::error(error, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn error(&self, field: &str) -> Option<String> {
        self.errors.iter().find(|(f, _)| *f == field).map(|(_, m)| m.clone())
    }
}

impl Render for RepoProviderForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let account_id = self.account_id(cx);
        let account_url = self.accounts.iter().find(|a| a.id == account_id).and_then(|a| a.url.clone());
        let repo_url = self.repository_url(account_url);
        let is_push = self.trigger_type.read(cx).value().as_ref() == "push";
        let provider = self.provider;
        let icon_el = match provider {
            Provider::Github => data_tools_icons::github_icon().into_any_element(),
            _ => data_tools_icons::git_icon(provider.key(), px(16.))
                .map(IntoElement::into_any_element)
                .unwrap_or_else(|| div().into_any_element()),
        };

        div()
            .flex()
            .flex_col()
            .gap_4()
            .py_3()
            .when_some(self.repositories_error.clone().filter(|_| provider != Provider::Github), |el, e| {
                el.child(alert_block(AlertType::Error, e))
            })
            .child(
                form::item()
                    .child(form::label(provider.account_label()))
                    .child(self.account.clone())
                    .when_some(self.error("account"), |el, e| el.child(form::message(e))),
            )
            .child(
                form::item()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .justify_between()
                            .child(form::label("Repository"))
                            .when_some(repo_url, |el, url| {
                                el.child(
                                    div()
                                        .id("view-repository")
                                        .flex()
                                        .items_center()
                                        .gap_1()
                                        .text_sm()
                                        .text_color(color::muted_foreground())
                                        .cursor_pointer()
                                        .hover(|s| s.text_color(color::primary()))
                                        .on_click(move |_, _, cx| cx.open_url(&url))
                                        .child(icon_el)
                                        .child("View Repository"),
                                )
                            }),
                    )
                    .child(self.repo_combo.clone())
                    .when(self.error("repository").is_some(), |el| el.child(form::message("Repository is required"))),
            )
            .child(
                div()
                    .flex()
                    .gap_4()
                    .child(
                        form::item()
                            .flex_1()
                            .child(form::label("Branch"))
                            .child(self.branch_combo.clone())
                            .when_some(self.error("branch"), |el, e| el.child(form::message(e))),
                    )
                    .child(
                        form::text_field(
                            if self.owner.is_compose() { "Compose Path" } else { "Build Path" },
                            &self.build_path,
                            self.error("buildPath").as_deref(),
                        )
                        .flex_1(),
                    ),
            )
            .when(provider == Provider::Github, |el| {
                el.child(
                    form::item()
                        .child(
                            div().flex().items_center().gap_2().child(form::label("Trigger Type")).child(tooltip::help(
                                "trigger-type-help",
                                "Choose when to trigger deployments: on push to the selected branch or when a new tag is created.",
                            )),
                        )
                        .child(self.trigger_type.clone()),
                )
            })
            .when(provider != Provider::Github || is_push, |el| {
                el.child(
                    form::item()
                        .child(div().flex().items_center().gap_2().child(form::label("Watch Paths")).child(tooltip::help(
                            "watch-paths-help",
                            "Add paths to watch for changes. When files in these paths change, a new deployment will be triggered.",
                        )))
                        .child(self.watch_paths.clone()),
                )
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(switch::switch(
                        "enable-submodules",
                        self.enable_submodules,
                        false,
                        cx.listener(|this, _, _, cx| {
                            this.enable_submodules = !this.enable_submodules;
                            cx.notify();
                        }),
                    ))
                    .child(form::label("Enable Submodules")),
            )
            .child(
                div().flex().justify_end().child(
                    Button::new("save-repo-provider")
                        .loading(self.saving)
                        .on_click(cx.listener(|this, _, _, cx| this.submit(cx)))
                        .child("Save"),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::valid_branch;

    #[test]
    fn branch_regex() {
        assert!(valid_branch("feature/x-1.2#3"));
        assert!(!valid_branch("main; rm -rf /"));
        assert!(!valid_branch(""));
    }
}
