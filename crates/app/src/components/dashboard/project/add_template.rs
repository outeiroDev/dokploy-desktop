//! ≈ `components/dashboard/project/add-template.tsx`: "Create from Template"
//! (catálogo de templates, busca, etiquetas, marcadores, vista detallada/iconas e
//! confirmación co servidor antes de `compose.deployTemplate`).

use std::time::Duration;

use dokploy_api::routers::compose::{self, DeployTemplate, TemplateMetadata};
use dokploy_api::routers::user;
use dokploy_api::schema::ServerOption;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::popover::Popover;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::project::server_choice::{self, HasServerChoice, ServerChoice};
use crate::components::dashboard::projects::handle_project::OnSaved;
use crate::components::dashboard::shared::form_select::FormSelect;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::shared::skipped_domains_toast::warn_skipped_domains;
use crate::components::ui::badge::{self, Variant as BadgeVariant};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{dialog, form, sonner};
use crate::globals::{color, radius};
use crate::utils::{api, remote_image, session, storage};

const TEMPLATE_BASE_URL_KEY: &str = "dokploy_template_base_url";
const DEFAULT_BASE_URL: &str = "https://templates.dokploy.com/";

#[derive(Clone, Copy, PartialEq, Eq)]
enum ViewMode {
    Detailed,
    Icon,
}

pub struct AddTemplate {
    environment_id: String,
    query: Entity<InputState>,
    base_url: Entity<InputState>,
    tag_search: Entity<InputState>,
    templates: Option<Result<Vec<TemplateMetadata>, SharedString>>,
    tags: Option<Vec<String>>,
    selected_tags: Vec<String>,
    bookmarks: Option<Vec<String>>,
    bookmarks_only: bool,
    view_mode: ViewMode,
    on_created: OnSaved,
    _subs: Vec<Subscription>,
    _debounce: Option<Task<()>>,
}

/// `DialogContent className="sm:max-w-[90vw] p-0"`
pub fn open(environment_id: String, _project_name: String, on_created: OnSaved, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| AddTemplate::new(environment_id, on_created, window, cx));
    let width = window.viewport_size().width * 0.9;
    window.open_dialog(cx, move |dialog, _, _| dialog.w(width).p_0().child(view.clone()));
}

impl AddTemplate {
    fn new(environment_id: String, on_created: OnSaved, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let saved = storage::get(TEMPLATE_BASE_URL_KEY).unwrap_or_default();
        let query = cx.new(|cx| InputState::new(window, cx).placeholder("Search Template"));
        let base_url = cx.new(|cx| InputState::new(window, cx).placeholder("Base URL (optional)").default_value(saved));
        let tag_search = cx.new(|cx| InputState::new(window, cx).placeholder("Search tag..."));
        let images = remote_image::store(cx);
        let subs = vec![
            cx.subscribe(&query, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }),
            cx.subscribe(&tag_search, |_, _, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    cx.notify();
                }
            }),
            // A base URL gárdase e volve cargar o catálogo (cun pequeno debounce).
            cx.subscribe(&base_url, |this, input, e: &InputEvent, cx| {
                if matches!(e, InputEvent::Change) {
                    let value = input.read(cx).value().to_string();
                    storage::set(TEMPLATE_BASE_URL_KEY, &value);
                    this._debounce = Some(cx.spawn(async move |this, cx| {
                        cx.background_executor().timer(Duration::from_millis(400)).await;
                        this.update(cx, |this, cx| this.load(cx)).ok();
                    }));
                }
            }),
            cx.observe(&images, |_, _, cx| cx.notify()),
        ];
        let mut this = Self {
            environment_id,
            query,
            base_url,
            tag_search,
            templates: None,
            tags: None,
            selected_tags: Vec::new(),
            bookmarks: None,
            bookmarks_only: false,
            view_mode: ViewMode::Detailed,
            on_created,
            _subs: subs,
            _debounce: None,
        };
        this.load(cx);
        this
    }

    fn custom_base_url(&self, cx: &App) -> Option<String> {
        let value = self.base_url.read(cx).value().trim().to_string();
        (!value.is_empty()).then_some(value)
    }

    /// `compose.templates`, `compose.getTags`, `user.getBookmarkedTemplates`.
    fn load(&mut self, cx: &mut Context<Self>) {
        self.templates = None;
        self.tags = None;
        cx.notify();
        let base = self.custom_base_url(cx);
        let request = api::call(cx, move |c| async move {
            let templates = compose::templates(&c, base.as_deref()).await;
            let tags = compose::get_tags(&c, base.as_deref()).await.unwrap_or_default();
            let bookmarks = user::get_bookmarked_templates(&c).await.unwrap_or_default();
            Ok((templates, tags, bookmarks))
        });
        cx.spawn(async move |this, cx| {
            let Ok((templates, tags, bookmarks)) = request.await else { return };
            this.update(cx, |this, cx| {
                this.templates = Some(templates.map_err(|e| api::error_message(&anyhow::Error::from(e)).into()));
                this.tags = Some(tags);
                this.bookmarks = Some(bookmarks);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn toggle_bookmark(&mut self, id: String, cx: &mut Context<Self>) {
        // Actualización optimista, coma o `onMutate` de Dokploy.
        let previous = self.bookmarks.clone();
        if let Some(list) = &mut self.bookmarks {
            if let Some(pos) = list.iter().position(|b| *b == id) {
                list.remove(pos);
            } else {
                list.push(id.clone());
            }
        }
        cx.notify();
        let request = api::call(cx, move |c| async move { user::toggle_template_bookmark(&c, &id).await });
        cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                match result {
                    Ok(true) => {
                        sonner::success("Added to bookmarks", None, cx);
                    }
                    Ok(false) => {
                        sonner::success("Removed from bookmarks", None, cx);
                    }
                    Err(_) => {
                        this.bookmarks = previous;
                        sonner::error("Failed to update bookmark", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn filtered(&self, cx: &App) -> Vec<TemplateMetadata> {
        let query = self.query.read(cx).value().to_lowercase();
        let bookmarks = self.bookmarks.clone().unwrap_or_default();
        match &self.templates {
            Some(Ok(list)) => list
                .iter()
                .filter(|t| {
                    (self.selected_tags.is_empty() || t.tags.iter().any(|tag| self.selected_tags.contains(tag)))
                        && (query.is_empty()
                            || t.name.to_lowercase().contains(&query)
                            || t.description.to_lowercase().contains(&query))
                        && (!self.bookmarks_only || bookmarks.contains(&t.id))
                })
                .cloned()
                .collect(),
            _ => Vec::new(),
        }
    }

    fn tag_popover(&self, cx: &mut Context<Self>) -> Popover {
        let label = match (&self.tags, self.selected_tags.len()) {
            (None, _) => "Loading....".to_string(),
            (_, 0) => "Select tag".to_string(),
            (_, n) => format!("Selected {n} tags"),
        };
        let this = cx.entity().downgrade();
        let search = self.tag_search.clone();
        Popover::new("template-tags")
            .anchor(Anchor::TopLeft)
            .trigger(
                Button::new("template-tags-trigger")
                    .variant(Variant::Outline)
                    .w(px(200.))
                    .justify_between()
                    .bg(color::input())
                    .child(label)
                    .child(div().ml_2().opacity(0.5).child(icon(Lucide::ChevronsUpDown))),
            )
            .p_0()
            .w(px(288.))
            .content(move |_, _, cx| {
                let Some(this) = this.upgrade() else { return div() };
                let (tags, selected) = {
                    let t = this.read(cx);
                    (t.tags.clone(), t.selected_tags.clone())
                };
                let query = search.read(cx).value().to_lowercase();
                let tags: Vec<String> = tags
                    .unwrap_or_default()
                    .into_iter()
                    .filter(|t| t.to_lowercase().contains(&query))
                    .collect();
                let empty = tags.is_empty();
                let rows = tags.into_iter().enumerate().map(|(i, tag)| {
                    let checked = selected.contains(&tag);
                    let this = this.clone();
                    let label = tag.clone();
                    div()
                        .id(("template-tag", i))
                        .flex()
                        .items_center()
                        .px_2()
                        .py_1p5()
                        .rounded(radius::sm())
                        .text_sm()
                        .cursor_pointer()
                        .hover(|s| s.bg(color::secondary()))
                        .on_click(move |_, _, cx| {
                            let tag = tag.clone();
                            this.update(cx, |t, cx| {
                                if let Some(pos) = t.selected_tags.iter().position(|s| *s == tag) {
                                    t.selected_tags.remove(pos);
                                } else {
                                    t.selected_tags.push(tag);
                                }
                                cx.notify();
                            });
                        })
                        .child(div().flex_1().child(label))
                        .child(div().opacity(if checked { 1. } else { 0. }).child(icon(Lucide::Check)))
                });
                div()
                    .flex()
                    .flex_col()
                    .w_full()
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_2()
                            .px_3()
                            .border_b_1()
                            .border_color(color::border())
                            .child(icon(Lucide::Search).opacity(0.5))
                            .child(Input::new(&search).appearance(false).h_9().text_sm()),
                    )
                    .child(
                        div()
                            .id("template-tags-list")
                            .max_h(px(384.))
                            .overflow_y_scroll()
                            .p_1()
                            .when(empty, |el| el.child(div().py_6().text_center().text_sm().child("No tags found.")))
                            .children(rows),
                    )
            })
    }

    fn template_card(&self, ix: usize, t: &TemplateMetadata, base: &str, cx: &mut Context<Self>) -> AnyElement {
        let detailed = self.view_mode == ViewMode::Detailed;
        let bookmarked = self.bookmarks.as_ref().is_some_and(|b| b.contains(&t.id));
        let logo_url = format!("{}/blueprints/{}/{}", base, t.id, t.logo);
        let logo_size = if detailed { px(96.) } else { px(64.) };
        let logo = match remote_image::get(&logo_url, cx) {
            Some(image) => img(image).size(logo_size).object_fit(ObjectFit::Contain).into_any_element(),
            None => div().size(logo_size).into_any_element(),
        };
        let tags = t.tags.iter().take(6).map(|tag| badge::badge(BadgeVariant::Green, tag.clone()).text_size(px(10.)).px_2());
        let extra = t.tags.len().saturating_sub(6);
        let id = t.id.clone();
        let link = |id: &'static str, glyph: Lucide, url: Option<String>| {
            url.map(|url| {
                div()
                    .id(id)
                    .cursor_pointer()
                    .text_color(color::muted_foreground())
                    .hover(|s| s.text_color(color::foreground()))
                    .on_click(move |_, _, cx| cx.open_url(&url))
                    .child(icon(glyph).size_5())
            })
        };
        let (template, environment_id, base_url, on_created) = (
            t.clone(),
            self.environment_id.clone(),
            self.custom_base_url(cx),
            self.on_created.clone(),
        );
        let create = Button::new(("create-template", ix))
            .variant(Variant::Secondary)
            .size(Size::Sm)
            .on_click(move |_, window, cx| {
                confirm_create(
                    template.clone(),
                    environment_id.clone(),
                    base_url.clone(),
                    on_created.clone(),
                    window,
                    cx,
                )
            })
            .child("Create");

        div()
            .id(("template", ix))
            .relative()
            .flex()
            .flex_col()
            .h(if detailed { px(400.) } else { px(200.) })
            .border_1()
            .border_color(color::border())
            .rounded(radius::lg())
            .overflow_hidden()
            .child(
                div().absolute().top_2().left_2().child(
                    Button::new(("bookmark", ix))
                        .variant(Variant::Ghost)
                        .size(Size::IconSm)
                        .size_8()
                        .bg(color::alpha(color::background(), 0.8))
                        .on_click(cx.listener(move |this, _, _, cx| {
                            cx.stop_propagation();
                            this.toggle_bookmark(id.clone(), cx);
                        }))
                        .child(icon(Lucide::Bookmark).when(bookmarked, |i| i.text_color(rgb(0xfacc15)))),
                ),
            )
            .child(div().absolute().top_2().right_2().child(badge::blue(t.version.clone())))
            .child(
                div()
                    .flex_none()
                    .flex()
                    .flex_col()
                    .items_center()
                    .gap_4()
                    .p_6()
                    .pb_3()
                    .bg(color::alpha(color::muted(), 0.3))
                    .when(detailed, |el| el.border_b_1().border_color(color::border()))
                    .child(logo)
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .items_center()
                            .gap_2()
                            .child(div().text_sm().font_weight(FontWeight::MEDIUM).line_clamp(1).child(t.name.clone()))
                            .when(detailed && !t.tags.is_empty(), |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .flex_wrap()
                                        .justify_center()
                                        .gap_1p5()
                                        .children(tags)
                                        .when(extra > 0, |el| {
                                            el.child(
                                                badge::badge(BadgeVariant::Green, format!("+{extra}"))
                                                    .text_size(px(10.))
                                                    .px_2(),
                                            )
                                        }),
                                )
                            }),
                    ),
            )
            .when(detailed, |el| {
                el.child(
                    div()
                        .id(("template-description", ix))
                        .min_h_0()
                        .flex_1()
                        .overflow_y_scroll()
                        .p_6()
                        .text_sm()
                        .text_color(color::muted_foreground())
                        .child(t.description.clone()),
                )
            })
            .child(
                div()
                    .flex_none()
                    .px_6()
                    .py_3()
                    .mt_auto()
                    .flex()
                    .items_center()
                    .when(detailed, |el| {
                        el.justify_between()
                            .bg(color::alpha(color::muted(), 0.3))
                            .border_t_1()
                            .border_color(color::border())
                            .child(
                                div()
                                    .flex()
                                    .gap_2()
                                    .children(link("template-github", Lucide::Github, t.links.github.clone()))
                                    .children(link("template-website", Lucide::Globe, t.links.website.clone()))
                                    .children(link("template-docs", Lucide::BookText, t.links.docs.clone())),
                            )
                    })
                    .when(!detailed, |el| el.justify_center())
                    .child(create),
            )
            .into_any_element()
    }
}

impl Render for AddTemplate {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let width = f32::from(viewport.width);
        let detailed = self.view_mode == ViewMode::Detailed;
        let base = self
            .custom_base_url(cx)
            .unwrap_or_else(|| DEFAULT_BASE_URL.to_string());

        let header = div()
            .flex()
            .flex_col()
            .gap_6()
            .p_6()
            .border_b_1()
            .border_color(color::border())
            .bg(color::background())
            .child(
                div()
                    .flex()
                    .gap_6()
                    .when(width >= 1024., |el| el.items_center().justify_between())
                    .when(width < 1024., |el| el.flex_col())
                    .child(dialog::header(
                        "Create from Template",
                        Some("Create an open source application from a template".into()),
                    ))
                    .child(
                        div()
                            .flex()
                            .items_center()
                            .gap_4()
                            .child(div().w(px(240.)).child(Input::new(&self.query).h_10()))
                            .child(div().w(px(300.)).child(Input::new(&self.base_url).h_10()))
                            .child(self.tag_popover(cx))
                            .child(
                                Button::new("bookmarks-only")
                                    .variant(if self.bookmarks_only { Variant::Default } else { Variant::Outline })
                                    .size(Size::IconSm)
                                    .disabled(self.bookmarks.is_none())
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.bookmarks_only = !this.bookmarks_only;
                                        cx.notify();
                                    }))
                                    .child(icon(Lucide::Bookmark)),
                            )
                            .child(
                                Button::new("view-mode")
                                    .size(Size::IconSm)
                                    .on_click(cx.listener(|this, _, _, cx| {
                                        this.view_mode = match this.view_mode {
                                            ViewMode::Detailed => ViewMode::Icon,
                                            ViewMode::Icon => ViewMode::Detailed,
                                        };
                                        cx.notify();
                                    }))
                                    .child(icon(if detailed { Lucide::LayoutGrid } else { Lucide::List })),
                            ),
                    ),
            )
            .when(!self.selected_tags.is_empty(), |el| {
                el.child(div().flex().flex_wrap().justify_end().gap_2().children(
                    self.selected_tags.iter().enumerate().map(|(i, tag)| {
                        let tag2 = tag.clone();
                        div()
                            .id(("selected-tag", i))
                            .cursor_pointer()
                            .on_click(cx.listener(move |this, _, _, cx| {
                                this.selected_tags.retain(|t| *t != tag2);
                                cx.notify();
                            }))
                            .child(badge::badge(BadgeVariant::Secondary, format!("{tag} ×")))
                    }),
                ))
            });

        let templates = self.filtered(cx);
        let body = match &self.templates {
            None => div()
                .flex()
                .items_center()
                .justify_center()
                .gap_4()
                .min_h(viewport.height * 0.6)
                .child(icon(Lucide::LoaderCircle).size_8().text_color(color::muted_foreground()))
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(color::muted_foreground())
                        .child("Loading templates..."),
                ),
            Some(Err(message)) => div().child(alert_block(AlertType::Error, message.clone()).mb_4()),
            Some(Ok(_)) if templates.is_empty() => div()
                .flex()
                .flex_col()
                .items_center()
                .justify_center()
                .gap_2()
                .min_h(viewport.height * 0.5)
                .child(icon(Lucide::Search).size_6().text_color(color::muted_foreground()))
                .child(
                    div()
                        .text_xl()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(color::muted_foreground())
                        .child(if self.bookmarks_only {
                            "No bookmarked templates found"
                        } else {
                            "No templates found"
                        }),
                )
                .when(self.bookmarks_only, |el| {
                    el.child(
                        div()
                            .text_sm()
                            .text_color(color::muted_foreground())
                            .child("Click the bookmark icon on templates to add them to bookmarks"),
                    )
                }),
            Some(Ok(_)) => {
                // `grid-cols-1 sm:2 lg:3 xl:4 2xl:5` (detallada) / `1 sm:2 lg:4 xl:5 2xl:6` (iconas)
                let cols = match (width, detailed) {
                    (w, true) if w >= 1536. => 5,
                    (w, true) if w >= 1280. => 4,
                    (w, true) if w >= 1024. => 3,
                    (w, false) if w >= 1536. => 6,
                    (w, false) if w >= 1280. => 5,
                    (w, false) if w >= 1024. => 4,
                    (w, _) if w >= 640. => 2,
                    _ => 1,
                };
                let base = base.trim_end_matches('/').to_string();
                let rows: Vec<Div> = templates
                    .chunks(cols)
                    .enumerate()
                    .map(|(r, chunk)| {
                        let mut cells: Vec<AnyElement> = chunk
                            .iter()
                            .enumerate()
                            .map(|(c, t)| {
                                div()
                                    .flex_1()
                                    .min_w_0()
                                    .child(self.template_card(r * cols + c, t, &base, cx))
                                    .into_any_element()
                            })
                            .collect();
                        while cells.len() < cols {
                            cells.push(div().flex_1().min_w_0().into_any_element());
                        }
                        div().flex().gap_6().children(cells)
                    })
                    .collect();
                div().flex().flex_col().gap_6().children(rows)
            }
        };

        div()
            .flex()
            .flex_col()
            .child(header)
            .child(
                div()
                    .id("templates-scroll")
                    .h(viewport.height * 0.98 - px(128.) - px(140.))
                    .overflow_y_scroll()
                    .child(div().p_6().child(body)),
            )
    }
}

/// `AlertDialog` "Are you absolutely sure?" co servidor opcional.
struct ConfirmTemplate {
    template: TemplateMetadata,
    environment_id: String,
    base_url: Option<String>,
    server: Entity<FormSelect>,
    has_servers: bool,
    pending: bool,
    on_created: OnSaved,
}

impl HasServerChoice for ConfirmTemplate {
    fn set_servers(&mut self, servers: Vec<ServerOption>, _show_local: bool, cx: &mut Context<Self>) {
        self.has_servers = !servers.is_empty();
        cx.notify();
    }
}

fn confirm_create(
    template: TemplateMetadata,
    environment_id: String,
    base_url: Option<String>,
    on_created: OnSaved,
    window: &mut Window,
    cx: &mut App,
) {
    let view = cx.new(|cx| ConfirmTemplate {
        template,
        environment_id,
        base_url,
        server: ServerChoice::load(true, window, cx),
        has_servers: false,
        pending: false,
        on_created,
    });
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(512.))
            .close_button(false)
            .title(div().text_lg().font_weight(FontWeight::MEDIUM).child("Are you absolutely sure?"))
            .child(view.clone())
    });
}

impl ConfirmTemplate {
    fn confirm(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.pending {
            return;
        }
        self.pending = true;
        let name = self.template.name.clone();
        let input = DeployTemplate {
            environment_id: self.environment_id.clone(),
            server_id: server_choice::server_id(&self.server, cx),
            id: self.template.id.clone(),
            base_url: self.base_url.clone(),
        };
        let toast = sonner::loading("Setting up...", cx);
        let on_created = self.on_created.clone();
        // Pecha a confirmación; o resultado chega como toast.
        window.close_dialog(cx);
        let request = api::call(cx, move |c| async move { compose::deploy_template(&c, &input).await });
        window
            .spawn(cx, async move |cx| {
                let result = request.await;
                cx.update(|window, cx| match result {
                    Ok(skipped) => {
                        sonner::resolve(toast, sonner::Kind::Success, format!("{name} template created successfully"), cx);
                        // Pecha o catálogo (`setOpen(false)`).
                        window.close_dialog(cx);
                        on_created(window, cx);
                        warn_skipped_domains(&skipped, cx);
                    }
                    Err(_) => sonner::resolve(
                        toast,
                        sonner::Kind::Error,
                        format!("An error occurred deploying {name} template"),
                        cx,
                    ),
                })
                .ok();
            })
            .detach();
    }
}

impl Render for ConfirmTemplate {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let is_cloud = session::session(cx).read(cx).is_cloud;
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(div().text_sm().text_color(color::muted_foreground()).child(format!(
                "This will create an application from the {} template and add it to your project.",
                self.template.name
            )))
            .when(self.has_servers, |el| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .child(
                            form::label_with_help(
                                "template-server-help",
                                format!("Select a Server {}", if is_cloud { "" } else { "(Optional)" }),
                                "If no server is selected, the application will be deployed on the server where the user is logged in.",
                            )
                            .pb_2()
                            .pt_3p5(),
                        )
                        .child(self.server.clone()),
                )
            })
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap_2()
                    .child(
                        Button::new("cancel-template")
                            .variant(Variant::Outline)
                            .on_click(|_, window, cx| window.close_dialog(cx))
                            .child("Cancel"),
                    )
                    .child(
                        Button::new("confirm-template")
                            .disabled(self.pending)
                            .on_click(cx.listener(|this, _, window, cx| this.confirm(window, cx)))
                            .child("Confirm"),
                    ),
            )
    }
}
