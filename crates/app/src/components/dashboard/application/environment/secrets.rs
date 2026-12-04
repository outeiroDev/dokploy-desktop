//! ≈ `components/ui/secrets.tsx` (primitiva local desta feature): cabeceira con título,
//! descrición e o botón do ollo, e un editor `properties` de `h-96`.
//!
//! En Dokploy o editor empeza oculto (`WebkitTextSecurity: disc`) e desactivado; aquí
//! móstrase o texto con puntos ata premer o ollo. Pendente: `VaultImportDialog` e o
//! autocompletado de variables.

use gpui_kit::component::input::{Editor, EditorState, InputEvent};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};

pub enum SecretsEvent {
    Change,
}

pub struct Secrets {
    id: SharedString,
    editor: Entity<EditorState>,
    /// `isVisible`: en Dokploy `true` = oculto (o nome é ao revés).
    hidden: bool,
    _sub: Subscription,
}

impl EventEmitter<SecretsEvent> for Secrets {}

impl Secrets {
    pub fn new(id: &str, placeholder: &str, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let placeholder = SharedString::from(placeholder.to_string());
        let editor = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("properties")
                .soft_wrap(true)
                .placeholder(placeholder)
        });
        let sub = cx.subscribe(&editor, |_, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                cx.emit(SecretsEvent::Change);
                cx.notify();
            }
        });
        Self {
            id: SharedString::from(id.to_string()),
            editor,
            hidden: true,
            _sub: sub,
        }
    }

    pub fn value(&self, cx: &App) -> String {
        self.editor.read(cx).value().to_string()
    }

    pub fn set_value(&mut self, value: impl Into<SharedString>, window: &mut Window, cx: &mut Context<Self>) {
        let value: SharedString = value.into();
        self.editor.update(cx, |s, cx| s.set_value(value, window, cx));
        cx.notify();
    }

    /// `CardHeader` (`px-0`) + `CardContent` (`p-0`) co editor.
    pub fn render_with(&self, title: &'static str, description: AnyElement, cx: &mut Context<Self>) -> Div {
        let hidden = self.hidden;
        let masked: String = self
            .value(cx)
            .chars()
            .map(|c| if c == '\n' { '\n' } else { '•' })
            .collect();
        let toggle = Button::new(SharedString::from(format!("{}-toggle", self.id)))
            .variant(if hidden { Variant::Outline } else { Variant::Ghost })
            .size(Size::IconSm)
            .on_click(cx.listener(|this, _, _, cx| {
                this.hidden = !this.hidden;
                cx.notify();
            }))
            .child(icon(if hidden { Lucide::EyeOff } else { Lucide::Eye }).text_color(color::muted_foreground()));

        let body = div()
            .h_96()
            .w_full()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::input())
            .overflow_hidden()
            .font_family("monospace")
            .text_sm();
        let body = if hidden {
            body.child(
                div()
                    .id(SharedString::from(format!("{}-masked", self.id)))
                    .size_full()
                    .p_3()
                    .overflow_y_scroll()
                    .text_color(color::muted_foreground())
                    .whitespace_normal()
                    .children(masked.lines().map(|l| div().min_h_5().child(l.to_string()))),
            )
        } else {
            body.child(Editor::new(&self.editor).h_full())
        };

        div()
            .flex()
            .flex_col()
            .w_full()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .py_6()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .child(div().text_xl().font_weight(FontWeight::MEDIUM).child(title))
                            .child(div().text_sm().text_color(color::muted_foreground()).child(description)),
                    )
                    .child(div().flex().items_center().gap_2().child(toggle)),
            )
            .child(body)
    }
}

/// "See documentation here." para build args e secrets.
pub fn docs_description(text: &'static str, url: &'static str) -> AnyElement {
    div()
        .flex()
        .flex_wrap()
        .gap_1()
        .child(text)
        .child(
            div()
                .id(url)
                .text_color(color::primary())
                .cursor_pointer()
                .on_click(move |_, _, cx| cx.open_url(url))
                .child("here"),
        )
        .child(".")
        .into_any_element()
}

/// "(You have unsaved changes)" en amarelo.
pub fn unsaved(base: &'static str, has_changes: bool) -> AnyElement {
    div()
        .flex()
        .flex_wrap()
        .child(base)
        .when(has_changes, |el| {
            el.child(div().ml_2().text_color(color::yellow_500()).child("(You have unsaved changes)"))
        })
        .into_any_element()
}
