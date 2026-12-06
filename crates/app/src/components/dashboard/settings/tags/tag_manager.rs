//! ≈ `components/dashboard/settings/tags/tag-manager.tsx`: lista das etiquetas da
//! organización con crear, editar e borrar (segundo os permisos `tag.*`).

use std::rc::Rc;

use dokploy_api::routers::tag;
use dokploy_api::schema::Tag;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::handle_tag;
use crate::components::dashboard::settings::servers::OnChange;
use crate::components::dashboard::settings::servers::ui::{self, fetch};
use crate::components::shared::dialog_action;
use crate::components::shared::tag_badge::tag_badge;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{self, Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::utils::session;

pub struct TagManager {
    /// `None` mentres `tag.all` está pendente.
    tags: Option<Vec<Tag>>,
    removing: bool,
    _session: Subscription,
}

impl TagManager {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            tags: None,
            removing: false,
            _session: cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
        };
        this.refetch(cx);
        this
    }

    /// `utils.tag.all.invalidate()`
    fn refetch(&mut self, cx: &mut Context<Self>) {
        fetch(cx, |c| async move { tag::all(&c).await }, |this: &mut Self, r, _| {
            this.tags = Some(r.unwrap_or_default());
        });
    }

    fn on_saved(cx: &mut Context<Self>) -> OnChange {
        let weak = cx.entity().downgrade();
        Rc::new(move |_, cx| {
            weak.update(cx, |this, cx| this.refetch(cx)).ok();
        })
    }

    fn remove(&mut self, tag_id: String, cx: &mut Context<Self>) {
        self.removing = true;
        fetch(cx, move |c| async move { tag::remove(&c, &tag_id).await }, |this: &mut Self, r, cx| {
            this.removing = false;
            match r {
                Ok(()) => {
                    this.refetch(cx);
                    sonner::success("Tag deleted successfully", None, cx);
                }
                Err(_) => {
                    sonner::error("Error deleting tag", cx);
                }
            }
        });
        cx.notify();
    }

    /// `<HandleTag />` sen `tagId`: "Create Tag".
    fn create_button(cx: &mut Context<Self>) -> Button {
        let on_saved = Self::on_saved(cx);
        Button::new("create-tag")
            .on_click(move |_, window, cx| handle_tag::open(None, on_saved.clone(), window, cx))
            .child(icon(Lucide::Plus))
            .child("Create Tag")
    }

    fn tag_row(&self, index: usize, t: &Tag, can_update: bool, can_delete: bool, cx: &mut Context<Self>) -> Div {
        let on_saved = Self::on_saved(cx);
        let edit_id = t.tag_id.clone();
        let delete_id = t.tag_id.clone();
        let description: SharedString = format!(
            "Are you sure you want to delete the tag \"{}\"? This will remove the tag from all projects. This action cannot be undone.",
            t.name
        )
        .into();
        let this = cx.entity().downgrade();
        // `flex items-center justify-between bg-sidebar p-1 w-full rounded-lg`
        div().flex().items_center().w_full().p_1().rounded(radius::lg()).bg(color::sidebar()).child(
            div()
                .flex()
                .items_center()
                .justify_between()
                .w_full()
                .p(px(14.))
                .rounded(radius::lg())
                .bg(color::background())
                .border_1()
                .border_color(color::border())
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_3()
                        .child(tag_badge(t.name.clone(), t.color.as_deref()))
                        .when_some(t.color.clone(), |el, c| {
                            el.child(div().text_xs().text_color(color::muted_foreground()).font_family("monospace").child(c))
                        }),
                )
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_1()
                        .when(can_update, |el| {
                            // `<Button variant="ghost" size="icon" className="h-8 w-8"><PenBoxIcon /></Button>`
                            el.child(
                                Button::new(("edit-tag", index))
                                    .variant(Variant::Ghost)
                                    .size(Size::IconSm)
                                    .on_click(move |_, window, cx| {
                                        handle_tag::open(Some(edit_id.clone()), on_saved.clone(), window, cx)
                                    })
                                    .child(icon(Lucide::SquarePen)),
                            )
                        })
                        .when(can_delete, |el| {
                            el.child(
                                Button::new(("delete-tag", index))
                                    .variant(Variant::Ghost)
                                    .size(Size::Icon)
                                    .loading(self.removing)
                                    .on_click(move |_, window, cx| {
                                        let (this, id) = (this.clone(), delete_id.clone());
                                        dialog_action::confirm_destructive(
                                            window,
                                            cx,
                                            "Delete Tag",
                                            description.clone(),
                                            move |_, cx| {
                                                let id = id.clone();
                                                this.update(cx, |this, cx| this.remove(id, cx)).ok();
                                            },
                                        );
                                    })
                                    .when(!self.removing, |b| b.child(icon::trash_2().text_color(color::primary()))),
                            )
                        }),
                ),
        )
    }
}

impl Render for TagManager {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let permissions = session::session(cx).read(cx).permissions.clone();
        let can_create = permissions.can("tag", "create");
        let can_update = permissions.can("tag", "update");
        let can_delete = permissions.can("tag", "delete");
        let min_h = window.viewport_size().height * 0.25;

        let content = match self.tags.clone() {
            None => div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .min_h(min_h)
                .text_sm()
                .text_color(color::muted_foreground())
                .child("Loading...")
                .child(ui::spinner("tags-loading")),
            Some(tags) if tags.is_empty() => div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_3()
                .min_h(min_h)
                .child(icon(Lucide::Tag).size_6().text_color(color::muted_foreground()))
                .child(
                    div()
                        .text_base()
                        .text_center()
                        .text_color(color::muted_foreground())
                        .child("No tags yet. Create your first tag to start organizing projects."),
                )
                .when(can_create, |el| el.child(Self::create_button(cx))),
            Some(tags) => div()
                .flex()
                .flex_col()
                .gap_4()
                .min_h(min_h)
                .child(
                    div().flex().flex_col().gap_4().children(
                        tags.iter().enumerate().map(|(i, t)| self.tag_row(i, t, can_update, can_delete, cx)),
                    ),
                )
                .when(can_create, |el| {
                    el.child(div().flex().flex_wrap().gap_2().w_full().justify_end().child(Self::create_button(cx)))
                }),
        };

        div().w_full().child(
            card::card()
                .h_full()
                .bg(color::sidebar())
                .p_2p5()
                .w_full()
                .max_w(px(1024.))
                .mx_auto()
                .child(
                    card::inner()
                        .child(
                            card::card_header()
                                .child(
                                    div()
                                        .flex()
                                        .gap_2()
                                        .items_center()
                                        .text_xl()
                                        .font_weight(FontWeight::MEDIUM)
                                        .child(icon(Lucide::Tag).size_6().text_color(color::muted_foreground()))
                                        .child("Tags"),
                                )
                                .child(card::description("Create and manage tags to organize your projects")),
                        )
                        .child(div().px_6().py_8().border_t_1().border_color(color::border()).child(content)),
                ),
        )
    }
}
