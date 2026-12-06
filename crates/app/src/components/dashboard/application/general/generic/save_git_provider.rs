//! ≈ `components/dashboard/application/general/generic/save-git-provider.tsx`:
//! repositorio Git calquera (URL, chave SSH opcional, rama e build path).
//! Tamén `compose/general/generic/save-git-provider-compose.tsx` (`composePath` e
//! `compose.update` con `sourceType: "git"`).

use dokploy_api::routers::{application, compose, ssh_key};
use dokploy_api::schema::application::SshKeyOption;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::json;

use super::repo_provider_form::{Owner, valid_branch};
use crate::components::dashboard::application::application_query;
use crate::components::dashboard::application::list_input::ListInput;
use crate::components::dashboard::compose::compose_query;
use crate::components::icons::data_tools_icons;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::select::Select;
use crate::components::ui::{form, sonner, switch, tooltip};
use crate::globals::color;
use crate::router::{self, Route, Settings};
use crate::utils::api;

/// Campos `customGit*` gardados no servizo.
struct SavedGit {
    ssh_key: Option<String>,
    branch: Option<String>,
    path: String,
    url: Option<String>,
    watch_paths: Vec<String>,
    enable_submodules: bool,
}

fn saved(owner: &Owner, cx: &App) -> Option<SavedGit> {
    match owner {
        Owner::Application(q) => q.read(cx).data().map(|app| SavedGit {
            ssh_key: app.custom_git_ssh_key_id.clone(),
            branch: app.custom_git_branch.clone(),
            path: app.custom_git_build_path.clone().unwrap_or_else(|| "/".into()),
            url: app.custom_git_url.clone(),
            watch_paths: app.watch_paths.clone().unwrap_or_default(),
            enable_submodules: app.enable_submodules.unwrap_or(false),
        }),
        Owner::Compose(q) => q.read(cx).data().map(|c| SavedGit {
            ssh_key: c.custom_git_ssh_key_id.clone(),
            branch: c.custom_git_branch.clone(),
            path: c.compose_path.clone().unwrap_or_default(),
            url: c.custom_git_url.clone(),
            watch_paths: c.watch_paths.clone().unwrap_or_default(),
            enable_submodules: c.enable_submodules.unwrap_or(false),
        }),
    }
}

pub struct SaveGitProvider {
    /// `applicationId` ou `composeId`.
    service_id: String,
    owner: Owner,
    ssh_keys: Option<Vec<SshKeyOption>>,
    ssh_key: Entity<Select>,
    repository_url: Entity<InputState>,
    branch: Entity<InputState>,
    build_path: Entity<InputState>,
    watch_paths: Entity<ListInput>,
    enable_submodules: bool,
    errors: Vec<(&'static str, &'static str)>,
    pending: bool,
    loaded: bool,
    _subs: Vec<Subscription>,
}

impl SaveGitProvider {
    pub fn new(application_id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let owner = Owner::Application(application_query::get(&application_id, cx));
        Self::with_owner(application_id, owner, window, cx)
    }

    /// `<SaveGitProviderCompose composeId>`
    pub fn new_compose(compose_id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let owner = Owner::Compose(compose_query::get(&compose_id, cx));
        Self::with_owner(compose_id, owner, window, cx)
    }

    fn with_owner(service_id: String, owner: Owner, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let is_compose = matches!(owner, Owner::Compose(_));
        let request = api::call(cx, |c| async move { ssh_key::all_for_apps(&c).await });
        cx.spawn(async move |this, cx| {
            let keys = request.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                this.set_key_options(&keys, cx);
                this.ssh_keys = Some(keys);
                cx.notify();
            })
            .ok();
        })
        .detach();
        let repository_url = form::input_state("Repository URL", window, cx);
        let on_load = |this: &mut Self, window: &mut Window, cx: &mut Context<Self>| {
            if !this.loaded
                && let Some(data) = saved(&this.owner, cx)
            {
                this.reset(data, window, cx);
            }
        };
        let load_sub = match &owner {
            Owner::Application(q) => cx.observe_in(q, window, move |this, _, window, cx| on_load(this, window, cx)),
            Owner::Compose(q) => cx.observe_in(q, window, move |this, _, window, cx| on_load(this, window, cx)),
        };
        let subs = vec![
            load_sub,
            cx.observe(&repository_url, |_, _, cx| cx.notify()),
        ];
        let mut this = Self {
            service_id,
            owner: owner.clone(),
            ssh_keys: None,
            ssh_key: cx.new(|_| Select::new("", 240.).placeholder("Select a key")),
            repository_url,
            branch: form::input_state("Branch", window, cx),
            build_path: form::input_state(if is_compose { "docker-compose.yml" } else { "/" }, window, cx),
            watch_paths: cx.new(|cx| {
                ListInput::new("git-watch-paths", "Enter a path to watch (e.g., src/**, dist/*.js)", false, window, cx)
            }),
            enable_submodules: false,
            errors: Vec::new(),
            pending: false,
            loaded: false,
            _subs: subs,
        };
        if let Some(data) = saved(&owner, cx) {
            this.reset(data, window, cx);
        }
        this
    }

    fn set_key_options(&mut self, keys: &[SshKeyOption], cx: &mut Context<Self>) {
        let mut options: Vec<(String, String)> = keys.iter().map(|k| (k.ssh_key_id.clone(), k.name.clone())).collect();
        options.push(("none".into(), "None".into()));
        self.ssh_key.update(cx, |s, cx| s.set_options(options, cx));
    }

    fn reset(&mut self, data: SavedGit, window: &mut Window, cx: &mut Context<Self>) {
        self.loaded = true;
        let key = data.ssh_key.unwrap_or_default();
        let keys = self.ssh_keys.clone().unwrap_or_default();
        self.ssh_key.update(cx, |s, cx| {
            *s = Select::new(key, 240.).placeholder("Select a key");
            cx.notify();
        });
        self.set_key_options(&keys, cx);
        form::set_value(&self.branch, data.branch.unwrap_or_default(), window, cx);
        form::set_value(&self.build_path, data.path, window, cx);
        form::set_value(&self.repository_url, data.url.unwrap_or_default(), window, cx);
        self.watch_paths.update(cx, |w, cx| w.set_items(data.watch_paths, cx));
        self.enable_submodules = data.enable_submodules;
        cx.notify();
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let url = form::value_trimmed(&self.repository_url, cx);
        let branch = form::value_trimmed(&self.branch, cx);
        let build_path = form::value_trimmed(&self.build_path, cx);
        let mut errors = Vec::new();
        if url.is_empty() {
            errors.push(("repositoryURL", "Repository URL is required"));
        }
        if branch.is_empty() {
            errors.push(("branch", "Branch required"));
        } else if !valid_branch(&branch) {
            errors.push(("branch", "Invalid branch name"));
        }
        if build_path.is_empty() {
            errors.push((
                "buildPath",
                if self.is_compose() {
                    "Too small: expected string to have >=1 characters"
                } else {
                    "Path is required"
                },
            ));
        }
        self.errors = errors;
        if !self.errors.is_empty() || self.pending {
            cx.notify();
            return;
        }
        let key = self.ssh_key.read(cx).value().to_string();
        let key = if key.is_empty() || key == "none" { None } else { Some(key) };
        self.pending = true;
        cx.notify();
        if self.is_compose() {
            let input = json!({
                "customGitBranch": branch,
                "customGitUrl": url,
                "customGitSSHKeyId": key,
                "composeId": self.service_id,
                "sourceType": "git",
                "composePath": build_path,
                "watchPaths": self.watch_paths.read(cx).items(),
                "enableSubmodules": self.enable_submodules,
            });
            let request = api::call(cx, move |c| async move { compose::update(&c, &input).await });
            self.finish_submit(request, cx);
            return;
        }
        let input = json!({
            "customGitBranch": branch,
            "customGitBuildPath": build_path,
            "customGitUrl": url,
            "customGitSSHKeyId": key,
            "applicationId": self.service_id,
            "watchPaths": self.watch_paths.read(cx).items(),
            "enableSubmodules": self.enable_submodules,
        });
        let request = api::call(cx, move |c| async move { application::save_provider(&c, "Git", &input).await });
        self.finish_submit(request, cx);
    }

    fn is_compose(&self) -> bool {
        matches!(self.owner, Owner::Compose(_))
    }

    fn finish_submit(&mut self, request: impl std::future::Future<Output = anyhow::Result<()>> + 'static, cx: &mut Context<Self>) {
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Git Provider Saved", None, cx);
                        this.owner.refetch(cx);
                    }
                    Err(_) => {
                        sonner::error("Error saving the Git provider", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn error(&self, field: &str) -> Option<&'static str> {
        self.errors.iter().find(|(f, _)| *f == field).map(|(_, m)| *m)
    }
}

impl Render for SaveGitProvider {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let url = self.repository_url.read(cx).value().to_string();
        let has_keys = self.ssh_keys.as_ref().is_some_and(|k| !k.is_empty());
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_4()
                    .child(
                        form::item()
                            .flex_1()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .justify_between()
                                    .h_5()
                                    .child(form::label("Repository URL"))
                                    .when(url.starts_with("https://"), |el| {
                                        let url = url.clone();
                                        el.child(
                                            div()
                                                .id("view-git-repository")
                                                .flex()
                                                .items_center()
                                                .gap_1()
                                                .text_sm()
                                                .text_color(color::muted_foreground())
                                                .cursor_pointer()
                                                .hover(|s| s.text_color(color::primary()))
                                                .on_click(move |_, _, cx| cx.open_url(&url))
                                                .children(data_tools_icons::git_icon("git", px(16.)))
                                                .child("View Repository"),
                                        )
                                    }),
                            )
                            .child(form::input(&self.repository_url))
                            .when_some(self.error("repositoryURL"), |el, e| el.child(form::message(e))),
                    )
                    .when(has_keys, |el| {
                        el.child(
                            form::item()
                                .w(px(240.))
                                .child(
                                    div()
                                        .flex()
                                        .justify_between()
                                        .child(form::label("SSH Key"))
                                        .child(icon(Lucide::Lock).text_color(color::muted_foreground())),
                                )
                                .child(self.ssh_key.clone()),
                        )
                    })
                    .when(!has_keys, |el| {
                        el.child(
                            div().mt_7().child(
                                Button::new("add-ssh-key")
                                    .variant(Variant::Secondary)
                                    .on_click(|_, window, cx| {
                                        router::navigate(Route::Settings(Settings::SshKeys), window, cx)
                                    })
                                    .child(icon(Lucide::KeyRound))
                                    .child("Add SSH Key"),
                            ),
                        )
                    }),
            )
            .child(
                div()
                    .flex()
                    .gap_4()
                    .child(form::text_field("Branch", &self.branch, self.error("branch")).flex_1())
                    .child(
                        form::text_field(
                            if self.is_compose() { "Compose Path" } else { "Build Path" },
                            &self.build_path,
                            self.error("buildPath"),
                        )
                        .flex_1(),
                    ),
            )
            .child(
                form::item()
                    .child(div().flex().items_center().gap_2().child(form::label("Watch Paths")).child(tooltip::help(
                        "git-watch-paths-help",
                        "Add paths to watch for changes. When files in these paths change, a new deployment will be triggered. This will work only when manual webhook is setup.",
                    )))
                    .child(self.watch_paths.clone()),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(switch::switch(
                        "git-enable-submodules",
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
                    Button::new("save-git-provider")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, _, cx| this.submit(cx)))
                        .child("Save"),
                ),
            )
    }
}
