//! ≈ `components/dashboard/docker/images/show-images.tsx`

use dokploy_api::routers::docker_image;
use dokploy_api::schema::docker::Image;
use gpui_kit::component::input::{InputEvent, InputState};
use gpui_kit::*;

use crate::components::dashboard::docker::cell;
use crate::components::shared::{dialog_action, json_dialog};
use crate::components::ui::badge::{Variant as Badge, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon, trash_2};
use crate::components::ui::table::{self, Column, TableState, Width, parse_size};
use crate::components::ui::card;
use crate::components::ui::input;
use crate::globals::color;
use crate::utils::api;

const COLUMNS: [Column; 6] = [
    Column::new("Repository", Width::Flex(1.6)),
    Column::new("Tag", Width::Flex(0.8)),
    Column::new("Image ID", Width::Flex(0.9)),
    Column::new("Size", Width::Fixed(110.)),
    Column::new("Created", Width::Fixed(140.)),
    Column::plain("Actions", Width::Fixed(110.)).right(),
];

/// `FORCE_HINT_REGEX`: o erro de Docker que indica que hai que forzar o borrado.
fn needs_force(message: &str) -> bool {
    let m = message.to_lowercase();
    m.contains("must be forced") || m.contains("image is being used") || m.contains("referenced in multiple repositories")
}

/// `getReference`: `repo:tag` ou o ID se non ten nome.
fn reference(image: &Image) -> String {
    if image.repository != "<none>" && image.tag != "<none>" {
        format!("{}:{}", image.repository, image.tag)
    } else {
        image.id.clone()
    }
}

pub struct ShowImages {
    server_id: Option<String>,
    images: Option<Vec<Image>>,
    search: Entity<InputState>,
    table: TableState,
    _input: Subscription,
}

impl ShowImages {
    pub fn new(server_id: Option<String>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let search = input::state("Search by repository, tag or id...", window, cx);
        let _input = cx.subscribe_in(&search, window, |this, _, ev: &InputEvent, _, cx| {
            if matches!(ev, InputEvent::Change) {
                this.table.page = 0;
                cx.notify();
            }
        });
        let mut this = Self {
            server_id,
            images: None,
            search,
            table: TableState::new(Some((0, false)), 10),
            _input,
        };
        this.load(cx);
        this
    }

    fn load(&mut self, cx: &mut Context<Self>) {
        let server = self.server_id.clone();
        let request = api::call(cx, move |c| async move { docker_image::get_images(&c, server.as_deref()).await });
        cx.spawn(async move |this, cx| {
            let list = request.await.unwrap_or_default();
            this.update(cx, |this, cx| {
                this.images = Some(list);
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn delete(&self, image: Image, force: bool, window: &mut Window, cx: &mut Context<Self>) {
        let server = self.server_id.clone();
        let this = cx.entity().downgrade();
        let img = image.clone();
        let request = api::call(cx, move |c| async move {
            docker_image::remove_image(&c, &img, force, server.as_deref()).await
        });
        window
            .spawn(cx, async move |cx| {
                let result = request.await;
                cx.update(|window, cx| match result {
                    Ok(()) => {
                        dialog_action::success(window, cx, "Image deleted");
                        this.update(cx, |this, cx| this.load(cx)).ok();
                    }
                    Err(err) => {
                        let message = format!("{err:#}");
                        if !force && needs_force(&message) {
                            // AlertDialog "Image is in use" → forzar.
                            dialog_action::confirm(
                                window,
                                cx,
                                "Image is in use",
                                format!(
                                    "{message} Do you want to force the deletion? This may affect containers still using this image."
                                ),
                                move |window, cx| {
                                    let image = image.clone();
                                    this.update(cx, |this, cx| this.delete(image, true, window, cx)).ok();
                                },
                            );
                        } else {
                            dialog_action::error(window, cx, "Error deleting image", message);
                        }
                    }
                })
                .ok();
            })
            .detach();
    }

    fn rows(&self, cx: &App) -> Vec<Image> {
        let q = self.search.read(cx).value().to_lowercase();
        let mut rows: Vec<Image> = self
            .images
            .iter()
            .flatten()
            .filter(|i| {
                q.trim().is_empty()
                    || i.repository.to_lowercase().contains(&q)
                    || i.tag.to_lowercase().contains(&q)
                    || i.id.to_lowercase().contains(&q)
            })
            .cloned()
            .collect();
        self.table.sort(&mut rows, |col, a, b| match col {
            0 => a.repository.cmp(&b.repository),
            1 => a.tag.cmp(&b.tag),
            2 => a.id.cmp(&b.id),
            3 => parse_size(&a.size).total_cmp(&parse_size(&b.size)),
            _ => a.created_at.cmp(&b.created_at),
        });
        rows
    }
}

impl Render for ShowImages {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match &self.images {
            None => card::loading(px(400.)).into_any_element(),
            Some(list) if list.is_empty() => card::empty(
                Lucide::Layers,
                "No images found",
                "Docker images pulled or built on this server will appear here.",
                px(400.),
            )
            .into_any_element(),
            Some(_) => {
                let rows = self.rows(cx);
                let len = rows.len();
                let range = self.table.range(len);
                let count = range.len();
                let body: Vec<AnyElement> = if rows.is_empty() {
                    vec![table::message_row("No images match your filters.").into_any_element()]
                } else {
                    rows[range]
                        .iter()
                        .enumerate()
                        .map(|(i, image)| {
                            let (view_ref, del_ref, del_image) = (reference(image), reference(image), image.clone());
                            let server = self.server_id.clone();
                            let actions = div()
                                .flex()
                                .items_center()
                                .justify_end()
                                .gap_3()
                                .child(
                                    Button::new(("image-config", i))
                                        .variant(Variant::Ghost)
                                        .size(Size::IconSm)
                                        .on_click(move |_, window, cx| {
                                            let (r, s) = (view_ref.clone(), server.clone());
                                            let desc = format!("docker image inspect output for \"{r}\"");
                                            let load = api::call(cx, move |c| async move {
                                                docker_image::get_image_config(&c, &r, s.as_deref()).await
                                            });
                                            json_dialog::open(window, cx, "Image Config", desc, load);
                                        })
                                        .child(icon(Lucide::Eye)),
                                )
                                .child(
                                    Button::new(("image-delete", i))
                                        .variant(Variant::Ghost)
                                        .size(Size::IconSm)
                                        .on_click(cx.listener(move |_, _, window, cx| {
                                            let image = del_image.clone();
                                            let this = cx.entity().downgrade();
                                            dialog_action::confirm(
                                                window,
                                                cx,
                                                "Delete image",
                                                format!(
                                                    "The image \"{del_ref}\" will be removed from Docker. This action cannot be undone."
                                                ),
                                                move |window, cx| {
                                                    let image = image.clone();
                                                    this.update(cx, |this, cx| this.delete(image, false, window, cx)).ok();
                                                },
                                            );
                                        }))
                                        .child(trash_2().text_color(color::destructive())),
                                );
                            table::data_row(
                                ("image", i),
                                &COLUMNS,
                                vec![
                                    cell::truncate(image.repository.clone())
                                        .font_weight(FontWeight::MEDIUM)
                                        .into_any_element(),
                                    badge(Badge::Outline, image.tag.clone()).into_any_element(),
                                    cell::mono(image.id.clone(), cx).into_any_element(),
                                    cell::muted(image.size.clone()).into_any_element(),
                                    cell::muted(image.created_since.clone()).into_any_element(),
                                    actions.into_any_element(),
                                ],
                                i + 1 == count,
                            )
                            .into_any_element()
                        })
                        .collect()
                };
                let this = cx.entity().downgrade();
                let header = table::sortable_header(&COLUMNS, {
                    let this = this.clone();
                    move |col, _, cx| {
                        this.update(cx, |this, cx| {
                            this.table.toggle_sort(*col);
                            cx.notify();
                        })
                        .ok();
                    }
                });
                div()
                    .flex()
                    .flex_col()
                    .gap_4()
                    .child(div().flex().child(input::input(&self.search, px(320.))))
                    .child(table::data_table(header, body))
                    .children(table::pagination("images", self.table, len, move |page, _, cx| {
                        this.update(cx, |this, cx| {
                            this.table.page = *page;
                            cx.notify();
                        })
                        .ok();
                    }))
                    .into_any_element()
            }
        };

        card::outer().child(
            card::inner()
                .child(card::header_with_action(
                    card::icon_title(Lucide::Layers, "Images"),
                    card::description("Manage the Docker images of the selected server."),
                    None,
                ))
                .child(card::content_bordered().child(content)),
        )
    }
}
