//! ≈ `patches/patch-editor.tsx`: árbore do repo á esquerda e editor do ficheiro á
//! dereita; gardar crea un patch `update`, e pódense marcar ficheiros para borrar.

use std::cmp::Ordering;
use std::collections::HashSet;
use std::rc::Rc;

use dokploy_api::routers::patch;
use dokploy_api::schema::patch::{DirectoryEntry, Patch};
use gpui_kit::component::input::{Editor, EditorState, InputEvent};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::json;

use super::create_file_dialog::{self, OnCreate};
use super::show_patches::{ShowPatches, Target};
use crate::components::dashboard::application::advanced::form;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::utils::api;

pub struct PatchEditor {
    target: Target,
    parent: WeakEntity<ShowPatches>,
    /// `patch.readRepoDirectories` (`None` mentres carga; `Some(None)` se fallou).
    directories: Option<Option<Vec<DirectoryEntry>>>,
    patches: Vec<Patch>,
    expanded: HashSet<String>,
    selected_file: Option<String>,
    /// `fileData` do servidor (`None` mentres le).
    file_data: Option<String>,
    file_loading: bool,
    editor: Entity<EditorState>,
    saving: bool,
    marking: bool,
    unmarking: bool,
    _subscription: Subscription,
    _file: Option<Task<()>>,
}

/// Directorios primeiro, despois por nome (`localeCompare`).
fn sort_entries(entries: &mut [DirectoryEntry]) {
    entries.sort_by(|a, b| match (a.is_dir(), b.is_dir()) {
        (true, false) => Ordering::Less,
        (false, true) => Ordering::Greater,
        _ => a.name.to_lowercase().cmp(&b.name.to_lowercase()).then_with(|| a.name.cmp(&b.name)),
    });
    for e in entries {
        if let Some(children) = e.children.as_mut() {
            sort_entries(children);
        }
    }
}

impl PatchEditor {
    pub fn new(
        target: Target,
        repo_path: String,
        parent: WeakEntity<ShowPatches>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let editor = cx.new(|cx| EditorState::new(window, cx).line_number(true).soft_wrap(true));
        // `hasChanges` depende do texto do editor.
        let subscription = cx.subscribe(&editor, |_, _, _: &InputEvent, cx| cx.notify());

        let Target { id, r#type } = target.clone();
        let request = api::call(cx, move |c| async move {
            patch::read_repo_directories(&c, &id, r#type, &repo_path).await
        });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.directories = Some(result.ok().map(|mut d| {
                    sort_entries(&mut d);
                    d
                }));
                cx.notify();
            })
            .ok();
        })
        .detach();

        let mut this = Self {
            target,
            parent,
            directories: None,
            patches: Vec::new(),
            expanded: HashSet::new(),
            selected_file: None,
            file_data: None,
            file_loading: false,
            editor,
            saving: false,
            marking: false,
            unmarking: false,
            _subscription: subscription,
            _file: None,
        };
        this.reload_patches(cx);
        this
    }

    /// `utils.patch.byEntityId.invalidate` (aquí e na táboa do pai).
    fn reload_patches(&mut self, cx: &mut Context<Self>) {
        let Target { id, r#type } = self.target.clone();
        let request = api::call(cx, move |c| async move { patch::by_entity_id(&c, &id, r#type).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                if let Ok(p) = result {
                    this.patches = p;
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
        self.parent.update(cx, |p, cx| p.reload(cx)).ok();
    }

    fn select_file(&mut self, path: String, window: &mut Window, cx: &mut Context<Self>) {
        self.selected_file = Some(path.clone());
        self.file_loading = true;
        cx.notify();
        let Target { id, r#type } = self.target.clone();
        let request = api::call(cx, move |c| async move { patch::read_repo_file(&c, &id, r#type, &path).await });
        self._file = Some(cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.file_loading = false;
                let data = result.unwrap_or_default();
                this.editor.update(cx, |e, cx| e.set_value(data.clone(), window, cx));
                this.file_data = Some(data);
                cx.notify();
            })
            .ok();
        }));
    }

    fn has_changes(&self, cx: &App) -> bool {
        self.file_data
            .as_ref()
            .is_some_and(|data| self.editor.read(cx).value().as_ref() != data.as_str())
    }

    /// O patch `delete` do ficheiro seleccionado, se o hai.
    fn deletion_patch(&self) -> Option<&Patch> {
        let selected = self.selected_file.as_ref()?;
        self.patches.iter().find(|p| &p.file_path == selected && p.r#type == "delete")
    }

    fn after<T>(result: anyhow::Result<T>, ok: &'static str, err: &'static str, cx: &mut App) -> bool {
        match result {
            Ok(_) => {
                sonner::success(ok, None, cx);
                true
            }
            Err(_) => {
                sonner::error(err, cx);
                false
            }
        }
    }

    fn save(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.selected_file.clone() else { return };
        let content = self.editor.read(cx).value().to_string();
        self.saving = true;
        cx.notify();
        let Target { id, r#type } = self.target.clone();
        let request = api::call(cx, move |c| async move {
            patch::save_file_as_patch(&c, &id, r#type, &path, &content, "update").await
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.saving = false;
                if Self::after(result, "Patch saved", "Failed to save patch", cx) {
                    this.reload_patches(cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn mark_for_deletion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(path) = self.selected_file.clone() else { return };
        self.marking = true;
        cx.notify();
        let Target { id, r#type } = self.target.clone();
        let request = api::call(cx, move |c| async move { patch::mark_file_for_deletion(&c, &id, r#type, &path).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.marking = false;
                if Self::after(result, "File marked for deletion", "Failed to mark file for deletion", cx) {
                    this.reload_patches(cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn unmark_deletion(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(patch_id) = self.deletion_patch().map(|p| p.patch_id.clone()) else { return };
        let content = self.file_data.clone().unwrap_or_default();
        self.unmarking = true;
        cx.notify();
        let request = api::call(cx, move |c| async move {
            patch::update(&c, &patch_id, json!({ "type": "update", "content": content })).await
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.unmarking = false;
                if Self::after(result, "Deletion unmarked", "Failed to unmark deletion", cx) {
                    this.reload_patches(cx);
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `handleCreateFile`: patch `create` en `folder/filename`.
    fn on_create(&self, folder: String, cx: &Context<Self>) -> OnCreate {
        let this = cx.entity().downgrade();
        Rc::new(move |filename, content, _, cx| {
            let path = if folder.is_empty() { filename } else { format!("{folder}/{filename}") };
            this.update(cx, |this, cx| {
                let Target { id, r#type } = this.target.clone();
                let request = api::call(cx, move |c| async move {
                    patch::save_file_as_patch(&c, &id, r#type, &path, &content, "create").await
                });
                cx.spawn(async move |this, cx| {
                    let result = request.await;
                    this.update(cx, |this, cx| {
                        if Self::after(result, "File created", "Failed to create file", cx) {
                            this.reload_patches(cx);
                        }
                    })
                    .ok();
                })
                .detach();
            })
            .ok();
        })
    }

    fn render_tree(&self, entries: &[DirectoryEntry], depth: usize, out: &mut Vec<AnyElement>, cx: &Context<Self>) {
        for entry in entries {
            let path = entry.path.clone();
            if entry.is_dir() {
                let expanded = self.expanded.contains(&entry.path);
                let toggle_path = path.clone();
                out.push(
                    div()
                        .id(SharedString::from(format!("dir-{path}")))
                        .group("patch-dir")
                        .flex()
                        .items_center()
                        .child(
                            div()
                                .id(SharedString::from(format!("dir-btn-{path}")))
                                .flex_1()
                                .min_w_0()
                                .flex()
                                .items_center()
                                .gap_2()
                                .py_1p5()
                                .pr_2()
                                .pl(px(depth as f32 * 12. + 8.))
                                .rounded(radius::md())
                                .text_sm()
                                .cursor_pointer()
                                .hover(|s| s.bg(color::alpha(color::muted(), 0.5)))
                                .on_click(cx.listener(move |this, _, _, cx| {
                                    if !this.expanded.remove(&toggle_path) {
                                        this.expanded.insert(toggle_path.clone());
                                    }
                                    cx.notify();
                                }))
                                .child(
                                    icon(Lucide::ChevronRight)
                                        .flex_shrink_0()
                                        .when(expanded, |i| i.rotate(percentage(0.25))),
                                )
                                .child(icon(Lucide::Folder).flex_shrink_0().text_color(color::blue_500()))
                                .child(div().truncate().child(entry.name.clone())),
                        )
                        .child(
                            div()
                                .opacity(0.)
                                .group_hover("patch-dir", |s| s.opacity(1.))
                                .child(create_file_dialog::trigger(
                                    SharedString::from(format!("dir-new-{path}")),
                                    path.clone(),
                                    self.on_create(path.clone(), cx),
                                )),
                        )
                        .into_any_element(),
                );
                if expanded && let Some(children) = &entry.children {
                    self.render_tree(children, depth + 1, out, cx);
                }
            } else {
                let selected = self.selected_file.as_deref() == Some(entry.path.as_str());
                let marked = self.patches.iter().any(|p| p.file_path == entry.path && p.r#type == "delete");
                out.push(
                    div()
                        .id(SharedString::from(format!("file-{path}")))
                        .w_full()
                        .flex()
                        .items_center()
                        .gap_2()
                        .py_1p5()
                        .pr_2()
                        .pl(px(depth as f32 * 12. + 28.))
                        .rounded(radius::md())
                        .text_sm()
                        .cursor_pointer()
                        .hover(|s| s.bg(color::alpha(color::muted(), 0.5)))
                        .when(selected, |el| el.bg(color::muted()))
                        .when(marked, |el| el.text_color(color::destructive()))
                        .on_click(cx.listener(move |this, _, window, cx| this.select_file(path.clone(), window, cx)))
                        .child(icon(Lucide::File).flex_shrink_0().text_color(color::muted_foreground()))
                        .child(div().truncate().child(entry.name.clone()))
                        .when(marked, |el| {
                            el.child(
                                crate::components::ui::icon::trash_2()
                                    .size_3()
                                    .ml_auto()
                                    .flex_shrink_0()
                                    .text_color(color::destructive()),
                            )
                        })
                        .into_any_element(),
                );
            }
        }
    }
}

impl Render for PatchEditor {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let actions = self.selected_file.as_ref().map(|_| {
            if self.deletion_patch().is_some() {
                div().flex().items_center().gap_2().child(
                    Button::new("unmark-deletion")
                        .variant(Variant::Outline)
                        .size(Size::Sm)
                        .loading(self.unmarking)
                        .on_click(cx.listener(|this, _, window, cx| this.unmark_deletion(window, cx)))
                        .child("Unmark deletion"),
                )
            } else {
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(
                        Button::new("mark-deletion")
                            .variant(Variant::Outline)
                            .size(Size::Sm)
                            .loading(self.marking)
                            .on_click(cx.listener(|this, _, window, cx| this.mark_for_deletion(window, cx)))
                            .child(crate::components::ui::icon::trash_2())
                            .child("Mark for deletion"),
                    )
                    .child(
                        Button::new("save-patch")
                            .loading(self.saving)
                            .disabled(!self.has_changes(cx))
                            .on_click(cx.listener(|this, _, window, cx| this.save(window, cx)))
                            .child(icon(Lucide::Save))
                            .child("Save Patch"),
                    )
            }
        });

        let mut tree: Vec<AnyElement> = Vec::new();
        let tree_body = match &self.directories {
            None => div().flex().items_center().justify_center().py_8().child(form::spinner(px(24.))),
            Some(Some(entries)) => {
                self.render_tree(entries, 0, &mut tree, cx);
                div().flex().flex_col().gap_1().children(tree)
            }
            Some(None) => div().p_4().text_sm().text_color(color::muted_foreground()).child("No files found"),
        };

        let parent = self.parent.clone();
        form::card()
            .overflow_hidden()
            .child(
                card::card_header()
                    .flex_row()
                    .items_center()
                    .justify_between()
                    .pb_4()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_4()
                            .child(
                                Button::new("patch-editor-back")
                                    .variant(Variant::Ghost)
                                    .size(Size::Icon)
                                    .on_click(move |_, _, cx| {
                                        parent.update(cx, |p, cx| p.close_editor(cx)).ok();
                                    })
                                    .child(icon(Lucide::ArrowLeft)),
                            )
                            .child(
                                div()
                                    .flex()
                                    .flex_col()
                                    .gap_1p5()
                                    .child(card::card_title("Edit File"))
                                    .child(card::description(match &self.selected_file {
                                        Some(f) => format!("Editing: {f}"),
                                        None => "Select a file from the tree to edit".into(),
                                    })),
                            ),
                    )
                    .children(actions),
            )
            .child(
                // `grid grid-cols-[250px_1fr] border-t h-[600px]`
                div()
                    .flex()
                    .h(px(600.))
                    .border_t_1()
                    .border_color(color::border())
                    .child(
                        div()
                            .id("patch-tree")
                            .w(px(250.))
                            .flex_shrink_0()
                            .h_full()
                            .border_r_1()
                            .border_color(color::border())
                            .overflow_y_scroll()
                            .child(
                                div()
                                    .p_2()
                                    .flex()
                                    .flex_col()
                                    .gap_1()
                                    .child(
                                        div()
                                            .flex()
                                            .items_center()
                                            .gap_2()
                                            .px_2()
                                            .py_1p5()
                                            .mb_1()
                                            .child(create_file_dialog::trigger(
                                                "root-new-file",
                                                String::new(),
                                                self.on_create(String::new(), cx),
                                            ))
                                            .child(
                                                div()
                                                    .text_xs()
                                                    .text_color(color::muted_foreground())
                                                    .child("New file in root"),
                                            ),
                                    )
                                    .child(tree_body),
                            ),
                    )
                    .child(div().flex_1().min_w_0().h_full().relative().overflow_hidden().child(
                        if self.file_loading {
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .h_full()
                                .child(form::spinner(px(24.)))
                                .into_any_element()
                        } else if self.selected_file.is_some() {
                            div().size_full().child(Editor::new(&self.editor).h_full()).into_any_element()
                        } else {
                            div()
                                .flex()
                                .items_center()
                                .justify_center()
                                .h_full()
                                .text_color(color::muted_foreground())
                                .child("Select a file to edit")
                                .into_any_element()
                        },
                    )),
            )
    }
}
