//! ≈ `components/dashboard/<db>/update-<db>.tsx`: o lapis da cabeceira e o diálogo
//! "Modify <Db>" (nome e descrición).

use dokploy_api::schema::ServiceKind;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{InputState, Textarea, TextareaState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use serde_json::{Map, Value};

use super::database::{self, DatabaseSpec, DatabaseStore};
use super::form;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::api;

/// `<Button variant="ghost" size="icon" className="group hover:bg-blue-500/10">` co `PenBox`.
pub fn trigger(kind: ServiceKind, id: String) -> Button {
    Button::new("update-database")
        .variant(Variant::Ghost)
        .size(Size::Icon)
        .on_click(move |_, window, cx| open(kind, &id, window, cx))
        .child(icon(Lucide::SquarePen).size_3p5().text_color(color::primary()))
}

pub struct UpdateDatabase {
    store: Entity<DatabaseStore>,
    spec: &'static DatabaseSpec,
    name: Entity<InputState>,
    description: Entity<TextareaState>,
    name_error: bool,
    error: Option<SharedString>,
    pending: bool,
}

fn open(kind: ServiceKind, id: &str, window: &mut Window, cx: &mut App) {
    let store = DatabaseStore::get(kind, id, cx);
    let spec = database::spec(kind);
    let data = store.read(cx).data.clone().unwrap_or_default();
    let view = cx.new(|cx| {
        let name = cx.new(|cx| {
            InputState::new(window, cx)
                .placeholder("Vandelay Industries")
                .default_value(data.name.clone())
        });
        let description = cx.new(|cx| {
            TextareaState::new(window, cx)
                .placeholder("Description about your project...")
                .rows(3)
                .default_value(data.description.clone().unwrap_or_default())
        });
        UpdateDatabase {
            store,
            spec,
            name,
            description,
            name_error: false,
            error: None,
            pending: false,
        }
    });
    window.open_dialog(cx, move |dialog, _, _| {
        dialog
            .w(px(512.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(spec.update_title))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child(spec.update_description),
                    ),
            )
            .child(view.clone())
    });
}

impl UpdateDatabase {
    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = form::value(&self.name, cx);
        self.name_error = name.is_empty();
        if self.name_error {
            cx.notify();
            return;
        }
        let description = self.description.read(cx).value().to_string();
        let (kind, id) = {
            let s = self.store.read(cx);
            (s.kind, s.id.clone())
        };
        self.pending = true;
        self.error = None;
        cx.notify();
        let mut fields = Map::new();
        fields.insert("name".into(), Value::String(name));
        fields.insert("description".into(), Value::String(description));
        let request = api::call(cx, move |c| async move { database::update(&c, kind, &id, fields).await });
        let spec = self.spec;
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        sonner::success(spec.update_success, None, cx);
                        this.store.update(cx, |s, cx| s.reload(cx));
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        this.error = Some(format!("{err:#}").into());
                        sonner::error(spec.update_error, cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }
}

impl Render for UpdateDatabase {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .flex()
            .flex_col()
            .gap_4()
            .when_some(self.error.clone(), |el, e| el.child(alert_block(AlertType::Error, e)))
            .child(form::item(
                form::label("Name"),
                form::input(&self.name),
                None,
                self.name_error.then(|| "Name is required".into()),
            ))
            .child(form::item(
                form::label("Description"),
                Textarea::new(&self.description)
                    .min_h(px(64.))
                    .rounded(radius::lg())
                    .border_color(color::input())
                    .bg(color::alpha(color::input(), 0.3))
                    .text_sm(),
                None,
                None,
            ))
            .child(
                div().flex().justify_end().child(
                    Button::new("submit-update-database")
                        .loading(self.pending)
                        .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                        .child("Update"),
                ),
            )
    }
}
