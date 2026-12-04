//! ≈ `advanced/volumes/add-volumes.tsx`: diálogo "Volumes / Mounts" para crear un
//! bind, un volume ou un file mount (compose só admite file).

use dokploy_api::routers::mounts;
use dokploy_api::schema::ServiceKind;
use dokploy_api::schema::mount::CreateMount;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Editor, EditorState, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::advanced::form;
use crate::components::dashboard::application::advanced::{ServiceData, reload};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::api;

/// `^[a-zA-Z0-9][a-zA-Z0-9_.-]*$`
pub fn valid_volume_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

pub const VOLUME_NAME_ERROR: &str =
    "Invalid volume name. Use letters, numbers, '._-' and start with a letter/number.";

pub const CONTENT_PLACEHOLDER: &str = "NODE_ENV=production\nPORT=3000\n";

/// Os campos do formulario de mount (compartidos con `UpdateVolume`).
pub struct MountFields {
    pub host_path: Entity<InputState>,
    pub volume_name: Entity<InputState>,
    pub content: Entity<EditorState>,
    pub file_path: Entity<InputState>,
    pub mount_path: Entity<InputState>,
}

impl MountFields {
    pub fn new(window: &mut Window, cx: &mut App) -> Self {
        Self {
            host_path: form::input_state("Host Path", window, cx),
            volume_name: form::input_state("Volume Name", window, cx),
            content: cx.new(|cx| {
                EditorState::new(window, cx)
                    .language("properties")
                    .line_number(true)
                    .placeholder(CONTENT_PLACEHOLDER)
            }),
            file_path: form::input_state("Name of the file", window, cx),
            mount_path: form::input_state("Mount Path", window, cx),
        }
    }

    /// Validación do esquema `discriminatedUnion("type")`: (campo, erro).
    pub fn validate(&self, mount_type: &str, cx: &App) -> Vec<(&'static str, &'static str)> {
        let mut errors = Vec::new();
        if form::value(&self.mount_path, cx).is_empty() {
            errors.push(("mountPath", "Mount path required"));
        }
        match mount_type {
            "bind" if form::value(&self.host_path, cx).is_empty() => errors.push(("hostPath", "Host path required")),
            "volume" => {
                let name = form::value(&self.volume_name, cx);
                if name.is_empty() {
                    errors.push(("volumeName", "Volume name required"));
                } else if !valid_volume_name(&name) {
                    errors.push(("volumeName", VOLUME_NAME_ERROR));
                }
            }
            "file" if form::value(&self.file_path, cx).is_empty() => errors.push(("filePath", "File path required")),
            _ => {}
        }
        errors
    }
}

pub struct AddVolumes {
    service: Entity<ServiceData>,
    mount_type: &'static str,
    fields: MountFields,
    errors: Vec<(&'static str, &'static str)>,
    pending: bool,
}

/// Botón "Add Volume" que abre o diálogo.
pub fn trigger(id: &'static str, service: Entity<ServiceData>) -> Button {
    Button::new(id)
        .on_click(move |_, window, cx| open(service.clone(), window, cx))
        .child("Add Volume")
}

pub fn open(service: Entity<ServiceData>, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| AddVolumes::new(service, window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        dialog.w(px(768.)).title(form::dialog_title("Volumes / Mounts", None)).child(
            div()
                .id("add-volume-scroll")
                .max_h(window.viewport_size().height * 0.75)
                .overflow_y_scroll()
                .child(view.clone()),
        )
    });
}

impl AddVolumes {
    fn new(service: Entity<ServiceData>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let compose = service.read(cx).kind == ServiceKind::Compose;
        let fields = MountFields::new(window, cx);
        if compose {
            form::set(&fields.mount_path, "/", window, cx);
        }
        Self {
            service,
            mount_type: if compose { "file" } else { "bind" },
            fields,
            errors: Vec::new(),
            pending: false,
        }
    }

    fn error(&self, key: &str) -> Option<SharedString> {
        self.errors.iter().find(|(k, _)| *k == key).map(|(_, e)| SharedString::from(*e))
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.errors = self.fields.validate(self.mount_type, cx);
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }
        let (kind, id) = {
            let s = self.service.read(cx);
            (s.kind, s.id.clone())
        };
        let f = &self.fields;
        let mount_type = self.mount_type;
        let input = CreateMount {
            service_id: id,
            service_type: kind.router().into(),
            r#type: mount_type.into(),
            host_path: (mount_type == "bind").then(|| form::value(&f.host_path, cx)),
            volume_name: (mount_type == "volume").then(|| form::value(&f.volume_name, cx)),
            content: (mount_type == "file").then(|| f.content.read(cx).value().to_string()),
            file_path: (mount_type == "file").then(|| form::value(&f.file_path, cx)),
            mount_path: form::value(&f.mount_path, cx),
        };
        self.pending = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { mounts::create(&c, &input).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Mount Created", None, cx);
                        window.close_dialog(cx);
                    }
                    Err(_) => {
                        let msg = match mount_type {
                            "bind" => "Error creating the Bind mount",
                            "volume" => "Error creating the Volume mount",
                            _ => "Error creating the File mount",
                        };
                        sonner::error(msg, cx);
                    }
                }
                reload(&this.service, cx);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `RadioGroupItem` + `Label` con aspecto de tarxeta.
    fn type_option(&self, value: &'static str, label: &'static str, cx: &Context<Self>) -> Stateful<Div> {
        let checked = self.mount_type == value;
        div()
            .id(value)
            .flex_1()
            .flex()
            .flex_col()
            .items_center()
            .justify_between()
            .p_4()
            .rounded(radius::md())
            .border_2()
            .border_color(if checked { color::primary() } else { color::muted() })
            .bg(color::card())
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .cursor_pointer()
            .hover(|s| s.bg(color::secondary()))
            .on_click(cx.listener(move |this, _, _, cx| {
                this.mount_type = value;
                this.errors.clear();
                cx.notify();
            }))
            .child(label)
    }
}

impl Render for AddVolumes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let compose = self.service.read(cx).kind == ServiceKind::Compose;
        let mount_type = self.mount_type;
        let label = |t: &'static str| Some(form::label(t).into_any_element());
        let f = &self.fields;
        div()
            .flex()
            .flex_col()
            .gap_8()
            .w_full()
            .when(mount_type == "bind", |el| {
                el.child(alert_block(
                    AlertType::Info,
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .child("Make sure the host path is a valid path and exists in the host machine.")
                        .child(
                            div().text_sm().text_color(color::muted_foreground()).child(form::rich(&[
                                ("Cluster Warning:", true),
                                (
                                    " If you're using cluster features, bind mounts may cause deployment failures since the path must exist on all worker/manager nodes. Consider using external tools to distribute the folder across nodes or use named volumes instead.",
                                    false,
                                ),
                            ])),
                        ),
                ))
            })
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_3()
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::MEDIUM)
                            .text_color(color::muted_foreground())
                            .child("Select the Mount Type"),
                    )
                    .child(
                        div()
                            .flex()
                            .gap_4()
                            .w_full()
                            .when(!compose, |el| {
                                el.child(self.type_option("bind", "Bind Mount", cx))
                                    .child(self.type_option("volume", "Volume Mount", cx))
                            })
                            .child(self.type_option("file", "File Mount", cx)),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Fill the next fields."))
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_2()
                            .when(mount_type == "bind", |el| {
                                el.child(form::item(label("Host Path"), form::input(&f.host_path), None, self.error("hostPath")))
                            })
                            .when(mount_type == "volume", |el| {
                                el.child(form::item(
                                    label("Volume Name"),
                                    form::input(&f.volume_name),
                                    None,
                                    self.error("volumeName"),
                                ))
                            })
                            .when(mount_type == "file", |el| {
                                el.child(form::item(
                                    label("Content"),
                                    div().h_96().font_family("monospace").child(Editor::new(&f.content).h_full()),
                                    None,
                                    None,
                                ))
                                .child(form::item(label("File Path"), form::input(&f.file_path), None, self.error("filePath")))
                            })
                            .when(!compose, |el| {
                                el.child(form::item(
                                    label("Mount Path (In the container)"),
                                    form::input(&f.mount_path),
                                    None,
                                    self.error("mountPath"),
                                ))
                            }),
                    ),
            )
            .child(
                div().flex().justify_end().child(
                    Button::new("create-volume")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child("Create"),
                ),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::valid_volume_name;

    #[test]
    fn volume_names() {
        assert!(valid_volume_name("data"));
        assert!(valid_volume_name("my_app-data.1"));
        assert!(!valid_volume_name("_data"));
        assert!(!valid_volume_name("my data"));
        assert!(!valid_volume_name(""));
    }
}
