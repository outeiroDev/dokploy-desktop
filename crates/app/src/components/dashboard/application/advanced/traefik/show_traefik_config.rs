//! ≈ `advanced/traefik/show-traefik-config.tsx`: o YAML de Traefik da aplicación (só
//! lectura) e o botón "Modify". Só con permiso `traefikFiles.read`.

use std::rc::Rc;

use dokploy_api::routers::application;
use gpui_kit::component::input::{Editor, EditorState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::update_traefik_config;
use crate::components::dashboard::application::advanced::ServiceData;
use crate::components::dashboard::application::advanced::form;
use crate::components::ui::button::Button;
use crate::components::ui::card;
use crate::components::ui::icon::Lucide;
use crate::globals::{color, radius};
use crate::utils::{api, session};

pub struct ShowTraefikConfig {
    service: Entity<ServiceData>,
    can_read: bool,
    can_write: bool,
    /// `None` = cargando; `Some(None)` = sen config.
    config: Option<Option<String>>,
    editor: Entity<EditorState>,
    _observe: Subscription,
    _load: Option<Task<()>>,
}

impl ShowTraefikConfig {
    pub fn new(service: Entity<ServiceData>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let permissions = &session::session(cx).read(cx).permissions;
        let (can_read, can_write) = (permissions.can("traefikFiles", "read"), permissions.can("traefikFiles", "write"));
        let editor = cx.new(|cx| {
            let mut state = EditorState::new(window, cx).language("yaml").line_number(true).soft_wrap(true);
            state.set_disabled(true, cx);
            state
        });
        // Redireccións e seguridade cambian a config: `readTraefikConfig.invalidate()`.
        let observe = cx.observe_in(&service, window, |this, _, window, cx| this.load(window, cx));
        let mut this = Self {
            service,
            can_read,
            can_write,
            config: None,
            editor,
            _observe: observe,
            _load: None,
        };
        this.load(window, cx);
        this
    }

    fn load(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if !self.can_read {
            return;
        }
        let id = self.service.read(cx).id.clone();
        let request = api::call(cx, move |c| async move { application::read_traefik_config(&c, &id).await });
        self._load = Some(cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                let config = result.ok().flatten().filter(|c| !c.is_empty());
                let text = config.clone().unwrap_or_else(|| "Empty".into());
                this.editor.update(cx, |e, cx| e.set_value(text, window, cx));
                this.config = Some(config);
                cx.notify();
            })
            .ok();
        }));
    }
}

impl Render for ShowTraefikConfig {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.can_read {
            return div().into_any_element();
        }
        let body = match &self.config {
            None => div()
                .flex()
                .flex_row()
                .gap_3()
                .items_center()
                .justify_center()
                .min_h(px(90.))
                .text_base()
                .text_color(color::muted_foreground())
                .child("Loading...")
                .child(form::spinner(px(24.)))
                .into_any_element(),
            Some(None) => form::empty_state(Lucide::File, "No traefik config detected", None).into_any_element(),
            Some(Some(config)) => {
                let lines = config.lines().count().max(1) as f32;
                let height = (lines * 20. + 16.).clamp(160., 560.);
                let (id, current) = (self.service.read(cx).id.clone(), config.clone());
                let this = cx.entity().downgrade();
                let on_saved: crate::utils::Callback = Rc::new(move |window, cx| {
                    this.update(cx, |this, cx| this.load(window, cx)).ok();
                });
                div()
                    .relative()
                    .flex()
                    .flex_col()
                    .pt_2()
                    .child(
                        div()
                            .h(px(height))
                            .rounded(radius::md())
                            .font_family("monospace")
                            .child(Editor::new(&self.editor).h_full()),
                    )
                    .when(self.can_write, |el| {
                        el.child(
                            div().absolute().top_6().right_6().child(
                                Button::new("modify-traefik-config")
                                    .on_click(move |_, window, cx| {
                                        update_traefik_config::open(
                                            id.clone(),
                                            current.clone(),
                                            on_saved.clone(),
                                            window,
                                            cx,
                                        )
                                    })
                                    .child("Modify"),
                            ),
                        )
                    })
                    .into_any_element()
            }
        };
        form::card()
            .child(card::card_header().flex_row().justify_between().child(form::header_text(
                "Traefik",
                "Modify the traefik config, in rare cases you may need to add specific config, be careful because modifying incorrectly can break traefik and your application",
            )))
            .child(card::card_content().flex().flex_col().gap_4().child(body))
            .into_any_element()
    }
}
