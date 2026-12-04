//! ≈ `components/dashboard/application/schedules/handle-schedules.tsx`: diálogo para
//! crear ou editar un schedule.
//! Nos schedules de compose leva ademais o selector de servizo (`compose.loadServices`).

use std::collections::HashMap;

use dokploy_api::routers::schedule;
use dokploy_api::schema::{Schedule, ScheduleInput, ScheduleType};
use gpui_kit::component::IndexPath;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Editor, EditorState, Input, InputEvent, InputState};
use gpui_kit::component::searchable_list::{SearchableGroup, SearchableVec};
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::switch::Switch;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::timezones::{TIMEZONES, timezone_label};
use crate::components::dashboard::application::domains::compose_services::ComposeServices;
use crate::components::ui::button::Button;
use crate::components::ui::icon::{Lucide, icon};
use crate::components::compat_sst::select::SelectOption as Opt;
use crate::components::compat_sst::sonner;
use crate::globals::color;
use crate::utils::api;

/// `commonCronExpressions`
pub const COMMON_CRON_EXPRESSIONS: &[(&str, &str)] = &[
    ("Every minute", "* * * * *"),
    ("Every hour", "0 * * * *"),
    ("Every day at midnight", "0 0 * * *"),
    ("Every Sunday at midnight", "0 0 * * 0"),
    ("Every month on the 1st at midnight", "0 0 1 * *"),
    ("Every 15 minutes", "*/15 * * * *"),
    ("Every weekday at midnight", "0 0 * * 1-5"),
    ("Custom", "custom"),
];

/// A que pertence o schedule (`id` + `scheduleType` das props de Dokploy).
#[derive(Clone)]
pub struct Target {
    pub id: String,
    pub schedule_type: ScheduleType,
}

type OnSaved = crate::utils::Callback;

pub struct HandleSchedules {
    target: Target,
    schedule_id: Option<String>,
    name: Entity<InputState>,
    description: Entity<InputState>,
    cron: Entity<InputState>,
    preset: Entity<SelectState<Vec<Opt>>>,
    timezone: Entity<SelectState<SearchableVec<SearchableGroup<Opt>>>>,
    timezone_value: Option<String>,
    shell: Entity<SelectState<Vec<Opt>>>,
    command: Entity<InputState>,
    script: Entity<EditorState>,
    enabled: bool,
    /// Só en compose: `serviceName`.
    services: Option<Entity<ComposeServices>>,
    errors: HashMap<&'static str, &'static str>,
    pending: bool,
    on_saved: OnSaved,
    _subscriptions: Vec<Subscription>,
}

/// Abre o diálogo. Con `schedule_id` carga o schedule e edítao.
pub fn open(target: Target, schedule_id: Option<String>, on_saved: OnSaved, window: &mut Window, cx: &mut App) {
    let host = target.schedule_type.is_host();
    let title = if schedule_id.is_some() { "Edit Schedule" } else { "Create Schedule" };
    let verb = if schedule_id.is_some() { "Manage" } else { "Create" };
    let view = cx.new(|cx| HandleSchedules::new(target, schedule_id, on_saved, window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .w(if host { px(672.) } else { px(512.) })
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child(title))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child(format!(
                                "{verb} a schedule to run a task at a specific time or interval."
                            )),
                    ),
            )
            .child(
                div()
                    .id("schedule-form-scroll")
                    .max_h(window.viewport_size().height * 0.75)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    });
}

impl HandleSchedules {
    fn new(
        target: Target,
        schedule_id: Option<String>,
        on_saved: OnSaved,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Daily Database Backup"));
        let description =
            cx.new(|cx| InputState::new(window, cx).placeholder("Backs up the database every day at midnight"));
        let cron =
            cx.new(|cx| InputState::new(window, cx).placeholder("Custom cron expression (e.g., 0 0 * * *)"));
        let command = cx.new(|cx| InputState::new(window, cx).placeholder("npm run backup"));
        let script = cx.new(|cx| {
            EditorState::new(window, cx)
                .language("bash")
                .line_number(true)
                .placeholder("# This is a comment\necho \"Hello, world!\"\n")
        });

        let presets: Vec<Opt> = COMMON_CRON_EXPRESSIONS
            .iter()
            .map(|(label, value)| {
                let title = if *value == "custom" {
                    label.to_string()
                } else {
                    format!("{label} ({value})")
                };
                Opt::new(title, *value)
            })
            .collect();
        let preset = cx.new(|cx| SelectState::new(presets, None, window, cx));

        let groups: Vec<SearchableGroup<Opt>> = TIMEZONES
            .iter()
            .map(|(region, zones)| {
                SearchableGroup::new(*region).items(
                    zones
                        .iter()
                        .map(|(label, value)| Opt::new(*value, *value).searchable(&format!("{region} {label}"))),
                )
            })
            .collect();
        let timezone = cx.new(|cx| SelectState::new(SearchableVec::new(groups), None, window, cx).searchable(true));

        let shells = vec![Opt::new("Bash", "bash"), Opt::new("Sh", "sh")];
        let shell = cx.new(|cx| SelectState::new(shells, Some(IndexPath::default().row(0)), window, cx));

        let services = (target.schedule_type == ScheduleType::Compose)
            .then(|| cx.new(|cx| ComposeServices::new(target.id.clone(), false, window, cx)));

        let mut subscriptions = vec![
            // Escoller unha predefinida enche a expresión (Custom a baleira).
            cx.subscribe_in(&preset, window, |this, _, event: &SelectEvent<Vec<Opt>>, window, cx| {
                if let SelectEvent::Confirm(Some(value)) = event {
                    let next = if value == "custom" { String::new() } else { value.clone() };
                    this.cron.update(cx, |cron, cx| cron.set_value(next, window, cx));
                }
            }),
            // Escribir unha expresión marca a predefinida que coincide, ou Custom.
            cx.subscribe_in(&cron, window, |this, cron, event: &InputEvent, window, cx| {
                if let InputEvent::Change = event {
                    let value = cron.read(cx).value().to_string();
                    let matched = COMMON_CRON_EXPRESSIONS
                        .iter()
                        .find(|(_, v)| *v == value)
                        .map_or("custom", |(_, v)| v)
                        .to_string();
                    this.preset
                        .update(cx, |preset, cx| preset.set_selected_value(&matched, window, cx));
                }
            }),
            cx.subscribe_in(
                &timezone,
                window,
                |this, _, event: &SelectEvent<SearchableVec<SearchableGroup<Opt>>>, _, cx| {
                    let SelectEvent::Confirm(value) = event;
                    this.timezone_value = value.clone();
                    cx.notify();
                },
            ),
        ];
        if let Some(services) = &services {
            subscriptions.push(cx.observe(services, |_, _, cx| cx.notify()));
        }

        if let Some(id) = schedule_id.clone() {
            let request = api::call(cx, move |c| async move { schedule::one(&c, &id).await });
            cx.spawn_in(window, async move |this, cx| {
                if let Ok(schedule) = request.await {
                    this.update_in(cx, |this, window, cx| this.fill(schedule, window, cx)).ok();
                }
            })
            .detach();
        }

        Self {
            target,
            schedule_id,
            name,
            description,
            cron,
            preset,
            timezone,
            timezone_value: None,
            shell,
            command,
            script,
            enabled: true,
            services,
            errors: HashMap::new(),
            pending: false,
            on_saved,
            _subscriptions: subscriptions,
        }
    }

    /// `form.reset(schedule)`
    fn fill(&mut self, s: Schedule, window: &mut Window, cx: &mut Context<Self>) {
        self.name.update(cx, |i, cx| i.set_value(s.name.clone(), window, cx));
        self.description
            .update(cx, |i, cx| i.set_value(s.description.clone().unwrap_or_default(), window, cx));
        self.cron.update(cx, |i, cx| i.set_value(s.cron_expression.clone(), window, cx));
        self.command.update(cx, |i, cx| i.set_value(s.command.clone(), window, cx));
        self.script
            .update(cx, |i, cx| i.set_value(s.script.clone().unwrap_or_default(), window, cx));
        let shell = s.shell_type.clone();
        self.shell.update(cx, |sel, cx| sel.set_selected_value(&shell, window, cx));
        if let Some(tz) = s.timezone.clone().filter(|t| !t.is_empty()) {
            self.timezone.update(cx, |sel, cx| sel.set_selected_value(&tz, window, cx));
            self.timezone_value = Some(tz);
        }
        self.enabled = s.enabled;
        if let (Some(services), Some(name)) = (&self.services, s.service_name.clone()) {
            services.update(cx, |sel, cx| sel.set_value(name, window, cx));
        }
        cx.notify();
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let value = |input: &Entity<InputState>, cx: &App| input.read(cx).value().to_string();
        let (name, description, cron, command) = (
            value(&self.name, cx),
            value(&self.description, cx),
            value(&self.cron, cx),
            value(&self.command, cx),
        );
        let script = self.script.read(cx).value().to_string();
        let host = self.target.schedule_type.is_host();
        let service_name = self.services.as_ref().map(|s| s.read(cx).value().to_string()).unwrap_or_default();

        self.errors.clear();
        if self.services.is_some() && service_name.is_empty() {
            self.errors.insert("serviceName", "Service name is required");
        }
        if name.trim().is_empty() {
            self.errors.insert("name", "Name is required");
        }
        if cron.trim().is_empty() {
            self.errors.insert("cronExpression", "Cron expression is required");
        }
        if host && script.is_empty() {
            self.errors.insert("script", "Script is required");
        }
        if !host && command.is_empty() {
            self.errors.insert("command", "Command is required");
        }
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }

        let Target { id, schedule_type } = self.target.clone();
        let input = ScheduleInput {
            schedule_id: self.schedule_id.clone(),
            name,
            description,
            cron_expression: cron,
            shell_type: self.shell.read(cx).selected_value().cloned().unwrap_or_else(|| "bash".into()),
            command,
            enabled: self.enabled,
            service_name,
            schedule_type: schedule_type.as_str().into(),
            script,
            timezone: self.timezone_value.clone(),
            application_id: (schedule_type == ScheduleType::Application).then(|| id.clone()),
            compose_id: (schedule_type == ScheduleType::Compose).then(|| id.clone()),
            server_id: (schedule_type == ScheduleType::Server).then(|| id.clone()),
        };
        let editing = self.schedule_id.is_some();
        self.pending = true;
        cx.notify();

        let request = api::call(cx, move |c| async move {
            if editing {
                schedule::update(&c, &input).await
            } else {
                schedule::create(&c, &input).await
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        let verb = if editing { "updated" } else { "created" };
                        sonner::success(format!("Schedule {verb} successfully"), window, cx);
                        (this.on_saved)(window, cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => sonner::error(err.to_string(), window, cx),
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn field(
        &self,
        key: &'static str,
        label: impl IntoElement,
        control: impl IntoElement,
        description: Option<&'static str>,
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child(label),
            )
            .child(control)
            .when_some(description, |el, d| {
                el.child(div().text_sm().text_color(color::muted_foreground()).child(d))
            })
            .when_some(self.errors.get(key), |el, e| {
                el.child(div().text_sm().text_color(color::destructive()).child(*e))
            })
    }
}

/// `<Info className="w-4 h-4 text-muted-foreground cursor-help" />` con tooltip.
fn info(id: &'static str, lines: &'static [&'static str]) -> Stateful<Div> {
    div()
        .id(id)
        .cursor_default()
        .child(icon(Lucide::Info).text_color(color::muted_foreground()))
        .tooltip(move |window, cx| Tooltip::new(lines.join("\n")).build(window, cx))
}

impl Render for HandleSchedules {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let host = self.target.schedule_type.is_host();
        let editing = self.schedule_id.is_some();
        let tz_label = timezone_label(self.timezone_value.as_deref());

        div()
            .flex()
            .flex_col()
            .gap_6()
            .pr_1()
            .when_some(self.services.clone(), |el, services| {
                el.child(
                    div()
                        .flex()
                        .flex_col()
                        .gap_2()
                        .w_full()
                        .child(services)
                        .when_some(self.errors.get("serviceName"), |el, e| {
                            el.child(div().text_sm().text_color(color::destructive()).child(*e))
                        }),
                )
            })
            .child(self.field(
                "name",
                "Task Name",
                Input::new(&self.name),
                Some("A descriptive name for your scheduled task"),
            ))
            .child(self.field(
                "description",
                "Description",
                Input::new(&self.description),
                Some("Optional description of what this schedule does"),
            ))
            .child(self.field(
                "cronExpression",
                div().flex().items_center().gap_2().child("Schedule").child(info(
                    "cron-info",
                    &[
                        "Cron expression format: minute hour day month weekday",
                        "Example: 0 0 * * * (daily at midnight)",
                    ],
                )),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(Select::new(&self.preset).placeholder("Select a predefined schedule"))
                    .child(Input::new(&self.cron)),
                Some("Choose a predefined schedule or enter a custom cron expression"),
            ))
            .child(self.field(
                "timezone",
                div().flex().items_center().gap_2().child("Timezone").child(info(
                    "tz-info",
                    &["Select a timezone for the schedule. If not specified, UTC will be used."],
                )),
                Select::new(&self.timezone)
                    .placeholder(tz_label)
                    .search_placeholder("Search timezone...")
                    .menu_max_h(px(288.)),
                Some("Optional: Choose a timezone for the schedule execution time"),
            ))
            .when(!host, |el| {
                el.child(self.field(
                    "shellType",
                    "Shell Type",
                    Select::new(&self.shell).placeholder("Select shell type"),
                    Some("Choose the shell to execute your command"),
                ))
                .child(self.field(
                    "command",
                    "Command",
                    Input::new(&self.command),
                    Some("The command to execute in your container"),
                ))
            })
            .when(host, |el| {
                el.child(self.field("script", "Script", Editor::new(&self.script).h(px(384.)), None))
            })
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_2()
                    .text_sm()
                    .font_weight(FontWeight::MEDIUM)
                    .child(
                        Switch::new("schedule-enabled")
                            .checked(self.enabled)
                            .on_click(cx.listener(|this, checked: &bool, _, cx| {
                                this.enabled = *checked;
                                cx.notify();
                            })),
                    )
                    .child("Enabled"),
            )
            .child(
                Button::new("submit-schedule")
                    .full_width()
                    .loading(self.pending)
                    .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                    .child(if editing { "Update Schedule" } else { "Create Schedule" }),
            )
    }
}
