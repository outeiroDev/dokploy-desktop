//! ≈ `patches/edit-patch-dialog.tsx`: diálogo "Edit Patch" co contido do patch.

use dokploy_api::routers::patch;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::*;
use serde_json::json;

use super::show_patches::Target;
use crate::components::dashboard::shared::layout;
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::dialog;
use crate::components::ui::icon::spinner;
use crate::globals::{color, radius};
use crate::utils::api::OnError;
use crate::utils::{Callback, api};

pub struct EditPatchDialog {
    patch_id: String,
    /// `patch.filePath` (`None` mentres carga).
    file_path: Option<String>,
    editor: Entity<EditorState>,
    pending: bool,
    on_success: Callback,
}

/// Abre o diálogo. `on_success` = `utils.patch.byEntityId.invalidate` do pai.
pub fn open(patch_id: String, _target: Target, on_success: Callback, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| EditPatchDialog::new(patch_id, on_success, window, cx));
    window.open_dialog(cx, move |dialog, _, cx| {
        let desc = match &view.read(cx).file_path {
            Some(path) => format!("Editing: {path}"),
            None => "Loading patch...".into(),
        };
        dialog
            .w(px(896.))
            .title(dialog::header("Edit Patch", Some(desc.into())))
            .child(view.clone())
    });
}

impl EditPatchDialog {
    fn new(patch_id: String, on_success: Callback, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let editor = cx.new(|cx| EditorState::new(window, cx).line_number(true).soft_wrap(true));
        let id = patch_id.clone();
        let request = api::call(cx, move |c| async move { patch::one(&c, &id).await });
        cx.spawn_in(window, async move |this, cx| {
            if let Ok(p) = request.await {
                this.update_in(cx, |this, window, cx| {
                    this.editor.update(cx, |e, cx| e.set_value(p.content.clone(), window, cx));
                    this.file_path = Some(p.file_path);
                    cx.notify();
                    // O título do diálogo depende do `filePath`.
                    window.refresh();
                })
                .ok();
            }
        })
        .detach();
        Self {
            patch_id,
            file_path: None,
            editor,
            pending: false,
            on_success,
        }
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let (id, content) = (self.patch_id.clone(), self.editor.read(cx).value().to_string());
        self.pending = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { patch::update(&c, &id, json!({ "content": content })).await });
        api::mutate(request, "Patch saved", OnError::Message, window, cx, |this, ok, window, cx| {
            this.pending = false;
            if ok {
                (this.on_success)(window, cx);
            }
        });
    }
}

impl Render for EditPatchDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let body = if self.file_path.is_none() {
            div()
                .flex()
                .flex_1()
                .items_center()
                .justify_center()
                .py_12()
                .text_color(color::muted_foreground())
                .child(spinner(px(24.)))
        } else {
            div()
                .h(px(400.))
                .w_full()
                .rounded(radius::md())
                .font_family("monospace")
                .child(Editor::new(&self.editor).h_full())
        };
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(body)
            .child(
                layout::footer()
                    .child(
                        Button::new("edit-patch-cancel")
                            .variant(Variant::Outline)
                            .on_click(|_, window, cx| window.close_dialog(cx))
                            .child("Cancel"),
                    )
                    .child(
                        Button::new("edit-patch-save")
                            .loading(self.pending)
                            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
                            .child("Save"),
                    ),
            )
    }
}
