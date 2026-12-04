//! ≈ `components/dashboard/application/patches/show-patches.tsx`: patches que se aplican
//! ao repo antes de cada build (application e compose).

use dokploy_api::routers::patch;
use dokploy_api::schema::patch::Patch;
use gpui_kit::*;

use super::edit_patch_dialog;
use super::patch_editor::PatchEditor;
use crate::components::dashboard::application::advanced::form::{self, OnError};
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, sonner, switch, table};
use crate::globals::{color, radius};
use crate::utils::api;

/// Servizo dono dos patches: `id` + `type` (`"application"` | `"compose"`).
#[derive(Clone)]
pub struct Target {
    pub id: String,
    pub r#type: &'static str,
}

pub struct ShowPatches {
    target: Target,
    /// `api.patch.byEntityId` (`None` mentres carga).
    patches: Option<Vec<Patch>>,
    loading_repo: bool,
    /// Con repo aberto mostramos o `PatchEditor` no canto da táboa.
    editor: Option<Entity<PatchEditor>>,
    _load: Option<Task<()>>,
}

impl ShowPatches {
    pub fn new(target: Target, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            target,
            patches: None,
            loading_repo: false,
            editor: None,
            _load: None,
        };
        this.reload(cx);
        this
    }

    /// `utils.patch.byEntityId.invalidate({ id, type })`
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let Target { id, r#type } = self.target.clone();
        let request = api::call(cx, move |c| async move { patch::by_entity_id(&c, &id, r#type).await });
        self._load = Some(cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.patches = Some(result.unwrap_or_default());
                cx.notify();
            })
            .ok();
        }));
    }

    /// `handleOpenEditor`: `patch.ensureRepo` e abrir o editor.
    fn open_editor(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.loading_repo = true;
        cx.notify();
        let Target { id, r#type } = self.target.clone();
        let request = api::call(cx, move |c| async move { patch::ensure_repo(&c, &id, r#type).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.loading_repo = false;
                match result {
                    Ok(repo_path) => {
                        let parent = cx.entity().downgrade();
                        let target = this.target.clone();
                        this.editor = Some(cx.new(|cx| PatchEditor::new(target, repo_path, parent, window, cx)));
                    }
                    Err(err) => {
                        sonner::error(form::error_message(&err), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `handleCloseEditor`
    pub fn close_editor(&mut self, cx: &mut Context<Self>) {
        self.editor = None;
        self.reload(cx);
        cx.notify();
    }

    fn toggle(&mut self, patch_id: String, enabled: bool, window: &mut Window, cx: &mut Context<Self>) {
        let request = api::call(cx, move |c| async move { patch::toggle_enabled(&c, &patch_id, enabled).await });
        form::mutate(request, "Patch updated", OnError::Message, window, cx, |this, ok, _, cx| {
            if ok {
                this.reload(cx);
            }
        });
    }

    fn delete(&mut self, patch_id: String, window: &mut Window, cx: &mut Context<Self>) {
        let request = api::call(cx, move |c| async move { patch::delete(&c, &patch_id).await });
        form::mutate(request, "Patch deleted", OnError::Message, window, cx, |this, ok, _, cx| {
            if ok {
                this.reload(cx);
            }
        });
    }

    fn create_button(&self, id: &'static str, cx: &Context<Self>) -> Button {
        Button::new(id)
            .disabled(self.loading_repo)
            .loading(self.loading_repo)
            .on_click(cx.listener(|this, _, window, cx| this.open_editor(window, cx)))
            .child(icon(Lucide::FilePlusCorner))
            .child("Create Patch")
    }

    fn table(&self, patches: &[Patch], cx: &Context<Self>) -> Div {
        let last = patches.len().saturating_sub(1);
        let header = div()
            .flex()
            .w_full()
            .border_b_1()
            .border_color(color::border())
            .child(table::head().flex_1().child("File Path"))
            .child(table::head().w(px(80.)).child("Type"))
            .child(table::head().w(px(100.)).child("Enabled"))
            .child(table::head().w(px(100.)).child("Actions"));
        let rows = patches.iter().enumerate().map(|(ix, p)| {
            let variant = match p.r#type.as_str() {
                "delete" => BadgeVariant::Destructive,
                "create" => BadgeVariant::Default,
                _ => BadgeVariant::Secondary,
            };
            let (id, enabled) = (p.patch_id.clone(), p.enabled);
            let toggle_id = id.clone();
            let delete_id = id.clone();
            let editable = p.r#type == "update" || p.r#type == "create";
            let parent = cx.entity().downgrade();
            table::row(("patch-row", ix), ix == last)
                .child(
                    table::cell()
                        .flex_1()
                        .min_w_0()
                        .gap_2()
                        .font_family("monospace")
                        .text_sm()
                        .child(icon(Lucide::File).flex_shrink_0().text_color(color::muted_foreground()))
                        .child(div().truncate().child(p.file_path.clone())),
                )
                .child(
                    table::cell()
                        .w(px(80.))
                        .child(badge(variant, p.r#type.clone()).font_weight(FontWeight::NORMAL)),
                )
                .child(table::cell().w(px(100.)).child(switch::switch(
                    ("patch-enabled", ix),
                    enabled,
                    false,
                    cx.listener(move |this, _, window, cx| this.toggle(toggle_id.clone(), !enabled, window, cx)),
                )))
                .child(
                    table::cell()
                        .w(px(100.))
                        .gap_1()
                        .children(editable.then(|| {
                            let target = self.target.clone();
                            Button::new(("patch-edit", ix))
                                .variant(Variant::Ghost)
                                .size(Size::Icon)
                                .on_click(move |_, window, cx| {
                                    let parent = parent.clone();
                                    edit_patch_dialog::open(
                                        id.clone(),
                                        target.clone(),
                                        std::rc::Rc::new(move |_, cx| {
                                            parent.update(cx, |this, cx| this.reload(cx)).ok();
                                        }),
                                        window,
                                        cx,
                                    )
                                })
                                .child(icon(Lucide::Pencil))
                        }))
                        .child(
                            Button::new(("patch-delete", ix))
                                .variant(Variant::Ghost)
                                .size(Size::Icon)
                                .on_click(cx.listener(move |this, _, window, cx| this.delete(delete_id.clone(), window, cx)))
                                .child(crate::components::ui::icon::trash_2().text_color(color::destructive())),
                        ),
                )
        });
        table::table().child(header).children(rows)
    }
}

impl Render for ShowPatches {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let wrapper = div().flex().flex_col().gap_4().pt_2p5().w_full();
        if let Some(editor) = &self.editor {
            return wrapper.child(editor.clone());
        }
        let has_patches = self.patches.as_ref().is_some_and(|p| !p.is_empty());
        let body = match &self.patches {
            None => div()
                .flex()
                .items_center()
                .justify_center()
                .py_8()
                .child(form::spinner(px(24.))),
            Some(list) if list.is_empty() => div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_4()
                .w_full()
                .min_h(window.viewport_size().height * 0.4)
                .p_8()
                .rounded(radius::lg())
                .border_1()
                .border_dashed()
                .border_color(color::border())
                .child(
                    div()
                        .rounded_full()
                        .bg(color::muted())
                        .p_4()
                        .child(icon(Lucide::FilePlusCorner).size_10().text_color(color::muted_foreground())),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .items_center()
                        .gap_1()
                        .child(div().text_sm().font_weight(FontWeight::MEDIUM).child("No patches yet"))
                        .child(
                            div()
                                .max_w(px(384.))
                                .text_center()
                                .text_sm()
                                .text_color(color::muted_foreground())
                                .child("Add file patches to modify your repo before each build—configs, env, or code. Create your first patch to get started."),
                        ),
                )
                .child(self.create_button("create-patch-empty", cx)),
            Some(list) => self.table(list, cx),
        };
        let mut header = card::card_header()
            .flex_row()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_4()
            .child(form::header_text(
                "Patches",
                "Apply code patches to your repository during build. Patches are applied after cloning the repository and before building.",
            ));
        if has_patches {
            header = header.child(self.create_button("create-patch", cx));
        }
        wrapper.child(form::card().child(header).child(card::card_content().child(body)))
    }
}
