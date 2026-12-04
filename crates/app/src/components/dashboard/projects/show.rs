//! ≈ `components/dashboard/projects/show.tsx` (`ShowProjects`).
//!
//! Filtro por texto (debounce 500 ms, Ctrl/Cmd+K para enfocalo), filtro por etiquetas,
//! orde (gardados coma en `localStorage`), grella `repeat(auto-fill, minmax(300px, 1fr))`
//! e o menú de accións de cada proxecto (entorno, actualizar, borrar).
//! `ImportProject` (cabeceira) e `ExportProject` (menú) só para owner/admin (`canTransfer`).

use std::rc::Rc;
use std::time::Duration;

use dokploy_api::routers::{project, tag};
use dokploy_api::schema::{Project, Tag};
use gpui_kit::component::button::{Button as KitButton, ButtonVariants as _};
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::menu::{DropdownMenu as _, PopupMenuItem};
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::{IndexPath, WindowExt as _};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::project::export_import::{export_project, import_project};
use crate::components::dashboard::projects::{handle_project, project_environment};
use crate::components::layouts::side;
use crate::components::shared::alert_block::yellow_warning;
use crate::components::shared::breadcrumb_sidebar::{BreadcrumbSidebar, Entry};
use crate::components::shared::date_tooltip::date_tooltip;
use crate::components::shared::tag_badge::tag_badge;
use crate::components::shared::tag_selector::{Mode, TagSelect};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::router::{self, Route};
use crate::utils::{api, session, storage};

/// `<SelectItem value=...>`: (valor gardado, texto).
const SORTS: [(&str, &str); 6] = [
    ("name-asc", "Name (A-Z)"),
    ("name-desc", "Name (Z-A)"),
    ("createdAt-desc", "Newest first"),
    ("createdAt-asc", "Oldest first"),
    ("services-desc", "Most services"),
    ("services-asc", "Least services"),
];

pub struct ShowProjects {
    projects: Option<Vec<Project>>,
    tags: Vec<Tag>,
    search: Entity<InputState>,
    query: String,
    sort: &'static str,
    sort_select: Entity<SelectState<Vec<&'static str>>>,
    tag_filter: Entity<TagSelect>,
    _subs: Vec<Subscription>,
    _debounce: Option<Task<()>>,
}

impl ShowProjects {
    pub fn new(window: &mut Window, cx: &mut Context<Self>) -> Self {
        let sort = storage::get("projectsSort")
            .and_then(|s| SORTS.iter().find(|(k, _)| *k == s).map(|(k, _)| *k))
            .unwrap_or("createdAt-desc");
        let saved_tags: Vec<String> = storage::get("projectsTagFilter")
            .and_then(|s| serde_json::from_str(&s).ok())
            .unwrap_or_default();

        let search = cx.new(|cx| InputState::new(window, cx).placeholder("Filter projects..."));
        let sort_index = SORTS.iter().position(|(k, _)| *k == sort).unwrap_or(2);
        let sort_select = cx.new(|cx| {
            SelectState::new(
                SORTS.iter().map(|(_, label)| *label).collect::<Vec<_>>(),
                Some(IndexPath::new(sort_index)),
                window,
                cx,
            )
        });
        let tag_filter = cx.new(|cx| TagSelect::new(Mode::Filter, "projects-tag-filter", Vec::new(), saved_tags, window, cx));

        let subs = vec![
            // `useDebounce(searchQuery, 500)`
            cx.subscribe(&search, |this, input, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    let value = input.read(cx).value().to_string();
                    this._debounce = Some(cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(Duration::from_millis(500)).await;
                        this.update(cx, |this, cx| {
                            this.query = value;
                            cx.notify();
                        })
                        .ok();
                    }));
                }
            }),
            cx.subscribe(&sort_select, |this, _, e: &SelectEvent<Vec<&'static str>>, cx| {
                if let SelectEvent::Confirm(Some(label)) = e
                    && let Some((key, _)) = SORTS.iter().find(|(_, l)| l == label)
                {
                    this.sort = key;
                    storage::set("projectsSort", key);
                    cx.notify();
                }
            }),
            cx.observe(&tag_filter, |_, filter, cx| {
                let selected = filter.read(cx).selected(cx);
                storage::set("projectsTagFilter", &serde_json::to_string(&selected).unwrap_or_default());
                cx.notify();
            }),
            cx.observe(&session::session(cx), |_, _, cx| cx.notify()),
            // `FocusShortcutInput`: Ctrl/Cmd+K enfoca o filtro se non se está escribindo noutro sitio.
            cx.observe_keystrokes(|this, e, window, cx| {
                let k = &e.keystroke;
                if k.key == "k" && (k.modifiers.control || k.modifiers.platform) && !window.has_focused_input(cx) {
                    this.search.update(cx, |s, cx| s.focus(window, cx));
                }
            }),
        ];

        let mut this = Self {
            projects: None,
            tags: Vec::new(),
            search,
            query: String::new(),
            sort,
            sort_select,
            tag_filter,
            _subs: subs,
            _debounce: None,
        };
        this.reload(cx);
        this
    }

    /// `utils.project.all.invalidate()` (+ `tag.all`).
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let projects = api::call(cx, |c| async move { project::all(&c).await });
        let tags = api::call(cx, |c| async move { tag::all(&c).await });
        cx.spawn(async move |this, cx| {
            let (projects, tags) = (projects.await, tags.await);
            this.update(cx, |this, cx| {
                match projects {
                    Ok(p) => this.projects = Some(p),
                    Err(err) => eprintln!("dokploy-desk: {err:#}"),
                }
                if let Ok(tags) = tags {
                    this.tag_filter.update(cx, |f, cx| f.set_tags(tags.clone(), cx));
                    this.tags = tags;
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn on_saved(cx: &mut Context<Self>) -> handle_project::OnSaved {
        let this = cx.entity().downgrade();
        Rc::new(move |_, cx| {
            this.update(cx, |this, cx| this.reload(cx)).ok();
        })
    }

    /// `filteredProjects`: texto + etiquetas (OR) + orde.
    fn filtered(&self, selected_tags: &[String]) -> Vec<Project> {
        let Some(projects) = &self.projects else {
            return Vec::new();
        };
        let q = self.query.to_lowercase();
        let mut list: Vec<Project> = projects
            .iter()
            .filter(|p| {
                p.name.to_lowercase().contains(&q)
                    || p.description.as_deref().is_some_and(|d| d.to_lowercase().contains(&q))
            })
            .filter(|p| {
                selected_tags.is_empty()
                    || p.project_tags.iter().any(|t| t.tag_id().is_some_and(|id| selected_tags.iter().any(|s| s == id)))
            })
            .cloned()
            .collect();
        let (field, direction) = self.sort.split_once('-').unwrap_or(("createdAt", "desc"));
        list.sort_by(|a, b| {
            let ord = match field {
                "name" => a.name.cmp(&b.name),
                "createdAt" => a.created_at.cmp(&b.created_at),
                "services" => a.total_services().cmp(&b.total_services()),
                _ => std::cmp::Ordering::Equal,
            };
            if direction == "asc" { ord } else { ord.reverse() }
        });
        list
    }

    fn confirm_delete(project: &Project, on_saved: handle_project::OnSaved, window: &mut Window, cx: &mut App) {
        let empty_services = project.total_services() == 0;
        let project_id = project.project_id.clone();
        window.open_dialog(cx, move |dialog, _, _| {
            let project_id = project_id.clone();
            let on_saved = on_saved.clone();
            dialog
                .w(px(512.))
                .close_button(false)
                .title(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::SEMIBOLD)
                        .child("Are you sure to delete this project?"),
                )
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_4()
                        .child(if empty_services {
                            div()
                                .text_sm()
                                .text_color(color::muted_foreground())
                                .child("This action cannot be undone")
                        } else {
                            yellow_warning("You have active services, please delete them first", px(24.)).text_sm()
                        })
                        // AlertDialogFooter
                        .child(
                            div()
                                .flex()
                                .justify_end()
                                .gap_2()
                                .child(
                                    Button::new("cancel-delete")
                                        .variant(Variant::Outline)
                                        .on_click(|_, window, cx| window.close_dialog(cx))
                                        .child("Cancel"),
                                )
                                .child(
                                    div().when(!empty_services, |el| el.opacity(0.5)).child(
                                        Button::new("confirm-delete")
                                            .variant(Variant::Default)
                                            .on_click(move |_, window, cx| {
                                                if !empty_services {
                                                    return;
                                                }
                                                window.close_dialog(cx);
                                                delete_project(project_id.clone(), on_saved.clone(), window, cx);
                                            })
                                            .child("Delete"),
                                    ),
                                ),
                        ),
                )
        });
    }

    fn project_card(&self, p: &Project, ix: usize, cx: &mut Context<Self>) -> AnyElement {
        let session = session::session(cx).read(cx);
        let can_delete = session.permissions.can("project", "delete");
        let can_read_env = session.permissions.can("projectEnvVars", "read");
        let can_transfer = can_transfer(session);
        let env = p.default_environment();
        let has_no_environments = env.is_none();
        let target = env.map(|e| Route::Environment {
            project_id: p.project_id.clone(),
            environment_id: e.environment_id.clone(),
        });
        let total = p.total_services();

        let tags: Vec<AnyElement> = p
            .project_tags
            .iter()
            .filter_map(|pt| pt.tag.as_ref())
            .map(|t| tag_badge(t.name.clone(), t.color.as_deref()).into_any_element())
            .collect();

        let menu = {
            let project = p.clone();
            let tags = self.tags.clone();
            let on_saved = Self::on_saved(cx);
            KitButton::new(("project-actions", ix))
                .ghost()
                .icon(icon(Lucide::Ellipsis).size_5())
                .dropdown_menu(move |menu, _, _| {
                    let (id1, id2) = (project.project_id.clone(), project.project_id.clone());
                    let (s1, s2, s3) = (on_saved.clone(), on_saved.clone(), on_saved.clone());
                    let tags = tags.clone();
                    let to_delete = project.clone();
                    let to_export = project.clone();
                    menu.min_w(px(200.))
                        .label("Actions")
                        .when(can_read_env, |m| {
                            m.item(
                                PopupMenuItem::new("Project Environment")
                                    .icon(icon(Lucide::File))
                                    .on_click(move |_, window, cx| {
                                        project_environment::open(id1.clone(), s1.clone(), window, cx)
                                    }),
                            )
                        })
                        .item(PopupMenuItem::new("Update").icon(icon(Lucide::SquarePen)).on_click(
                            move |_, window, cx| {
                                handle_project::open(Some(id2.clone()), tags.clone(), s2.clone(), window, cx)
                            },
                        ))
                        .when(can_transfer, |m| {
                            m.item(PopupMenuItem::new("Export project").icon(icon(Lucide::Download)).on_click(
                                move |_, window, cx| export_project::open(&to_export, window, cx),
                            ))
                        })
                        .when(can_delete, |m| {
                            m.item(PopupMenuItem::new("Delete").icon(icon(Lucide::Trash)).on_click(
                                move |_, window, cx| Self::confirm_delete(&to_delete, s3.clone(), window, cx),
                            ))
                        })
                })
        };

        card::card()
            .id(("project", ix))
            .size_full()
            .bg(transparent_black())
            .hover(|s| s.bg(color::border()))
            .when_some(target, |el, route| {
                el.cursor_pointer()
                    .on_click(move |_, window, cx| router::navigate(route.clone(), window, cx))
            })
            // CardHeader + CardTitle
            .child(
                div()
                    .flex()
                    .items_start()
                    .justify_between()
                    .gap_2()
                    .p_6()
                    .overflow_hidden()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .items_center()
                                    .gap_2()
                                    .child(icon(Lucide::Book).text_color(color::muted_foreground()))
                                    .child(div().text_base().font_weight(FontWeight::MEDIUM).child(p.name.clone())),
                            )
                            .when_some(p.description.clone().filter(|d| !d.is_empty()), |el, d| {
                                el.child(
                                    div()
                                        .text_sm()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(color::muted_foreground())
                                        .child(d),
                                )
                            })
                            .when(!tags.is_empty(), |el| el.child(div().flex().flex_wrap().gap_1p5().mt_2().children(tags)))
                            .when(has_no_environments, |el| {
                                el.child(
                                    yellow_warning(
                                        "You have access to this project but no environments are available",
                                        px(16.),
                                    )
                                    .mt_2(),
                                )
                            }),
                    )
                    // O menú non debe navegar ao proxecto.
                    .child(
                        div()
                            .id(("project-actions-wrap", ix))
                            .flex_shrink_0()
                            .on_click(|_, _, cx| cx.stop_propagation())
                            .child(menu),
                    ),
            )
            // CardFooter `pt-4 mt-auto`
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .mt_auto()
                    .p_6()
                    .pt_4()
                    .text_xs()
                    .when_some(p.created_at, |el, date| el.child(date_tooltip(("created", ix), "Created", date)))
                    .child(format!("{total} {}", if total == 1 { "service" } else { "services" })),
            )
            .into_any_element()
    }
}

/// `canTransfer = auth?.role === "owner" || auth?.role === "admin"`
fn can_transfer(session: &session::Session) -> bool {
    session.auth.as_ref().is_some_and(|m| m.role == "owner" || m.role == "admin")
}

/// `project.remove` + toasts + refresco.
fn delete_project(project_id: String, on_saved: handle_project::OnSaved, window: &mut Window, cx: &mut App) {
    let request = api::call(cx, move |c| async move { project::remove(&c, &project_id).await });
    window
        .spawn(cx, async move |cx| {
            let result = request.await;
            cx.update(|window, cx| {
                match result {
                    Ok(()) => sonner::success("Project deleted successfully", None, cx),
                    Err(_) => sonner::error("Error deleting this project", cx),
                };
                on_saved(window, cx);
            })
            .ok();
        })
        .detach();
}

impl Render for ShowProjects {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let session = session::session(cx).read(cx);
        let can_create = session.permissions.can("project", "create");
        let can_transfer = can_transfer(session);
        let selected_tags = self.tag_filter.read(cx).selected(cx);
        let projects = self.filtered(&selected_tags);

        // Ancho útil da grella: ventá − menú − `p-4` − `p-2.5` do Card − `px-6` do contido.
        let viewport = window.viewport_size().width;
        let sidebar = if router::sidebar_collapsed(cx) { side::width_collapsed() } else { side::width() };
        let grid_w = f32::from(viewport - sidebar) - 32. - 22. - 48.;
        let gap = 20.;
        let cols = (((grid_w + gap) / (300. + gap)).floor() as usize).max(1);
        let max_item = f32::from(viewport) >= 1024.;

        let header = div()
            .flex()
            .flex_wrap()
            .items_center()
            .justify_between()
            .gap_4()
            .w_full()
            .p_6()
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .flex_1()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .text_xl()
                            .font_weight(FontWeight::MEDIUM)
                            .child(icon(Lucide::FolderInput).size_6().text_color(color::muted_foreground()))
                            .child("Projects"),
                    )
                    .child(card::description("Create and manage your projects")),
            )
            .when(can_create, |el| {
                let tags = self.tags.clone();
                let on_saved = Self::on_saved(cx);
                let on_imported = Self::on_saved(cx);
                el.child(
                    div().flex().gap_2().when(can_transfer, |el| el.child(import_project::button(on_imported))).child(
                    Button::new("create-project")
                        .variant(Variant::Default)
                        .on_click(move |_, window, cx| {
                            handle_project::open(None, tags.clone(), on_saved.clone(), window, cx)
                        })
                        .child(icon(Lucide::Plus))
                        .child("Create Project"),
                    ),
                )
            });

        let filters = div()
            .flex()
            .items_center()
            .gap_4()
            .w_full()
            .child(
                div()
                    .flex_1()
                    .relative()
                    // `h-10 rounded-lg px-3 py-2 text-sm`
                    .child(Input::new(&self.search).h_10().pr_10())
                    .child(
                        div()
                            .absolute()
                            .right_3()
                            .top_0()
                            .bottom_0()
                            .flex()
                            .items_center()
                            .child(icon(Lucide::Search).text_color(color::muted_foreground())),
                    ),
            )
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .child(self.tag_filter.clone())
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .min_w_48()
                            .child(icon(Lucide::ArrowUpDown).text_color(color::muted_foreground()))
                            .child(Select::new(&self.sort_select).placeholder("Sort by...").w_full().h_10()),
                    ),
            );

        let body = match &self.projects {
            None => div()
                .flex()
                .items_center()
                .justify_center()
                .gap_2()
                .min_h(window.viewport_size().height * 0.6)
                .text_sm()
                .text_color(color::muted_foreground())
                .child("Loading...")
                .child(icon(Lucide::LoaderCircle)),
            Some(_) => {
                let mut rows: Vec<AnyElement> = Vec::new();
                for (r, chunk) in projects.chunks(cols).enumerate() {
                    let mut cells: Vec<AnyElement> = chunk
                        .iter()
                        .enumerate()
                        .map(|(c, p)| {
                            div()
                                .flex_1()
                                .min_w_0()
                                .child(
                                    div()
                                        .w_full()
                                        .h_full()
                                        .when(max_item, |el| el.max_w(px(448.)))
                                        .child(self.project_card(p, r * cols + c, cx)),
                                )
                                .into_any_element()
                        })
                        .collect();
                    // Celas baleiras para que a última fila conserve o ancho das columnas.
                    while cells.len() < cols {
                        cells.push(div().flex_1().min_w_0().into_any_element());
                    }
                    rows.push(div().flex().gap_5().children(cells).into_any_element());
                }
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(filters)
                    .when(projects.is_empty(), |el| {
                        el.child(
                            div()
                                .mt_6()
                                .flex()
                                .flex_col()
                                .items_center()
                                .justify_center()
                                .gap_4()
                                .h(window.viewport_size().height * 0.5)
                                .w_full()
                                .child(icon(Lucide::FolderInput).size_8().text_color(color::muted_foreground()))
                                .child(
                                    div()
                                        .font_weight(FontWeight::MEDIUM)
                                        .text_color(color::muted_foreground())
                                        .child("No projects found"),
                                ),
                        )
                    })
                    .child(div().flex().flex_col().gap_5().w_full().children(rows))
            }
        };

        div()
            .flex()
            .flex_col()
            .w_full()
            .child(BreadcrumbSidebar::new(vec![Entry::link("Projects", Route::Projects)]))
            .child(card::page_shell(
                div()
                    .flex()
                    .flex_col()
                    .child(header)
                    // CardContent `px-6 py-8 border-t min-h-[60vh]`
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_4()
                            .px_6()
                            .py_8()
                            .border_t_1()
                            .border_color(color::border())
                            .min_h(window.viewport_size().height * 0.6)
                            .child(body),
                    ),
            ))
            .rounded(radius::xl())
    }
}
