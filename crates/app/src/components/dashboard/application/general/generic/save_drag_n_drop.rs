//! ≈ `components/dashboard/application/general/generic/save-drag-n-drop.tsx`:
//! sobe un `.zip` co código (`application.dropDeployment`, multipart) e desprega.

use std::path::PathBuf;

use dokploy_api::routers::application;
use gpui_kit::component::input::InputState;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::application_query::{self, ApplicationQuery};
use crate::components::dashboard::application::form;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::color;
use crate::utils::api;

pub struct SaveDragNDrop {
    application_id: String,
    query: Entity<ApplicationQuery>,
    build_path: Entity<InputState>,
    zip: Option<(PathBuf, u64)>,
    pending: bool,
    loaded: bool,
    _sub: Subscription,
}

impl SaveDragNDrop {
    pub fn new(application_id: String, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let query = application_query::get(&application_id, cx);
        let sub = cx.observe_in(&query, window, |this, query, window, cx| {
            if !this.loaded
                && let Some(path) = query.read(cx).data().map(|a| a.drop_build_path.clone().unwrap_or_default())
            {
                this.loaded = true;
                form::set_input(&this.build_path, path, window, cx);
            }
        });
        let build_path = form::input_state("Build Path", window, cx);
        let mut loaded = false;
        if let Some(path) = query.read(cx).data().map(|a| a.drop_build_path.clone().unwrap_or_default()) {
            loaded = true;
            form::set_input(&build_path, path, window, cx);
        }
        Self {
            application_id,
            query,
            build_path,
            zip: None,
            pending: false,
            loaded,
            _sub: sub,
        }
    }

    fn set_file(&mut self, path: PathBuf, cx: &mut Context<Self>) {
        if path.extension().and_then(|e| e.to_str()).map(str::to_lowercase).as_deref() != Some("zip") {
            sonner::error("Only .zip files are allowed", cx);
            return;
        }
        let size = std::fs::metadata(&path).map(|m| m.len()).unwrap_or(0);
        self.zip = Some((path, size));
        cx.notify();
    }

    fn submit(&mut self, cx: &mut Context<Self>) {
        let Some((path, _)) = self.zip.clone() else { return };
        if self.pending {
            return;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            sonner::error("Error saving the deployment", cx);
            return;
        };
        self.pending = true;
        cx.notify();
        let id = self.application_id.clone();
        let build_path = form::input_value(&self.build_path, cx);
        let name = path.file_name().and_then(|n| n.to_str()).unwrap_or("app.zip").to_string();
        let request = api::call(cx, move |c| async move {
            application::drop_deployment(&c, &id, Some(&build_path), &name, bytes).await
        });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Deployment saved", None, cx);
                        // `form.formState.isSubmitSuccessful` volve cargar o build path.
                        this.loaded = false;
                        application_query::refetch(&this.query, cx);
                    }
                    Err(_) => {
                        sonner::error("Error saving the deployment", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for SaveDragNDrop {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let weak = cx.entity().downgrade();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(form::text_field("Build Path", &self.build_path, None))
            .child(
                form::item()
                    .child(form::label("Zip file"))
                    .child(form::dropzone("zip-dropzone", "Drop files or click here", px(384.), move |path, _, cx| {
                        weak.update(cx, |this, cx| this.set_file(path, cx)).ok();
                    }))
                    .when_some(self.zip.clone(), |el, (path, size)| {
                        el.child(
                            div()
                                .flex()
                                .items_center()
                                .gap_4()
                                .child(
                                    div().text_sm().text_color(color::muted_foreground()).child(format!(
                                        "{} ({size} bytes)",
                                        path.file_name().and_then(|n| n.to_str()).unwrap_or_default()
                                    )),
                                )
                                .child(
                                    Button::new("remove-zip")
                                        .variant(Variant::Ghost)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.zip = None;
                                            cx.notify();
                                        }))
                                        .child(icon(Lucide::Trash).text_color(color::muted_foreground())),
                                ),
                        )
                    }),
            )
            .child(
                div().flex().justify_end().child(
                    Button::new("drop-deploy")
                        .loading(self.pending)
                        .disabled(self.zip.is_none())
                        .on_click(cx.listener(|this, _, _, cx| this.submit(cx)))
                        .child("Deploy"),
                ),
            )
    }
}
