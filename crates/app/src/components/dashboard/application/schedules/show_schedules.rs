//! ≈ `components/dashboard/application/schedules/show-schedules.tsx`.

use std::collections::HashSet;
use std::rc::Rc;

use dokploy_api::routers::schedule;
use dokploy_api::schema::Schedule;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::handle_schedules::{self, Target};
use crate::components::dashboard::application::deployments::show_deployments;
use crate::components::shared::dialog_action;
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::{card, sonner};
use crate::globals::{color, radius};
use crate::utils::api;

pub struct ShowSchedules {
    target: Target,
    schedules: Option<Vec<Schedule>>,
    running: HashSet<String>,
    deleting: bool,
    _load: Option<Task<()>>,
}

impl ShowSchedules {
    pub fn new(target: Target, cx: &mut Context<Self>) -> Self {
        let mut this = Self {
            target,
            schedules: None,
            running: HashSet::new(),
            deleting: false,
            _load: None,
        };
        this.reload(cx);
        this
    }

    /// `refetchSchedules()` / `utils.schedule.list.invalidate()`
    pub fn reload(&mut self, cx: &mut Context<Self>) {
        let Target { id, schedule_type } = self.target.clone();
        let request = api::call(cx, move |c| async move { schedule::list(&c, &id, schedule_type).await });
        self._load = Some(cx.spawn(async move |this, cx| {
            let result = request.await;
            this.update(cx, |this, cx| {
                this.schedules = Some(result.unwrap_or_default());
                cx.notify();
            })
            .ok();
        }));
    }

    fn on_saved(&self, cx: &Context<Self>) -> crate::utils::Callback {
        let this = cx.entity().downgrade();
        Rc::new(move |_, cx| {
            this.update(cx, |this, cx| this.reload(cx)).ok();
        })
    }

    fn run_manually(&mut self, schedule_id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.running.insert(schedule_id.clone());
        cx.notify();
        let id = schedule_id.clone();
        let request = api::call(cx, move |c| async move { schedule::run_manually(&c, &id).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, _, cx| {
                match result {
                    Ok(r) if r.status.as_deref() == Some("error") => {
                        sonner::error("Schedule run failed, check the deployment logs", cx);
                    }
                    Ok(_) => {
                        sonner::success("Schedule run successfully", None, cx);
                    }
                    Err(_) => {
                        sonner::error("Error running schedule", cx);
                    }
                }
                this.running.remove(&schedule_id);
                this.reload(cx);
            })
            .ok();
        })
        .detach();
    }

    fn delete(&mut self, schedule_id: String, window: &mut Window, cx: &mut Context<Self>) {
        self.deleting = true;
        cx.notify();
        let request = api::call(cx, move |c| async move { schedule::delete(&c, &schedule_id).await });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, _, cx| {
                this.deleting = false;
                match result {
                    Ok(()) => {
                        sonner::success("Schedule deleted successfully", None, cx);
                        this.reload(cx);
                    }
                    Err(_) => {
                        sonner::error("Error deleting schedule", cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    /// `<HandleSchedules />` sen `scheduleId`: botón "Add Schedule".
    fn add_button(&self, id: &'static str, cx: &Context<Self>) -> Button {
        let (target, on_saved) = (self.target.clone(), self.on_saved(cx));
        Button::new(id)
            .on_click(move |_, window, cx| {
                handle_schedules::open(target.clone(), None, on_saved.clone(), window, cx)
            })
            .child(icon(Lucide::CirclePlus))
            .child("Add Schedule")
    }

    fn schedule_card(&self, ix: usize, s: &Schedule, cx: &Context<Self>) -> Div {
        let running = self.running.contains(&s.schedule_id);
        let this = cx.entity().downgrade();
        let id = s.schedule_id.clone();

        let deployments_button = {
            let (deployments, server_id, on_changed) =
                (s.deployments.clone(), s.effective_server_id(), self.on_saved(cx));
            Button::new(("schedule-logs", ix))
                .variant(Variant::Ghost)
                .size(Size::Icon)
                .on_click(move |_, window, cx| {
                    show_deployments::open(
                        "schedule",
                        deployments.clone(),
                        server_id.clone(),
                        on_changed.clone(),
                        window,
                        cx,
                    )
                })
                .child(icon(Lucide::ClipboardList))
        };
        let run_button = {
            let (this, id) = (this.clone(), id.clone());
            div()
                .id(("schedule-run-tip", ix))
                .tooltip(|window, cx| Tooltip::new("Run Manual Schedule").build(window, cx))
                .child(
                    Button::new(("schedule-run", ix))
                        .variant(Variant::Ghost)
                        .size(Size::Icon)
                        .disabled(running)
                        .on_click(move |_, window, cx| {
                            this.update(cx, |this, cx| this.run_manually(id.clone(), window, cx)).ok();
                        })
                        .child(icon(if running { Lucide::LoaderCircle } else { Lucide::Play })),
                )
        };
        let edit_button = {
            let (target, on_saved, id) = (self.target.clone(), self.on_saved(cx), id.clone());
            Button::new(("schedule-edit", ix))
                .variant(Variant::Ghost)
                .size(Size::Icon)
                .on_click(move |_, window, cx| {
                    handle_schedules::open(target.clone(), Some(id.clone()), on_saved.clone(), window, cx)
                })
                .child(icon(Lucide::SquarePen).size_3p5())
        };
        let delete_button = Button::new(("schedule-delete", ix))
            .variant(Variant::Ghost)
            .size(Size::Icon)
            .disabled(self.deleting)
            .on_click(move |_, window, cx| {
                let (this, id) = (this.clone(), id.clone());
                dialog_action::confirm_destructive(
                    window,
                    cx,
                    "Delete Schedule",
                    "Are you sure you want to delete this schedule?",
                    move |window, cx| {
                        this.update(cx, |this, cx| this.delete(id.clone(), window, cx)).ok();
                    },
                );
            })
            .child(crate::components::ui::icon::trash_2().text_color(color::primary()));

        let small_badge = |variant, text: String| badge(variant, text).text_size(px(10.)).px_1().py_0();
        let outline_mono = |text: String| {
            badge(BadgeVariant::Outline, text)
                .text_size(px(10.))
                .font_family("monospace")
        };

        div()
            .flex()
            .items_center()
            .justify_between()
            .gap_y_2()
            .w_full()
            .p_3()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .bg(color::alpha(color::muted(), 0.5))
            .child(
                div()
                    .flex()
                    .items_start()
                    .gap_3()
                    .min_w_0()
                    .child(
                        div()
                            .flex()
                            .flex_shrink_0()
                            .items_center()
                            .justify_center()
                            .size_9()
                            .rounded_full()
                            .bg(color::alpha(color::primary(), 0.05))
                            .child(icon(Lucide::Clock).text_color(color::alpha(color::primary(), 0.7))),
                    )
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1p5()
                            .min_w_0()
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .child(div().text_sm().font_weight(FontWeight::MEDIUM).child(s.name.clone()))
                                    .child(if s.enabled {
                                        small_badge(BadgeVariant::Default, "Enabled".into())
                                    } else {
                                        small_badge(BadgeVariant::Secondary, "Disabled".into())
                                    }),
                            )
                            .when_some(s.description.clone().filter(|d| !d.is_empty()), |el, d| {
                                el.child(
                                    div()
                                        .text_xs()
                                        .text_color(color::alpha(color::muted_foreground(), 0.7))
                                        .child(d),
                                )
                            })
                            .child(
                                div()
                                    .flex()
                                    .flex_wrap()
                                    .items_center()
                                    .gap_2()
                                    .text_sm()
                                    .text_color(color::muted_foreground())
                                    .child(outline_mono(format!("Cron: {}", s.cron_expression)))
                                    .when(!s.is_host(), |el| {
                                        el.child(
                                            div()
                                                .text_xs()
                                                .text_color(color::alpha(color::muted_foreground(), 0.5))
                                                .child("•"),
                                        )
                                        .child(outline_mono(s.shell_type.clone()))
                                    }),
                            )
                            .when(!s.command.is_empty(), |el| {
                                el.child(
                                    div()
                                        .flex()
                                        .items_start()
                                        .gap_2()
                                        .child(
                                            icon(Lucide::Terminal)
                                                .size_3p5()
                                                .mt_0p5()
                                                .text_color(color::alpha(color::muted_foreground(), 0.7)),
                                        )
                                        .child(
                                            div()
                                                .font_family("monospace")
                                                .text_size(px(10.))
                                                .text_color(color::alpha(color::muted_foreground(), 0.7))
                                                .child(s.command.clone()),
                                        ),
                                )
                            }),
                    ),
            )
            .child(
                div()
                    .flex()
                    .flex_shrink_0()
                    .items_center()
                    .gap_1p5()
                    .child(deployments_button)
                    .child(run_button)
                    .child(edit_button)
                    .child(delete_button),
            )
    }
}

impl Render for ShowSchedules {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let viewport = window.viewport_size();
        let has_schedules = self.schedules.as_ref().is_some_and(|s| !s.is_empty());

        let body = match &self.schedules {
            None => div()
                .flex()
                .gap_4()
                .w_full()
                .items_center()
                .justify_center()
                .min_h(viewport.height * 0.45)
                .text_color(color::alpha(color::muted_foreground(), 0.7))
                .child(icon(Lucide::LoaderCircle))
                .child(div().text_sm().child("Loading scheduled tasks...")),
            Some(list) if !list.is_empty() => {
                // `grid xl:grid-cols-2 gap-4`
                let cols = if f32::from(viewport.width) >= 1280. { 2 } else { 1 };
                let cards: Vec<Div> = list.iter().enumerate().map(|(ix, s)| self.schedule_card(ix, s, cx)).collect();
                let mut rows = Vec::new();
                let mut cards = cards.into_iter().peekable();
                while cards.peek().is_some() {
                    let row: Vec<Div> = cards.by_ref().take(cols).map(|c| div().flex_1().min_w_0().child(c)).collect();
                    rows.push(div().flex().gap_4().children(row));
                }
                div().flex().flex_col().gap_4().children(rows)
            }
            Some(_) => div()
                .flex()
                .flex_col()
                .gap_2()
                .items_center()
                .justify_center()
                .py_12()
                .child(icon(Lucide::Clock).size_8().mb_4().text_color(color::muted_foreground()))
                .child(
                    div()
                        .text_lg()
                        .font_weight(FontWeight::MEDIUM)
                        .text_color(color::muted_foreground())
                        .child("No scheduled tasks"),
                )
                .child(
                    div()
                        .text_sm()
                        .mt_1()
                        .text_color(color::muted_foreground())
                        .child("Create your first scheduled task to automate your workflows"),
                )
                .child(self.add_button("add-schedule-empty", cx)),
        };

        // `<Card className="bg-background h-full min-h-[50vh]">`
        card::card()
            .bg(color::background())
            .min_h(viewport.height * 0.5)
            .child(
                card::card_header()
                    .flex_row()
                    .flex_wrap()
                    .items_center()
                    .justify_between()
                    .gap_4()
                    .child(
                        div()
                            .flex()
                            .flex_col()
                            .gap_1()
                            .child(card::title_xl("Scheduled Tasks"))
                            .child(card::description(
                                "Schedule tasks to run automatically at specified intervals.",
                            )),
                    )
                    .when(has_schedules, |el| el.child(self.add_button("add-schedule", cx))),
            )
            .child(card::card_content().child(body))
    }
}
