//! ≈ `components/dashboard/application/environment/show-environment.tsx`: a variante
//! xenérica de "Environment Settings" que usan compose e as bases de datos
//! (`<router>.one` + `<router>.saveEnvironment`). Ctrl/Cmd+S garda.

use dokploy_api::schema::ServiceKind;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::Value;

use crate::components::ui::secrets::{self, Secrets};
use crate::components::dashboard::application::advanced::ServiceData;
use crate::components::dashboard::application::form;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::{card, sonner};
use crate::globals::color;
use crate::utils::{api, session};

/// `<ShowEnvironment id type>` para `compose` e as bases de datos.
pub fn view(kind: ServiceKind, id: String, window: &mut Window, cx: &mut App) -> AnyView {
    cx.new(|cx| ShowEnvironment::new(kind, id, window, cx)).into()
}

pub struct ShowEnvironment {
    kind: ServiceKind,
    id: String,
    /// `api.<tipo>.one.useQuery` (a query compartida coa cabeceira da páxina).
    service: Entity<ServiceData>,
    /// Último `data` aplicado ao formulario.
    data: Option<Value>,
    env: Entity<Secrets>,
    create_env_file: bool,
    pending: bool,
    _subs: Vec<Subscription>,
}

impl ShowEnvironment {
    fn new(kind: ServiceKind, id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let env = cx.new(|cx| Secrets::new("service-env", "NODE_ENV=production\nPORT=3000", window, cx));
        let service = ServiceData::new(kind, id.clone(), cx);
        let mut this = Self {
            kind,
            id,
            data: None,
            _subs: vec![
                cx.observe(&env, |_, _, cx| cx.notify()),
                cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
                cx.observe_in(&service, window, |this, _, window, cx| this.sync(window, cx)),
            ],
            service,
            env,
            create_env_file: true,
            pending: false,
        };
        this.sync(window, cx);
        this
    }

    /// `useEffect(() => form.reset(...), [data])`: aplica o `data` novo da query. Se o
    /// formulario ten cambios sen gardar respecto do `data` anterior non se toca, para que
    /// o refresco periódico da páxina non borre o que se está a escribir.
    fn sync(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(data) = self.service.read(cx).data.clone() else { return };
        if self.data.as_ref() == Some(&data) {
            return;
        }
        let dirty = self.data.is_some() && self.has_changes(cx);
        self.data = Some(data);
        if dirty {
            cx.notify();
        } else {
            self.reset(window, cx);
        }
    }

    fn server_env(&self) -> String {
        self.data
            .as_ref()
            .and_then(|d| d.get("env"))
            .and_then(Value::as_str)
            .unwrap_or_default()
            .to_string()
    }

    fn server_create_env_file(&self) -> bool {
        self.data
            .as_ref()
            .and_then(|d| d.get("createEnvFile"))
            .and_then(Value::as_bool)
            .unwrap_or(true)
    }

    /// `showCreateEnvFileToggle`
    fn show_create_env_file(&self) -> bool {
        let source = self.data.as_ref().and_then(|d| d.get("sourceType")).and_then(Value::as_str);
        self.kind == ServiceKind::Compose && (source != Some("raw") || !self.server_create_env_file())
    }

    fn reset(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let env = self.server_env();
        self.env.update(cx, |s, cx| s.set_value(env, window, cx));
        self.create_env_file = self.server_create_env_file();
        cx.notify();
    }

    fn has_changes(&self, cx: &App) -> bool {
        self.env.read(cx).value(cx) != self.server_env()
            || (self.show_create_env_file() && self.create_env_file != self.server_create_env_file())
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let kind = self.kind;
        let id = self.id.clone();
        let mut input = serde_json::Map::new();
        input.insert("env".into(), self.env.read(cx).value(cx).into());
        if kind == ServiceKind::Compose {
            input.insert("createEnvFile".into(), self.create_env_file.into());
        }
        self.pending = true;
        cx.notify();
        let request = api::call(cx, move |c| async move {
            dokploy_api::routers::save_environment(&c, kind, &id, input).await
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Environments Added", None, cx);
                        // `await refetch()`
                        this.service.update(cx, |s, cx| s.reload(cx));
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
}

impl Render for ShowEnvironment {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let can_write = session::session(cx).read(cx).permissions.can("envVars", "write");
        let has_changes = self.has_changes(cx);
        let show_toggle = self.show_create_env_file();
        let editor = self.env.update(cx, |s, cx| {
            s.render_with(
                "Environment Settings",
                secrets::unsaved("You can add environment variables to your resource.", has_changes),
                cx,
            )
        });
        card::card()
            .bg(color::background())
            .px_6()
            .pb_6()
            .capture_key_down(cx.listener(|this, e: &KeyDownEvent, window, cx| {
                let k = &e.keystroke;
                if k.key == "s" && (k.modifiers.control || k.modifiers.platform) {
                    cx.stop_propagation();
                    this.submit(window, cx);
                }
            }))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(editor)
                    .when(show_toggle, |el| {
                        el.child(form::switch_row(
                            "service-create-env-file",
                            "Create Environment File",
                            "When enabled, an .env file will be created in the same directory as your compose file on every deploy. Disable this to keep a repository-provided .env; the variables above will then be ignored. Takes effect on the next deploy.",
                            self.create_env_file,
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
                                        Button::new("service-env-cancel")
                                            .variant(Variant::Outline)
                                            .on_click(cx.listener(|this, _, window, cx| this.reset(window, cx)))
                                            .child("Cancel"),
                                    )
                                })
                                .child(
                                    Button::new("service-env-save")
                                        .loading(self.pending)
                                        .disabled(!has_changes)
                                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                                        .child("Save"),
                                ),
                        )
                    }),
            )
    }
}
