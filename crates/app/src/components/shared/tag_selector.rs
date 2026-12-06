//! ≈ `components/shared/tag-selector.tsx` e `components/shared/tag-filter.tsx`.
//!
//! Os dous son un popover con buscador e unha lista de etiquetas con checkbox;
//! cambia o disparador: `Selector` (campo cos badges, para formularios) ou
//! `Filter` (botón "Tags" co número de seleccionadas). Ao pé, `HandleTag` crea unha
//! etiqueta nova: no `Selector` queda seleccionada (`onCreated`).

use std::rc::Rc;

use dokploy_api::schema::Tag;
use gpui_kit::component::button::{Button as KitButton, ButtonVariants as _};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::popover::Popover;
use gpui_kit::component::Sizable as _;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::settings::tags::handle_tag;
use crate::components::shared::tag_badge::tag_badge;
use crate::components::ui::button::Button;
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Mode {
    Selector,
    Filter,
}

pub struct TagSelect {
    mode: Mode,
    id: SharedString,
    placeholder: SharedString,
    options: Entity<TagOptions>,
    _options: Subscription,
}

impl TagSelect {
    pub fn new(
        mode: Mode,
        id: impl Into<SharedString>,
        tags: Vec<Tag>,
        selected: Vec<String>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let options = cx.new(|cx| TagOptions::new(mode, tags, selected, window, cx));
        Self {
            mode,
            id: id.into(),
            placeholder: "Select tags...".into(),
            _options: cx.observe(&options, |_, _, cx| cx.notify()),
            options,
        }
    }

    pub fn selected(&self, cx: &App) -> Vec<String> {
        self.options.read(cx).selected.clone()
    }

    pub fn set_tags(&mut self, tags: Vec<Tag>, cx: &mut Context<Self>) {
        self.options.update(cx, |o, cx| {
            // Descarta seleccións de etiquetas que xa non existen.
            o.selected.retain(|id| tags.iter().any(|t| &t.tag_id == id));
            o.tags = tags;
            cx.notify();
        });
    }

    pub fn set_selected(&mut self, selected: Vec<String>, cx: &mut Context<Self>) {
        self.options.update(cx, |o, cx| {
            o.selected = selected;
            cx.notify();
        });
    }
}

impl Render for TagSelect {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let options = self.options.read(cx);
        let selected: Vec<&Tag> = options
            .tags
            .iter()
            .filter(|t| options.selected.contains(&t.tag_id))
            .collect();
        let count = options.selected.len();
        let list = self.options.clone();

        let trigger = match self.mode {
            // `<Button variant="outline" size="sm" className="gap-2 [border-primary]">`
            Mode::Filter => KitButton::new(SharedString::from(format!("{}-trigger", self.id)))
                .outline()
                .with_size(gpui_kit::component::Size::Medium)
                .h_9()
                .when(count > 0, |b| b.border_color(color::primary()))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .child(icon(Lucide::Tags))
                        .child("Tags")
                        .when(count > 0, |el| {
                            el.child(
                                div()
                                    .ml_1()
                                    .px_1()
                                    .rounded_full()
                                    .bg(color::secondary())
                                    .text_xs()
                                    .font_weight(FontWeight::MEDIUM)
                                    .child(count.to_string()),
                            )
                        }),
                ),
            // `w-full justify-between min-h-10 h-auto bg-input`
            Mode::Selector => KitButton::new(SharedString::from(format!("{}-trigger", self.id)))
                .outline()
                .w_full()
                .h_auto()
                .min_h_10()
                .bg(color::input())
                .child(
                    div()
                        .flex()
                        .w_full()
                        .items_center()
                        .justify_between()
                        .child(
                            div()
                                .flex()
                                .flex_wrap()
                                .flex_1()
                                .gap_1()
                                .when(selected.is_empty(), |el| {
                                    el.child(
                                        div()
                                            .text_color(color::muted_foreground())
                                            .child(self.placeholder.clone()),
                                    )
                                })
                                .children(selected.iter().map(|t| {
                                    let id = t.tag_id.clone();
                                    let list = list.clone();
                                    tag_badge(t.name.clone(), t.color.as_deref()).pr_1().child(
                                        div()
                                            .id(SharedString::from(format!("remove-{id}")))
                                            .ml_1()
                                            .cursor_pointer()
                                            .hover(|s| s.opacity(0.7))
                                            .on_click(move |_, _, cx| {
                                                cx.stop_propagation();
                                                list.update(cx, |o, cx| o.toggle(&id, cx));
                                            })
                                            .child(icon(Lucide::X).size_3()),
                                    )
                                })),
                        )
                        .child(
                            icon(Lucide::ChevronsUpDown)
                                .ml_2()
                                .text_color(color::alpha(color::foreground(), 0.5)),
                        ),
                ),
        };

        Popover::new(SharedString::from(format!("{}-popover", self.id)))
            .anchor(Anchor::TopLeft)
            .trigger(trigger)
            .content(move |_, _, _| list.clone())
    }
}

/// O contido do popover (`Command`): buscador + lista.
pub struct TagOptions {
    mode: Mode,
    tags: Vec<Tag>,
    selected: Vec<String>,
    search: Entity<InputState>,
    _search: Subscription,
}

impl TagOptions {
    fn new(mode: Mode, tags: Vec<Tag>, selected: Vec<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Search tags..."));
        let sub = cx.subscribe(&search, |_, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                cx.notify();
            }
        });
        Self {
            mode,
            tags,
            selected,
            search,
            _search: sub,
        }
    }

    /// `HandleTag` acaba de crear `tag`: entra na lista (≈ `utils.tag.all.invalidate()`) e,
    /// no `TagSelector`, queda seleccionada (`onCreated`; o `TagFilter` non o pasa).
    fn created(&mut self, tag: Tag, cx: &mut Context<Self>) {
        let id = tag.tag_id.clone();
        if !self.tags.iter().any(|t| t.tag_id == id) {
            self.tags.push(tag);
        }
        if self.mode == Mode::Selector && !self.selected.contains(&id) {
            self.selected.push(id);
        }
        cx.notify();
    }

    fn toggle(&mut self, id: &str, cx: &mut Context<Self>) {
        if let Some(pos) = self.selected.iter().position(|s| s == id) {
            self.selected.remove(pos);
        } else {
            self.selected.push(id.to_string());
        }
        cx.notify();
    }
}

impl Render for TagOptions {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.search.read(cx).value().to_lowercase();
        let visible: Vec<Tag> = self
            .tags
            .iter()
            .filter(|t| t.name.to_lowercase().contains(&query))
            .cloned()
            .collect();
        let empty = if self.tags.is_empty() {
            "No tags created yet."
        } else {
            "No tags found."
        };

        div()
            .flex()
            .flex_col()
            .when(self.mode == Mode::Filter, |el| el.w_64())
            .when(self.mode == Mode::Selector, |el| el.min_w(px(320.)))
            .text_sm()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .border_b_1()
                    .border_color(color::border())
                    .child(div().flex_1().child(Input::new(&self.search).appearance(false)))
                    .when(self.mode == Mode::Filter && !self.selected.is_empty(), |el| {
                        el.child(
                            KitButton::new("clear-tags")
                                .ghost()
                                .small()
                                .label("Clear")
                                .on_click(cx.listener(|this, _, _, cx| {
                                    this.selected.clear();
                                    cx.notify();
                                })),
                        )
                    }),
            )
            .when(visible.is_empty(), |el| {
                el.child(
                    div()
                        .py_6()
                        .text_center()
                        .text_color(color::muted_foreground())
                        .child(empty),
                )
            })
            .child(div().flex().flex_col().p_1().children(visible.into_iter().map(|tag| {
                let checked = self.selected.contains(&tag.tag_id);
                let id = tag.tag_id.clone();
                let id2 = tag.tag_id.clone();
                div()
                    .id(SharedString::from(format!("tag-{}", tag.tag_id)))
                    .flex()
                    .items_center()
                    .gap_2()
                    .px_2()
                    .py_1p5()
                    .rounded(radius::sm())
                    .cursor_pointer()
                    .hover(|s| s.bg(color::secondary()))
                    .on_click(cx.listener(move |this, _, _, cx| this.toggle(&id, cx)))
                    .child(
                        Checkbox::new(SharedString::from(format!("tag-check-{}", tag.tag_id)))
                            .checked(checked)
                            .on_click({
                                let this = cx.entity().downgrade();
                                move |_, _, cx| {
                                    this.update(cx, |this, cx| this.toggle(&id2, cx)).ok();
                                }
                            }),
                    )
                    .child(tag_badge(tag.name.clone(), tag.color.as_deref()))
                    .when(self.mode == Mode::Selector, |el| {
                        el.child(
                            div()
                                .ml_auto()
                                .when(!checked, |el| el.opacity(0.))
                                .child(icon(Lucide::Check)),
                        )
                    })
            })))
            // `<div className="flex items-center justify-center p-2 border-t"><HandleTag …/>`
            .child(
                div().flex().items_center().justify_center().p_2().border_t_1().border_color(color::border()).child(
                    Button::new("tag-selector-create")
                        .on_click({
                            let this = cx.entity().downgrade();
                            move |_, window, cx| {
                                let this = this.clone();
                                let on_created: handle_tag::OnCreated = Rc::new(move |tag, _, cx| {
                                    this.update(cx, |o, cx| o.created(tag, cx)).ok();
                                });
                                handle_tag::open_with(None, Rc::new(|_, _| {}), Some(on_created), window, cx);
                            }
                        })
                        .child(icon(Lucide::Plus))
                        .child("Create Tag"),
                ),
            )
    }
}
