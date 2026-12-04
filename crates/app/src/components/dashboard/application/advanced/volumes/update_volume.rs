//! ≈ `advanced/volumes/update-volume.tsx`: diálogo "Update" dun mount. Nos file mounts
//! le o contido actual do disco e mándao como `expectedContent`.

use dokploy_api::routers::mounts;
use dokploy_api::schema::ServiceKind;
use dokploy_api::schema::mount::UpdateMount;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::Editor;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::add_volumes::MountFields;
use crate::components::dashboard::application::advanced::form::{self, error_message};
use crate::components::dashboard::application::advanced::{ServiceData, reload};
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::Button;
use crate::components::ui::sonner;
use crate::utils::api;

pub struct UpdateVolume {
    service: Entity<ServiceData>,
    mount_id: String,
    mount_type: String,
    fields: MountFields,
    /// `mounts.readFileContent`: `None` mentres le; `Some(None)` = non existe no disco.
    disk_content: Option<Option<String>>,
    reading_disk: bool,
    errors: Vec<(&'static str, &'static str)>,
    api_error: Option<SharedString>,
    pending: bool,
}

pub fn open(service: Entity<ServiceData>, mount_id: String, mount_type: String, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| UpdateVolume::new(service, mount_id, mount_type, window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .w(px(768.))
            .title(form::dialog_title("Update", Some("Update the mount".into())))
            .child(
                div()
                    .id("update-volume-scroll")
                    .max_h(window.viewport_size().height * 0.75)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    });
}

impl UpdateVolume {
    fn new(
        service: Entity<ServiceData>,
        mount_id: String,
        mount_type: String,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let fields = MountFields::new(window, cx);
        let compose = service.read(cx).kind == ServiceKind::Compose;
        let is_file = mount_type == "file";
        let id = mount_id.clone();
        let one = api::call(cx, move |c| async move { mounts::one(&c, &id).await });
        let id = mount_id.clone();
        let disk = is_file.then(|| api::call(cx, move |c| async move { mounts::read_file_content(&c, &id).await }));
        cx.spawn_in(window, async move |this, cx| {
            let Ok(mount) = one.await else { return };
            let disk = match disk {
                Some(request) => Some(request.await.ok().flatten()),
                None => None,
            };
            this.update_in(cx, |this, window, cx| {
                let f = &this.fields;
                form::set(&f.host_path, mount.host_path.clone().unwrap_or_default(), window, cx);
                form::set(&f.volume_name, mount.volume_name.clone().unwrap_or_default(), window, cx);
                form::set(&f.file_path, mount.file_path.clone().unwrap_or_default(), window, cx);
                let mount_path = if is_file && compose { "/".to_string() } else { mount.mount_path.clone() };
                form::set(&f.mount_path, mount_path, window, cx);
                if is_file {
                    // `diskContent ?? (data.content || "")`
                    let content = disk.clone().flatten().or(mount.content.clone()).unwrap_or_default();
                    f.content.update(cx, |e, cx| e.set_value(content, window, cx));
                    this.disk_content = disk;
                    this.reading_disk = false;
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        Self {
            service,
            mount_id,
            mount_type,
            fields,
            disk_content: None,
            reading_disk: is_file,
            errors: Vec::new(),
            api_error: None,
            pending: false,
        }
    }

    fn error(&self, key: &str) -> Option<SharedString> {
        self.errors.iter().find(|(k, _)| *k == key).map(|(_, e)| SharedString::from(*e))
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.errors = self.fields.validate(&self.mount_type, cx);
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }
        let f = &self.fields;
        let t = self.mount_type.clone();
        let input = UpdateMount {
            mount_id: self.mount_id.clone(),
            r#type: t.clone(),
            host_path: (t == "bind").then(|| form::value(&f.host_path, cx)),
            volume_name: (t == "volume").then(|| form::value(&f.volume_name, cx)),
            content: (t == "file").then(|| f.content.read(cx).value().to_string()),
            file_path: (t == "file").then(|| form::value(&f.file_path, cx)),
            mount_path: form::value(&f.mount_path, cx),
            expected_content: if t == "file" { self.disk_content.clone() } else { None },
        };
        self.pending = true;
        self.api_error = None;
        cx.notify();
        let request = api::call(cx, move |c| async move { mounts::update(&c, &input).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success("Mount Update", None, cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        this.api_error = Some(error_message(&err).into());
                        let msg = match this.mount_type.as_str() {
                            "bind" => "Error updating the Bind mount",
                            "volume" => "Error updating the Volume mount",
                            _ => "Error updating the File mount",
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
}

impl Render for UpdateVolume {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let compose = self.service.read(cx).kind == ServiceKind::Compose;
        let t = self.mount_type.as_str();
        let label = |text: &'static str| Some(form::label(text).into_any_element());
        let f = &self.fields;
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.api_error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .when(t == "file", |el| {
                el.child(alert_block(
                    AlertType::Warning,
                    "Updating the mount will recreate the file or directory.",
                ))
            })
            .when(t == "bind", |el| {
                el.child(form::item(label("Host Path"), form::input(&f.host_path), None, self.error("hostPath")))
            })
            .when(t == "volume", |el| {
                el.child(form::item(label("Volume Name"), form::input(&f.volume_name), None, self.error("volumeName")))
            })
            .when(t == "file", |el| {
                el.child(form::item(
                    label("Content"),
                    div()
                        .h_96()
                        .w_full()
                        .font_family("monospace")
                        .child(Editor::new(&f.content).h_full().disabled(self.reading_disk)),
                    None,
                    None,
                ))
                .child(form::item(
                    label("File Path"),
                    form::input(&f.file_path).disabled(true),
                    None,
                    self.error("filePath"),
                ))
            })
            .when(!compose, |el| {
                el.child(form::item(
                    label("Mount Path (In the container)"),
                    form::input(&f.mount_path).disabled(self.reading_disk),
                    None,
                    self.error("mountPath"),
                ))
            })
            .child(
                div().flex().justify_end().child(
                    Button::new("update-volume")
                        .loading(self.pending || self.reading_disk)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child("Update"),
                ),
            )
    }
}
