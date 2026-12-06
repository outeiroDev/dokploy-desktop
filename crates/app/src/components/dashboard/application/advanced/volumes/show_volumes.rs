//! ≈ `advanced/volumes/show-volumes.tsx`: volumes/mounts do servizo (application, compose
//! e bases de datos). Respecta os permisos `volume.read|create|delete`.

use dokploy_api::routers::mount;
use dokploy_api::schema::mount::Mount;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::{add_volumes, update_volume};
use crate::components::dashboard::application::advanced::{ServiceData, reload};
use crate::components::dashboard::shared::layout;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::shared::dialog_action;
use crate::components::ui::card;
use crate::components::ui::icon::Lucide;
use crate::globals::color;
use crate::utils::api::OnError;
use crate::utils::{api, session};

pub struct ShowVolumes {
    service: Entity<ServiceData>,
    can_read: bool,
    can_create: bool,
    can_delete: bool,
    removing: bool,
    _observe: Subscription,
}

/// `line-clamp-10`
fn clamp_lines(text: &str, lines: usize) -> String {
    let mut out: Vec<&str> = text.lines().take(lines).collect();
    if text.lines().count() > lines
        && let Some(last) = out.pop()
    {
        return format!("{}\n{last}…", out.join("\n"));
    }
    out.join("\n")
}

impl ShowVolumes {
    pub fn new(service: Entity<ServiceData>, cx: &mut Context<Self>) -> Self {
        let permissions = &session::session(cx).read(cx).permissions;
        let (can_read, can_create, can_delete) = (
            permissions.can("volume", "read"),
            permissions.can("volume", "create"),
            permissions.can("volume", "delete"),
        );
        let observe = cx.observe(&service, |_, _, cx| cx.notify());
        Self {
            service,
            can_read,
            can_create,
            can_delete,
            removing: false,
            _observe: observe,
        }
    }

    fn delete(&mut self, mount_id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.removing = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { mount::remove(&c, &mount_id).await });
        api::mutate(
            request,
            "Volume deleted successfully",
            OnError::Toast("Error deleting volume"),
            window,
            cx,
            |this, _, _, cx| {
                this.removing = false;
                reload(&this.service, cx);
            },
        );
    }

    fn row(&self, ix: usize, m: &Mount, cx: &Context<Self>) -> Div {
        let mut details = vec![layout::detail("Mount Type", m.r#type.to_uppercase())];
        match m.r#type.as_str() {
            "volume" => details.push(layout::detail("Volume Name", m.volume_name.clone().unwrap_or_default())),
            "file" => details.push(
                div()
                    .flex()
                    .flex_col()
                    .gap_1()
                    .max_w(px(320.))
                    .child(div().font_weight(FontWeight::MEDIUM).child("Content"))
                    .child(
                        div()
                            .text_sm()
                            .text_color(color::muted_foreground())
                            .child(clamp_lines(m.content.as_deref().unwrap_or_default(), 10)),
                    ),
            ),
            "bind" => details.push(layout::detail("Host Path", m.host_path.clone().unwrap_or_default())),
            _ => {}
        }
        if m.r#type == "file" {
            details.push(layout::detail("File Path", m.file_path.clone().unwrap_or_default()));
        }
        details.push(layout::detail("Mount Path", m.mount_path.clone()));

        let (service, id, mount_type) = (self.service.clone(), m.mount_id.clone(), m.r#type.clone());
        let this = cx.entity().downgrade();
        let delete_id = m.mount_id.clone();
        let mut actions = div().flex().flex_row().gap_1();
        if self.can_create {
            actions = actions.child(layout::edit_button(("volume-edit", ix)).on_click(move |_, window, cx| {
                update_volume::open(service.clone(), id.clone(), mount_type.clone(), window, cx)
            }));
        }
        if self.can_delete {
            actions = actions.child(layout::delete_button(("volume-delete", ix)).loading(self.removing).on_click(
                move |_, window, cx| {
                    let (this, id) = (this.clone(), delete_id.clone());
                    dialog_action::confirm(
                        window,
                        cx,
                        "Delete Volume",
                        "Are you sure you want to delete this volume?",
                        move |window, cx| {
                            this.update(cx, |this, cx| this.delete(id.clone(), window, cx)).ok();
                        },
                    );
                },
            ));
        }
        layout::list_row(details, actions)
    }
}

impl Render for ShowVolumes {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.can_read {
            return div().into_any_element();
        }
        let list: Option<Vec<Mount>> = self
            .service
            .read(cx)
            .list_value("mounts")
            .map(|v| serde_json::from_value(v).unwrap_or_default());
        let has_mounts = list.as_ref().is_some_and(|l| !l.is_empty());
        let can_create = self.can_create;

        let body = match &list {
            Some(l) if l.is_empty() => layout::empty_state(
                Lucide::Package,
                "No volumes/mounts configured",
                can_create.then(|| add_volumes::trigger("add-volume-empty", self.service.clone()).into_any_element()),
            ),
            _ => div()
                .flex()
                .flex_col()
                .pt_2()
                .gap_4()
                .child(alert_block(
                    AlertType::Warning,
                    "Please remember to click Redeploy after adding, editing, or deleting a mount to apply the changes.",
                ))
                .child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_6()
                        .children(list.iter().flatten().enumerate().map(|(ix, m)| self.row(ix, m, cx))),
                ),
        };

        layout::card()
            .child(
                card::card_header()
                    .flex_row()
                    .flex_wrap()
                    .justify_between()
                    .gap_4()
                    .child(layout::header_text(
                        "Volumes",
                        "If you want to persist data in this service use the following config to setup the volumes",
                    ))
                    .when(can_create && has_mounts, |el| {
                        el.child(add_volumes::trigger("add-volume", self.service.clone()))
                    }),
            )
            .child(card::card_content().flex().flex_col().gap_4().child(body))
            .into_any_element()
    }
}
