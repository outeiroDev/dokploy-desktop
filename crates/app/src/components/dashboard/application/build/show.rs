//! ≈ `components/dashboard/application/build/show.tsx`: tarxeta "Build Type"
//! (Dockerfile, Railpack, Nixpacks, Heroku, Paketo, Static) e os seus campos.

use dokploy_api::routers::application;
use dokploy_api::schema::application::Application;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::json;

use crate::components::dashboard::application::application_query::{self, ApplicationQuery};
use crate::components::dashboard::application::form;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::Lucide;
use crate::components::ui::select::{Select, SelectEvent};
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::utils::api;

/// `buildTypeDisplayMap` (na orde en que se pintan).
const BUILD_TYPES: [(&str, &str); 6] = [
    ("dockerfile", "Dockerfile"),
    ("railpack", "Railpack"),
    ("nixpacks", "Nixpacks"),
    ("heroku_buildpacks", "Heroku Buildpacks"),
    ("paketo_buildpacks", "Paketo Buildpacks"),
    ("static", "Static"),
];

const DEFAULT_RAILPACK: &str = "0.15.4";

/// `RAILPACK_VERSIONS`
pub const RAILPACK_VERSIONS: &[&str] = &[
    "0.39.0", "0.38.0", "0.37.1", "0.37.0", "0.36.4", "0.36.3", "0.36.2", "0.36.1", "0.36.0", "0.35.0", "0.34.0",
    "0.33.0", "0.32.0", "0.31.2", "0.31.1", "0.31.0", "0.30.1", "0.30.0", "0.29.0", "0.28.0", "0.27.2", "0.27.1",
    "0.27.0", "0.26.1", "0.26.0", "0.25.0", "0.24.0", "0.23.0", "0.22.2", "0.22.1", "0.22.0", "0.21.0", "0.20.0",
    "0.19.0", "0.18.0", "0.17.2", "0.17.1", "0.17.0", "0.16.0", "0.15.4", "0.15.3", "0.15.2", "0.15.1", "0.15.0",
    "0.14.0", "0.13.0", "0.12.0", "0.11.0", "0.10.0", "0.9.2", "0.9.1", "0.9.0", "0.8.0", "0.7.2", "0.7.1", "0.7.0",
    "0.6.1", "0.6.0", "0.5.1", "0.5.0", "0.4.0", "0.3.0", "0.2.3", "0.2.2", "0.2.1", "0.2.0", "0.1.2",
];

fn railpack_options() -> Vec<(String, String)> {
    let mut options = vec![("manual".to_string(), "✏️ Manual (Custom Version)".to_string())];
    options.extend(RAILPACK_VERSIONS.iter().map(|v| {
        let label = if *v == DEFAULT_RAILPACK { format!("v{v} · Latest") } else { format!("v{v}") };
        (v.to_string(), label)
    }));
    options
}

pub struct ShowBuildChooseForm {
    application_id: String,
    query: Entity<ApplicationQuery>,
    build_type: &'static str,
    dockerfile: Entity<InputState>,
    docker_context_path: Entity<InputState>,
    docker_build_stage: Entity<InputState>,
    heroku_version: Entity<InputState>,
    publish_directory: Entity<InputState>,
    is_static_spa: bool,
    railpack: Entity<Select>,
    railpack_manual: Entity<InputState>,
    manual_railpack: bool,
    pending: bool,
    /// Campos de build xa aplicados: o formulario só se resetea se cambian no servidor
    /// (react-query mantén a mesma referencia se os datos son iguais).
    last_key: String,
    _subs: Vec<Subscription>,
}

impl ShowBuildChooseForm {
    pub fn new(application_id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = application_query::get(&application_id, cx);
        let railpack = cx.new(|_| Select::new(DEFAULT_RAILPACK, 960.).placeholder("Select Railpack version").options(railpack_options()));
        let publish_directory = form::input_state("Publish Directory", window, cx);
        let subs = vec![
            // `useEffect(() => form.reset(...), [data])`: só cando chegan datos novos.
            cx.observe_in(&query, window, |this, query, window, cx| {
                if let Some(app) = query.read(cx).data().cloned()
                    && build_key(&app) != this.last_key
                    && !this.pending
                {
                    this.reset(&app, window, cx);
                }
            }),
            cx.subscribe_in(&railpack, window, |this, select, _: &SelectEvent, window, cx| {
                if select.read(cx).value().as_ref() == "manual" {
                    this.manual_railpack = true;
                    form::set_input(&this.railpack_manual, "", window, cx);
                }
                cx.notify();
            }),
            cx.observe(&publish_directory, |_, _, cx| cx.notify()),
        ];
        let mut this = Self {
            application_id,
            query: query.clone(),
            build_type: "nixpacks",
            dockerfile: form::input_state("E.g. Dockerfile", window, cx),
            docker_context_path: form::input_state("E.g. .", window, cx),
            docker_build_stage: form::input_state("E.g. production", window, cx),
            heroku_version: form::input_state("Heroku Version (Default: 24)", window, cx),
            publish_directory,
            is_static_spa: false,
            railpack,
            railpack_manual: form::input_state("Enter custom version (e.g., 0.15.4)", window, cx),
            manual_railpack: false,
            pending: false,
            last_key: String::new(),
            _subs: subs,
        };
        if let Some(app) = query.read(cx).data().cloned() {
            this.reset(&app, window, cx);
        }
        this
    }

    /// `resetData(data)`
    fn reset(&mut self, app: &Application, window: &mut Window, cx: &mut Context<Self>) {
        self.last_key = build_key(app);
        let current = app.build_type.as_deref().unwrap_or("nixpacks");
        self.build_type = BUILD_TYPES.iter().find(|(v, _)| *v == current).map_or("nixpacks", |(v, _)| *v);
        let text = |v: &Option<String>| v.clone().unwrap_or_default();
        form::set_input(&self.dockerfile, text(&app.dockerfile), window, cx);
        form::set_input(&self.docker_context_path, text(&app.docker_context_path), window, cx);
        form::set_input(&self.docker_build_stage, text(&app.docker_build_stage), window, cx);
        form::set_input(&self.heroku_version, text(&app.heroku_version), window, cx);
        form::set_input(&self.publish_directory, text(&app.publish_directory), window, cx);
        self.is_static_spa = app.is_static_spa.unwrap_or(false);
        let version = app.railpack_version.clone().unwrap_or_else(|| DEFAULT_RAILPACK.into());
        if !RAILPACK_VERSIONS.contains(&version.as_str()) {
            self.manual_railpack = true;
            form::set_input(&self.railpack_manual, version.clone(), window, cx);
        }
        self.railpack.update(cx, |s, cx| {
            *s = Select::new(version, 960.).placeholder("Select Railpack version").options(railpack_options());
            cx.notify();
        });
        cx.notify();
    }

    fn railpack_version(&self, cx: &App) -> String {
        if self.manual_railpack {
            form::input_value(&self.railpack_manual, cx)
        } else {
            self.railpack.read(cx).value().to_string()
        }
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        let bt = self.build_type;
        let value = |state: &Entity<InputState>| state.read(cx).value().to_string();
        let is = |t: &str| bt == t;
        let railpack = self.railpack_version(cx);
        let input = json!({
            "applicationId": self.application_id,
            "buildType": bt,
            "publishDirectory": if is("nixpacks") { Some(value(&self.publish_directory)).filter(|s| !s.is_empty()) } else { None },
            "dockerfile": if is("dockerfile") { Some(value(&self.dockerfile)) } else { None },
            "dockerContextPath": if is("dockerfile") { Some(value(&self.docker_context_path)) } else { None },
            "dockerBuildStage": if is("dockerfile") { Some(value(&self.docker_build_stage)) } else { None },
            "herokuVersion": if is("heroku_buildpacks") { Some(value(&self.heroku_version)) } else { None },
            "isStaticSpa": if is("static") || is("nixpacks") { Some(self.is_static_spa) } else { None },
            "railpackVersion": if is("railpack") {
                Some(if railpack.is_empty() { DEFAULT_RAILPACK.to_string() } else { railpack })
            } else {
                None
            },
        });
        self.pending = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { application::save_build_type(&c, &input).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Build type saved", None, cx);
                        application_query::refetch(&this.query, cx);
                    }
                    Err(_) => {
                        sonner::error("Error saving the build type", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

/// Os campos que lle importan a este formulario.
fn build_key(app: &Application) -> String {
    format!(
        "{:?}",
        (
            &app.build_type,
            &app.dockerfile,
            &app.docker_context_path,
            &app.docker_build_stage,
            &app.heroku_version,
            &app.publish_directory,
            &app.is_static_spa,
            &app.railpack_version,
        )
    )
}

/// `<code className="bg-muted px-1.5 py-0.5 rounded text-xs">`
fn code(text: &'static str) -> Div {
    div()
        .bg(color::muted())
        .px_1p5()
        .py_0p5()
        .rounded_sm()
        .text_xs()
        .font_family("monospace")
        .child(text)
}

fn described(label: &'static str, description: impl IntoElement, input: &Entity<InputState>) -> Div {
    form::item()
        .child(
            div()
                .flex()
                .flex_col()
                .gap_0p5()
                .child(form::label(label))
                .child(form::description(description)),
        )
        .child(form::text_input(input))
}

impl Render for ShowBuildChooseForm {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        // "Hide builder section when Docker provider is selected"
        if self.query.read(cx).data().is_some_and(|d| d.source_type() == "docker") {
            return div().into_any_element();
        }
        let bt = self.build_type;
        let publish_directory = !self.publish_directory.read(cx).value().is_empty();
        let radios = BUILD_TYPES.iter().map(|(value, label)| {
            let value: &'static str = value;
            let checked = value == bt;
            div()
                .id(SharedString::from(format!("build-type-{value}")))
                .flex()
                .items_center()
                .gap_3()
                .cursor_pointer()
                .on_click(cx.listener(move |this, _, _, cx| {
                    this.build_type = value;
                    cx.notify();
                }))
                .child(
                    // `RadioGroupItem`: `size-4 rounded-full border border-input`
                    div()
                        .size_4()
                        .flex()
                        .items_center()
                        .justify_center()
                        .rounded_full()
                        .border_1()
                        .border_color(if checked { color::primary() } else { color::input() })
                        .bg(if checked { color::primary() } else { color::alpha(color::input(), 0.3) })
                        .when(checked, |el| {
                            el.child(div().size_2().rounded_full().bg(color::primary_foreground()))
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .text_sm()
                        .child(*label)
                        .when(value == "railpack", |el| {
                            el.child(badge(BadgeVariant::Default, "New").ml_2().px_1())
                        }),
                )
        });

        let spa = |id: &'static str, checked: bool, cx: &mut Context<Self>| {
            div().flex().items_center().gap_x_2().p_2().child(
                Checkbox::new(id)
                    .label("Single Page Application (SPA)")
                    .checked(checked)
                    .on_click(cx.listener(|this, checked: &bool, _, cx| {
                        this.is_static_spa = *checked;
                        cx.notify();
                    })),
            )
        };

        card::card()
            .bg(transparent_black())
            .w_full()
            .child(form::section_header("Build Type", "Select the way of building your code", Lucide::Cog))
            .child(
                card::card_content()
                    .child(alert_block(
                        AlertType::Info,
                        "Builders can consume significant memory and CPU resources (recommended: 4+ GB RAM and 2+ CPU cores). For production environments, please review our Production Guide for best practices and optimization recommendations. Builders are suitable for development and prototyping purposes when you have sufficient resources available.",
                    ))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .p_2()
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_3()
                                    .child(form::label("Build Type"))
                                    .child(div().flex().flex_col().gap_2().children(radios)),
                            )
                            .when(bt == "heroku_buildpacks", |el| {
                                el.child(form::text_field("Heroku Version (Optional)", &self.heroku_version, None))
                            })
                            .when(bt == "dockerfile", |el| {
                                el.child(described(
                                    "Docker File",
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_1()
                                        .child("Path relative to the Build Path. If empty,")
                                        .child(code("Dockerfile"))
                                        .child("is used."),
                                    &self.dockerfile,
                                ))
                                .child(described(
                                    "Docker Context Path",
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .items_center()
                                        .gap_1()
                                        .child("If empty, the Dockerfile's folder is used. Use")
                                        .child(code("."))
                                        .child("for the repository root."),
                                    &self.docker_context_path,
                                ))
                                .child(described(
                                    "Docker Build Stage",
                                    "Allows you to target a specific stage in a Multi-stage Dockerfile. If empty, Docker defaults to build the last defined stage.",
                                    &self.docker_build_stage,
                                ))
                            })
                            .when(bt == "nixpacks", |el| {
                                el.child(described(
                                    "Publish Directory",
                                    "Allows you to serve a single directory via NGINX after the build phase. Useful if the final build assets should be served as a static site.",
                                    &self.publish_directory,
                                ))
                            })
                            .when(bt == "nixpacks" && publish_directory, |el| {
                                el.child(spa("spa-nixpacks", self.is_static_spa, cx))
                            })
                            .when(bt == "static", |el| el.child(spa("spa-static", self.is_static_spa, cx)))
                            .when(bt == "railpack", |el| {
                                el.child(
                                    form::item()
                                        .child(form::label("Railpack Version"))
                                        .when(self.manual_railpack, |el| {
                                            el.child(form::text_input(&self.railpack_manual)).child(
                                                div().child(
                                                    Button::new("railpack-predefined")
                                                        .variant(Variant::Outline)
                                                        .size(Size::Sm)
                                                        .on_click(cx.listener(|this, _, _, cx| {
                                                            this.manual_railpack = false;
                                                            this.railpack.update(cx, |s, cx| {
                                                                *s = Select::new(DEFAULT_RAILPACK, 960.)
                                                                    .placeholder("Select Railpack version")
                                                                    .options(railpack_options());
                                                                cx.notify();
                                                            });
                                                            cx.notify();
                                                        }))
                                                        .child("Use predefined versions"),
                                                ),
                                            )
                                        })
                                        .when(!self.manual_railpack, |el| el.child(self.railpack.clone()))
                                        .child(
                                            div()
                                                .flex()
                                                .flex_wrap()
                                                .gap_1()
                                                .child(form::description(
                                                    "Select a Railpack version or choose manual to enter a custom version.",
                                                ))
                                                .child(
                                                    div()
                                                        .id("railpack-releases")
                                                        .text_sm()
                                                        .text_color(color::primary())
                                                        .underline()
                                                        .cursor_pointer()
                                                        .on_click(|_, _, cx| {
                                                            cx.open_url("https://github.com/railwayapp/railpack/releases")
                                                        })
                                                        .child("View releases"),
                                                ),
                                        ),
                                )
                            })
                            .child(
                                div().flex().justify_end().child(
                                    Button::new("save-build-type")
                                        .loading(self.pending)
                                        .on_click(cx.listener(|this, _, _, cx| this.submit(cx)))
                                        .child("Save"),
                                ),
                            ),
                    ),
            )
            .rounded(radius::xl())
            .into_any_element()
    }
}
