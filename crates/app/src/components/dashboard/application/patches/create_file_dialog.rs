//! ≈ `patches/create-file-dialog.tsx`: diálogo "Create file" (nome + contido) dentro
//! dunha carpeta do repo.

use std::rc::Rc;

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Editor, EditorState, InputEvent, InputState};
use gpui_kit::*;

use crate::components::dashboard::application::advanced::form;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};

/// `onCreate(filename, content)`
pub type OnCreate = Rc<dyn Fn(String, String, &mut Window, &mut App)>;

pub struct CreateFileDialog {
    filename: Entity<InputState>,
    content: Entity<EditorState>,
    on_create: OnCreate,
    _subscription: Subscription,
}

/// O botón `FilePlus` (`ghost size=icon h-6 w-6`) que abre o diálogo.
pub fn trigger(id: impl Into<ElementId>, folder_path: String, on_create: OnCreate) -> Button {
    Button::new(id)
        .variant(Variant::Ghost)
        .size(Size::IconXs)
        .size_6()
        .on_click(move |_, window, cx| open(folder_path.clone(), on_create.clone(), window, cx))
        .child(icon(Lucide::FilePlus).size_3())
}

pub fn open(folder_path: String, on_create: OnCreate, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| CreateFileDialog::new(on_create, window, cx));
    let desc = if folder_path.is_empty() {
        "New file in root".to_string()
    } else {
        format!("New file in {folder_path}/")
    };
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(672.))
            .title(form::dialog_title("Create file", Some(desc.clone().into())))
            .child(view.clone())
    });
}

impl CreateFileDialog {
    fn new(on_create: OnCreate, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let filename = form::input_state("e.g. .env.example", window, cx);
        // O botón "Create" depende de que haxa nome.
        let subscription = cx.subscribe(&filename, |_, _, _: &InputEvent, cx| cx.notify());
        Self {
            filename,
            content: cx.new(|cx| EditorState::new(window, cx).line_number(true).soft_wrap(true)),
            on_create,
            _subscription: subscription,
        }
    }

    /// `handleCreate`
    fn create(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let filename = form::value(&self.filename, cx).trim().to_string();
        if filename.is_empty() {
            return;
        }
        let content = self.content.read(cx).value().to_string();
        (self.on_create)(filename, content, window, cx);
        window.close_dialog(cx);
    }
}

impl Render for CreateFileDialog {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let empty = form::value(&self.filename, cx).trim().is_empty();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .py_4()
                    .child(form::item(
                        Some(form::label("Filename").into_any_element()),
                        form::input(&self.filename),
                        None,
                        None,
                    ))
                    .child(form::item(
                        Some(form::label("Content").into_any_element()),
                        div()
                            .h(px(200.))
                            .rounded(radius::md())
                            .border_1()
                            .border_color(color::border())
                            .child(Editor::new(&self.content).h_full()),
                        None,
                        None,
                    )),
            )
            .child(
                form::footer()
                    .child(
                        Button::new("create-file-cancel")
                            .variant(Variant::Outline)
                            .on_click(|_, window, cx| window.close_dialog(cx))
                            .child("Cancel"),
                    )
                    .child(
                        Button::new("create-file-submit")
                            .disabled(empty)
                            .on_click(cx.listener(|this, _, window, cx| this.create(window, cx)))
                            .child("Create"),
                    ),
            )
    }
}
