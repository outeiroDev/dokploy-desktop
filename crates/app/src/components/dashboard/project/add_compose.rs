//! ≈ `components/dashboard/project/add-compose.tsx`: diálogo "Create Compose".

use dokploy_api::routers::compose::{self, CreateCompose};
use dokploy_api::schema::ServerOption;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Input, InputEvent, InputState, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::project::server_choice::{self, HasServerChoice, ServerChoice};
use crate::components::dashboard::projects::handle_project::OnSaved;
use crate::components::dashboard::shared::form_select::{FormSelect, SelectOption};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::{dialog, form, sonner};
use crate::utils::{api, schema, slug};

pub struct AddCompose {
    environment_id: String,
    slug: String,
    name: Entity<InputState>,
    app_name: Entity<InputState>,
    description: Entity<TextareaState>,
    server: Entity<FormSelect>,
    compose_type: Entity<FormSelect>,
    has_servers: bool,
    show_local: bool,
    errors: Vec<(&'static str, SharedString)>,
    error: Option<SharedString>,
    pending: bool,
    on_created: OnSaved,
    _subs: Vec<Subscription>,
}

/// Abre o diálogo (`DialogContent className="sm:max-w-xl"`).
pub fn open(environment_id: String, project_name: String, on_created: OnSaved, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| AddCompose::new(environment_id, &project_name, on_created, window, cx));
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(576.))
            .title(dialog::header("Create Compose", Some("Assign a name and description to your compose".into())))
            .child(view.clone())
    });
}

impl HasServerChoice for AddCompose {
    fn set_servers(&mut self, servers: Vec<ServerOption>, show_local: bool, cx: &mut Context<Self>) {
        self.has_servers = !servers.is_empty();
        self.show_local = show_local;
        cx.notify();
    }
}

impl AddCompose {
    fn new(environment_id: String, project_name: &str, on_created: OnSaved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let slug = slug::slugify(project_name);
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Frontend"));
        let app_name = cx.new(|cx| InputState::new(window, cx).placeholder("my-app").default_value(format!("{slug}-")));
        let description = cx.new(|cx| TextareaState::new(window, cx).placeholder("Description of your service...").rows(3));
        let server = ServerChoice::load(true, window, cx);
        let compose_type = cx.new(|_| {
            FormSelect::new("Select a compose type").with_options(
                vec![
                    SelectOption::new("docker-compose", "Docker Compose"),
                    SelectOption::new("stack", "Stack"),
                ],
                "docker-compose",
            )
        });
        // Ao escribir o nome, `appName = <slug do proxecto>-<slug do nome>`.
        let subs = vec![cx.subscribe_in(&name, window, |this: &mut Self, input, e: &InputEvent, window, cx| {
            if matches!(e, InputEvent::Change) {
                let value = format!("{}-{}", this.slug, slug::slugify(&input.read(cx).value()));
                this.app_name.update(cx, |s, cx| s.set_value(value, window, cx));
            }
        })];
        Self {
            environment_id,
            slug,
            name,
            app_name,
            description,
            server,
            compose_type,
            has_servers: false,
            show_local: true,
            errors: Vec::new(),
            error: None,
            pending: false,
            on_created,
            _subs: subs,
        }
    }

    fn error_for(&self, key: &str) -> Option<SharedString> {
        self.errors.iter().find(|(k, _)| *k == key).map(|(_, e)| e.clone())
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let name = self.name.read(cx).value().to_string();
        let app_name = self.app_name.read(cx).value().to_string();
        self.errors.clear();
        if name.is_empty() {
            self.errors.push(("name", "Name is required".into()));
        }
        if let Err(e) = schema::validate_app_name(&app_name) {
            self.errors.push(("appName", e.into()));
        }
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }
        let input = CreateCompose {
            name,
            description: Some(self.description.read(cx).value().to_string()),
            environment_id: self.environment_id.clone(),
            compose_type: self.compose_type.read(cx).value().to_string(),
            app_name,
            server_id: server_choice::server_id(&self.server, cx),
        };
        self.pending = true;
        self.error = None;
        cx.notify();
        let request = api::call(cx, move |c| async move { compose::create(&c, &input).await.map(drop) });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Compose Created", None, cx);
                        window.close_dialog(cx);
                        (this.on_created)(window, cx);
                    }
                    Err(err) => {
                        this.error = Some(format!("{err:#}").into());
                        sonner::error("Error creating the compose", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for AddCompose {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let server_label = format!("Select a Server {}", if self.show_local { "(Optional)" } else { "" });
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(form::field(form::label("Name"), Input::new(&self.name).h_10(), None, self.error_for("name")))
            .when(self.has_servers, |el| {
                el.child(form::field(
                    form::label_with_help(
                        "server-help",
                        server_label,
                        "If no server is selected, the application will be deployed on the server where the user is logged in.",
                    ),
                    self.server.clone(),
                    None,
                    None,
                ))
            })
            .child(form::field(form::label("App Name"), Input::new(&self.app_name).h_10(), None, self.error_for("appName")))
            .child(form::field(form::label("Compose Type"), self.compose_type.clone(), None, None))
            .child(form::field(
                form::label("Description"),
                Textarea::new(&self.description).min_h(px(80.)),
                None,
                None,
            ))
            .child(
                div().flex().justify_end().child(
                    Button::new("create-compose")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child("Create"),
                ),
            )
    }
}
