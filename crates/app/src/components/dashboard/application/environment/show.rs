//! ≈ `components/dashboard/application/environment/show.tsx`: variables de entorno da
//! aplicación e, con Dockerfile, build args, build secrets e "Create Environment File".
//! Ctrl/Cmd+S garda.

use dokploy_api::routers::application;
use dokploy_api::schema::application::Application;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::json;

use crate::components::ui::secrets::{self, Secrets};
use crate::components::dashboard::application::application_query::{self, ApplicationQuery};
use crate::components::dashboard::application::form;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::{card, sonner};
use crate::globals::color;
use crate::utils::{api, session};

/// Valores do formulario (`EnvironmentSchema`).
#[derive(Clone, PartialEq)]
struct Values {
    env: String,
    build_args: String,
    build_secrets: String,
    create_env_file: bool,
}

impl Values {
    fn from_app(app: &Application) -> Self {
        Self {
            env: app.env.clone().unwrap_or_default(),
            build_args: app.build_args.clone().unwrap_or_default(),
            build_secrets: app.build_secrets.clone().unwrap_or_default(),
            create_env_file: app.create_env_file.unwrap_or(true),
        }
    }
}

pub struct ShowEnvironment {
    application_id: String,
    query: Entity<ApplicationQuery>,
    env: Entity<Secrets>,
    build_args: Entity<Secrets>,
    build_secrets: Entity<Secrets>,
    create_env_file: bool,
    /// Últimos valores do servidor aplicados ao formulario.
    saved: Option<Values>,
    pending: bool,
    _subs: Vec<Subscription>,
}

impl ShowEnvironment {
    pub fn new(application_id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = application_query::get(&application_id, cx);
        let env = cx.new(|cx| Secrets::new("env", "NODE_ENV=production\nPORT=3000", window, cx));
        let build_args = cx.new(|cx| Secrets::new("build-args", "NPM_TOKEN=xyz", window, cx));
        let build_secrets = cx.new(|cx| Secrets::new("build-secrets", "NPM_TOKEN=xyz", window, cx));
        let subs = vec![
            cx.observe_in(&query, window, |this, query, window, cx| {
                if let Some(app) = query.read(cx).data().cloned() {
                    this.maybe_reset(&app, window, cx);
                }
            }),
            cx.observe(&env, |_, _, cx| cx.notify()),
            cx.observe(&build_args, |_, _, cx| cx.notify()),
            cx.observe(&build_secrets, |_, _, cx| cx.notify()),
            cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
        ];
        let mut this = Self {
            application_id,
            query: query.clone(),
            env,
            build_args,
            build_secrets,
            create_env_file: true,
            saved: None,
            pending: false,
            _subs: subs,
        };
        if let Some(app) = query.read(cx).data().cloned() {
            this.maybe_reset(&app, window, cx);
        }
        this
    }

    fn current(&self, cx: &App) -> Values {
        Values {
            env: self.env.read(cx).value(cx),
            build_args: self.build_args.read(cx).value(cx),
            build_secrets: self.build_secrets.read(cx).value(cx),
            create_env_file: self.create_env_file,
        }
    }

    /// "Skip reset while editing so background refetches don't wipe edits"
    fn maybe_reset(&mut self, app: &Application, window: &mut Window, cx: &mut Context<Self>) {
        let server = Values::from_app(app);
        let dirty = self.saved.as_ref().is_some_and(|saved| *saved != self.current(cx));
        if self.saved.as_ref() == Some(&server) || dirty {
            return;
        }
        self.apply(server, window, cx);
    }

    fn apply(&mut self, values: Values, window: &mut Window, cx: &mut Context<Self>) {
        self.env.update(cx, |s, cx| s.set_value(values.env.clone(), window, cx));
        self.build_args.update(cx, |s, cx| s.set_value(values.build_args.clone(), window, cx));
        self.build_secrets.update(cx, |s, cx| s.set_value(values.build_secrets.clone(), window, cx));
        self.create_env_file = values.create_env_file;
        self.saved = Some(values);
        cx.notify();
    }

    fn has_changes(&self, cx: &App) -> bool {
        let server = self.query.read(cx).data().map(Values::from_app);
        server.is_some_and(|s| s != self.current(cx))
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let values = self.current(cx);
        let input = json!({
            "env": values.env,
            "buildArgs": values.build_args,
            "buildSecrets": values.build_secrets,
            "createEnvFile": values.create_env_file,
            "applicationId": self.application_id,
        });
        self.pending = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { application::save_environment(&c, &input).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Environments Added", None, cx);
                        // `utils.application.one.setData` + `form.reset(formData)`
                        let saved = values.clone();
                        this.query.update(cx, |q, cx| {
                            q.update_local(
                                |app| {
                                    app.env = Some(saved.env.clone());
                                    app.build_args = Some(saved.build_args.clone());
                                    app.build_secrets = Some(saved.build_secrets.clone());
                                    app.create_env_file = Some(saved.create_env_file);
                                },
                                cx,
                            )
                        });
                        this.saved = Some(values);
                        application_query::refetch(&this.query, cx);
                    }
                    Err(_) => {
                        sonner::error("Error adding environment", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn cancel(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if let Some(app) = self.query.read(cx).data().cloned() {
            self.apply(Values::from_app(&app), window, cx);
        }
    }
}

impl Render for ShowEnvironment {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let can_write = session::session(cx).read(cx).permissions.can("envVars", "write");
        let dockerfile = self.query.read(cx).data().is_some_and(Application::is_dockerfile);
        let has_changes = self.has_changes(cx);

        let env = self.env.update(cx, |s, cx| {
            s.render_with(
                "Environment Settings",
                secrets::unsaved("You can add environment variables to your resource.", has_changes),
                cx,
            )
        });
        let build = dockerfile.then(|| {
            let args = self.build_args.update(cx, |s, cx| {
                s.render_with(
                    "Build-time Arguments",
                    secrets::docs_description(
                        "Arguments are available only at build-time. See documentation",
                        "https://docs.docker.com/build/building/variables/",
                    ),
                    cx,
                )
            });
            let secrets_el = self.build_secrets.update(cx, |s, cx| {
                s.render_with(
                    "Build-time Secrets",
                    secrets::docs_description(
                        "Secrets are specially designed for sensitive information and are only available at build-time. See documentation",
                        "https://docs.docker.com/build/building/secrets/",
                    ),
                    cx,
                )
            });
            (args, secrets_el)
        });
        let create_env_file = self.create_env_file;

        card::card()
            .bg(color::background())
            .px_6()
            .pb_6()
            // Ctrl/Cmd+S garda, coma en Dokploy.
            .capture_key_down(cx.listener(|this, e: &KeyDownEvent, _, cx| {
                let k = &e.keystroke;
                if k.key == "s" && (k.modifiers.control || k.modifiers.platform) {
                    cx.stop_propagation();
                    this.submit(cx);
                }
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .w_full()
                    .child(env)
                    .when_some(build, |el, (args, secrets_el)| {
                        el.child(args).child(secrets_el).child(form::switch_row(
                            "create-env-file",
                            "Create Environment File",
                            "When enabled, an .env file will be created in the same directory as your Dockerfile during the build process. Disable this if you don't want to generate an environment file.",
                            create_env_file,
                            !can_write,
                            cx.listener(|this, _, _, cx| {
                                this.create_env_file = !this.create_env_file;
                                cx.notify();
                            }),
                        ))
                    })
                    .when(can_write, |el| {
                        el.child(
                            div()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .when(has_changes, |el| {
                                    el.child(
                                        Button::new("env-cancel")
                                            .variant(Variant::Outline)
                                            .on_click(cx.listener(|this, _, window, cx| this.cancel(window, cx)))
                                            .child("Cancel"),
                                    )
                                })
                                .child(
                                    Button::new("env-save")
                                        .loading(self.pending)
                                        .disabled(!has_changes)
                                        .on_click(cx.listener(|this, _, _, cx| this.submit(cx)))
                                        .child("Save"),
                                ),
                        )
                    }),
            )
    }
}
