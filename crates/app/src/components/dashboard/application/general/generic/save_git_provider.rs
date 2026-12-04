//! ≈ `components/dashboard/application/general/generic/save-git-provider.tsx`:
//! repositorio Git calquera (URL, chave SSH opcional, rama e build path).

use dokploy_api::routers::{application, ssh_key};
use dokploy_api::schema::application::{Application, SshKeyOption};
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::json;

use super::repo_provider_form::valid_branch;
use crate::components::dashboard::application::application_query::{self, ApplicationQuery};
use crate::components::dashboard::application::form::{self, ListInput};
use crate::components::icons::data_tools_icons;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::select::Select;
use crate::components::ui::{sonner, switch};
use crate::globals::color;
use crate::router::{self, Route, Settings};
use crate::utils::api;

pub struct SaveGitProvider {
    application_id: String,
    query: Entity<ApplicationQuery>,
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
        let query = application_query::get(&application_id, cx);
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
        let subs = vec![
            cx.observe_in(&query, window, |this, query, window, cx| {
                if !this.loaded
                    && let Some(app) = query.read(cx).data().cloned()
                {
                    this.reset(&app, window, cx);
                }
            }),
            cx.observe(&repository_url, |_, _, cx| cx.notify()),
        ];
        let mut this = Self {
            application_id,
            query: query.clone(),
            ssh_keys: None,
            ssh_key: cx.new(|_| Select::new("", 240.).placeholder("Select a key")),
            repository_url,
            branch: form::input_state("Branch", window, cx),
            build_path: form::input_state("/", window, cx),
            watch_paths: cx.new(|cx| {
                ListInput::new("git-watch-paths", "Enter a path to watch (e.g., src/**, dist/*.js)", false, window, cx)
            }),
            enable_submodules: false,
            errors: Vec::new(),
            pending: false,
            loaded: false,
            _subs: subs,
        };
        if let Some(app) = query.read(cx).data().cloned() {
            this.reset(&app, window, cx);
        }
        this
    }

    fn set_key_options(&mut self, keys: &[SshKeyOption], cx: &mut Context<Self>) {
        let mut options: Vec<(String, String)> = keys.iter().map(|k| (k.ssh_key_id.clone(), k.name.clone())).collect();
        options.push(("none".into(), "None".into()));
        self.ssh_key.update(cx, |s, cx| s.set_options(options, cx));
    }

    fn reset(&mut self, app: &Application, window: &mut Window, cx: &mut Context<Self>) {
        self.loaded = true;
        let key = app.custom_git_ssh_key_id.clone().unwrap_or_default();
        let keys = self.ssh_keys.clone().unwrap_or_default();
        self.ssh_key.update(cx, |s, cx| {
            *s = Select::new(key, 240.).placeholder("Select a key");
            cx.notify();
        });
        self.set_key_options(&keys, cx);
        form::set_input(&self.branch, app.custom_git_branch.clone().unwrap_or_default(), window, cx);
        form::set_input(
            &self.build_path,
            app.custom_git_build_path.clone().unwrap_or_else(|| "/".into()),
            window,
            cx,
        );
        form::set_input(&self.repository_url, app.custom_git_url.clone().unwrap_or_default(), window, cx);
        let paths = app.watch_paths.clone().unwrap_or_default();
        self.watch_paths.update(cx, |w, cx| w.set_items(paths, cx));
        self.enable_submodules = app.enable_submodules.unwrap_or(false);
        cx.notify();
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let url = form::input_value(&self.repository_url, cx);
        let branch = form::input_value(&self.branch, cx);
        let build_path = form::input_value(&self.build_path, cx);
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
            errors.push(("buildPath", "Path is required"));
        }
        self.errors = errors;
        if !self.errors.is_empty() || self.pending {
            cx.notify();
            return;
        }
        let key = self.ssh_key.read(cx).value().to_string();
        let input = json!({
            "customGitBranch": branch,
            "customGitBuildPath": build_path,
            "customGitUrl": url,
            "customGitSSHKeyId": if key.is_empty() || key == "none" { None } else { Some(key) },
            "applicationId": self.application_id,
            "watchPaths": self.watch_paths.read(cx).items(),
            "enableSubmodules": self.enable_submodules,
        });
        self.pending = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { application::save_provider(&c, "Git", &input).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Git Provider Saved", None, cx);
                        application_query::refetch(&this.query, cx);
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
                            .child(form::text_input(&self.repository_url))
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
                    .child(form::text_field("Build Path", &self.build_path, self.error("buildPath")).flex_1()),
            )
            .child(
                form::item()
                    .child(div().flex().items_center().gap_2().child(form::label("Watch Paths")).child(form::help(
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
