//! ≈ `volume-backups/handle-volume-backups.tsx`: diálogo para crear ou editar un
//! volume backup (nome, cron, destino, volume, prefixo, retención e opcións).

use std::collections::HashMap;

use dokploy_api::routers::{compose, destination, mounts, volume_backups};
use dokploy_api::schema::volume_backup::{Destination, VolumeBackup, VolumeBackupInput};
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::compat_sst::select::SelectOption as Opt;
use crate::components::dashboard::application::domains::columns::icon_badge;
use crate::components::dashboard::application::domains::compose_services::{self, ComposeServices, api_message};
use crate::components::dashboard::application::schedules::handle_schedules::COMMON_CRON_EXPRESSIONS;
use crate::components::ui::badge::Variant as BadgeVariant;
use crate::components::ui::button::Button;
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::components::ui::switch::switch;
use crate::globals::color;
use crate::utils::{Callback, api};

/// `VOLUME_NAME_REGEX`: `^[a-zA-Z0-9][a-zA-Z0-9_.-]*$`
pub fn valid_volume_name(name: &str) -> bool {
    let mut chars = name.chars();
    chars.next().is_some_and(|c| c.is_ascii_alphanumeric())
        && chars.all(|c| c.is_ascii_alphanumeric() || matches!(c, '_' | '.' | '-'))
}

/// Props `id` + `volumeBackupType`.
#[derive(Clone)]
pub struct Target {
    pub id: String,
    /// `"application" | "compose" | "postgres" | ...`
    pub service_type: &'static str,
}

impl Target {
    fn wide(&self) -> bool {
        matches!(self.service_type, "application" | "compose")
    }
}

pub fn open(target: Target, volume_backup_id: Option<String>, on_saved: Callback, window: &mut Window, cx: &mut App) {
    let title = if volume_backup_id.is_some() { "Edit Volume Backup" } else { "Create Volume Backup" };
    let width = if target.wide() { px(672.) } else { px(512.) };
    let view = cx.new(|cx| HandleVolumeBackups::new(target, volume_backup_id, on_saved, window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .w(width)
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
                            .child("Create a volume backup to backup your volume to a destination"),
                    ),
            )
            .child(
                div()
                    .id("volume-backup-form-scroll")
                    .max_h(window.viewport_size().height * 0.75)
                    .overflow_y_scroll()
                    .child(view.clone()),
            )
    });
}

pub struct HandleVolumeBackups {
    target: Target,
    volume_backup_id: Option<String>,
    name: Entity<InputState>,
    cron: Entity<InputState>,
    preset: Entity<SelectState<Vec<Opt>>>,
    destinations: Vec<Destination>,
    destination: Entity<SelectState<Vec<Opt>>>,
    destination_id: Option<String>,
    services: Option<Entity<ComposeServices>>,
    /// `mounts.allNamedByApplicationId` / `compose.loadMountsByService`
    volumes: Entity<SelectState<Vec<String>>>,
    volume_count: usize,
    volume_name: Entity<InputState>,
    prefix: Entity<InputState>,
    keep_latest: Entity<InputState>,
    turn_off: bool,
    enabled: bool,
    errors: HashMap<&'static str, &'static str>,
    pending: bool,
    on_saved: Callback,
    _subscriptions: Vec<Subscription>,
}

impl HandleVolumeBackups {
    fn new(
        target: Target,
        volume_backup_id: Option<String>,
        on_saved: Callback,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let input = |placeholder: &'static str, window: &mut Window, cx: &mut Context<Self>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        let name = input("Daily Database Backup", window, cx);
        let cron = input("Custom cron expression (e.g., 0 0 * * *)", window, cx);
        let volume_name = input("my-volume-name", window, cx);
        let prefix = input("dokploy/", window, cx);
        let keep_latest = input("Leave empty to keep all", window, cx);
        let presets: Vec<Opt> = COMMON_CRON_EXPRESSIONS
            .iter()
            .map(|(label, value)| {
                let title = if *value == "custom" { label.to_string() } else { format!("{label} ({value})") };
                Opt::new(title, *value)
            })
            .collect();
        let preset = cx.new(|cx| SelectState::new(presets, None, window, cx));
        let destination = cx.new(|cx| SelectState::new(Vec::<Opt>::new(), None, window, cx));
        let volumes = cx.new(|cx| SelectState::new(Vec::<String>::new(), None, window, cx));
        let services = (target.service_type == "compose")
            .then(|| cx.new(|cx| ComposeServices::new(target.id.clone(), false, window, cx)));

        let mut subscriptions = vec![
            // `ScheduleFormField`: a predefinida enche a expresión (Custom a baleira)...
            cx.subscribe_in(&preset, window, |this, _, event: &SelectEvent<Vec<Opt>>, window, cx| {
                if let SelectEvent::Confirm(Some(value)) = event {
                    let next = if value == "custom" { String::new() } else { value.clone() };
                    this.cron.update(cx, |cron, cx| cron.set_value(next, window, cx));
                }
            }),
            // ...e escribir marca a que coincide, ou Custom.
            cx.subscribe_in(&cron, window, |this, cron, event: &InputEvent, window, cx| {
                if let InputEvent::Change = event {
                    let value = cron.read(cx).value().to_string();
                    let matched = COMMON_CRON_EXPRESSIONS
                        .iter()
                        .find(|(_, v)| *v == value)
                        .map_or("custom", |(_, v)| v)
                        .to_string();
                    this.preset.update(cx, |p, cx| p.set_selected_value(&matched, window, cx));
                }
            }),
            cx.subscribe(&destination, |this, _, event: &SelectEvent<Vec<Opt>>, cx| {
                let SelectEvent::Confirm(value) = event;
                this.destination_id = value.clone();
                cx.notify();
            }),
            // Escoller un volume enche "Volume Name" (é o mesmo campo en Dokploy).
            cx.subscribe_in(&volumes, window, |this, _, event: &SelectEvent<Vec<String>>, window, cx| {
                if let SelectEvent::Confirm(Some(value)) = event {
                    this.volume_name.update(cx, |i, cx| i.set_value(value.clone(), window, cx));
                }
            }),
        ];
        if let Some(services) = &services {
            subscriptions.push(cx.subscribe_in(
                services,
                window,
                |this, _, _: &compose_services::Changed, window, cx| this.load_compose_mounts(window, cx),
            ));
        }

        // `api.destination.all`
        let request = api::call(cx, |c| async move { destination::all_volume(&c).await });
        cx.spawn_in(window, async move |this, cx| {
            let list = request.await.unwrap_or_default();
            this.update_in(cx, |this, window, cx| {
                let options = list.iter().map(|d| Opt::new(d.name.clone(), d.destination_id.clone())).collect();
                let selected = this.destination_id.clone();
                this.destination.update(cx, |s, cx| {
                    s.set_items(options, window, cx);
                    if let Some(v) = &selected {
                        s.set_selected_value(v, window, cx);
                    }
                });
                this.destinations = list;
                cx.notify();
            })
            .ok();
        })
        .detach();

        // `api.mounts.allNamedByApplicationId`
        if target.service_type == "application" {
            let id = target.id.clone();
            let request = api::call(cx, move |c| async move { mounts::all_named_by_application_id(&c, &id).await });
            cx.spawn_in(window, async move |this, cx| {
                let list = request.await.unwrap_or_default();
                this.update_in(cx, |this, window, cx| this.set_volumes(list, window, cx)).ok();
            })
            .detach();
        }

        // `api.volumeBackups.one` → `form.reset(...)`
        if let Some(id) = volume_backup_id.clone() {
            let request = api::call(cx, move |c| async move { volume_backups::one(&c, &id).await });
            cx.spawn_in(window, async move |this, cx| {
                if let Ok(vb) = request.await {
                    this.update_in(cx, |this, window, cx| this.fill(vb, window, cx)).ok();
                }
            })
            .detach();
        }

        Self {
            target,
            volume_backup_id,
            name,
            cron,
            preset,
            destinations: Vec::new(),
            destination,
            destination_id: None,
            services,
            volumes,
            volume_count: 0,
            volume_name,
            prefix,
            keep_latest,
            turn_off: false,
            enabled: true,
            errors: HashMap::new(),
            pending: false,
            on_saved,
            _subscriptions: subscriptions,
        }
    }

    fn set_volumes(&mut self, list: Vec<dokploy_api::schema::volume_backup::NamedMount>, window: &mut Window, cx: &mut Context<Self>) {
        let names: Vec<String> = list.into_iter().filter_map(|m| m.name).collect();
        self.volume_count = names.len();
        let current = self.volume_name.read(cx).value().to_string();
        self.volumes.update(cx, |s, cx| {
            s.set_items(names, window, cx);
            s.set_selected_value(&current, window, cx);
        });
        cx.notify();
    }

    /// `api.compose.loadMountsByService({ composeId, serviceName })`
    fn load_compose_mounts(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let Some(services) = &self.services else { return };
        let service = services.read(cx).value().to_string();
        if service.is_empty() {
            return;
        }
        let id = self.target.id.clone();
        let request = api::call(cx, move |c| async move { compose::load_mounts_by_service(&c, &id, &service).await });
        cx.spawn_in(window, async move |this, cx| {
            let list = request.await.unwrap_or_default();
            this.update_in(cx, |this, window, cx| this.set_volumes(list, window, cx)).ok();
        })
        .detach();
    }

    fn fill(&mut self, vb: VolumeBackup, window: &mut Window, cx: &mut Context<Self>) {
        let set = |input: &Entity<InputState>, value: String, window: &mut Window, cx: &mut Context<Self>| {
            input.update(cx, |i, cx| i.set_value(value, window, cx));
        };
        set(&self.name, vb.name.clone(), window, cx);
        set(&self.cron, vb.cron_expression.clone(), window, cx);
        set(&self.volume_name, vb.volume_name.clone(), window, cx);
        set(&self.prefix, vb.prefix.clone(), window, cx);
        set(&self.keep_latest, vb.keep_latest_count.map(|n| n.to_string()).unwrap_or_default(), window, cx);
        self.turn_off = vb.turn_off;
        self.enabled = vb.enabled.unwrap_or(false);
        self.destination_id = Some(vb.destination_id.clone());
        let destination_id = vb.destination_id.clone();
        self.destination.update(cx, |s, cx| s.set_selected_value(&destination_id, window, cx));
        let volume = vb.volume_name.clone();
        self.volumes.update(cx, |s, cx| s.set_selected_value(&volume, window, cx));
        if let (Some(services), Some(name)) = (&self.services, vb.service_name.clone()) {
            services.update(cx, |s, cx| s.set_value(name, window, cx));
            self.load_compose_mounts(window, cx);
        }
        cx.notify();
    }

    fn value(input: &Entity<InputState>, cx: &App) -> String {
        input.read(cx).value().to_string()
    }

    fn submit(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let name = Self::value(&self.name, cx);
        let cron = Self::value(&self.cron, cx);
        let volume_name = Self::value(&self.volume_name, cx);
        let keep_raw = Self::value(&self.keep_latest, cx);
        let service_name = self.services.as_ref().map(|s| s.read(cx).value().to_string()).unwrap_or_default();

        self.errors.clear();
        if name.is_empty() {
            self.errors.insert("name", "Name is required");
        }
        if cron.is_empty() {
            self.errors.insert("cronExpression", "Cron expression is required");
        }
        if volume_name.is_empty() {
            self.errors.insert("volumeName", "Volume name is required");
        } else if !valid_volume_name(&volume_name) {
            self.errors.insert(
                "volumeName",
                "Invalid volume name. Use letters, numbers, '._-' and start with a letter/number.",
            );
        }
        // `keepLatestCountInput === "" ? null : Number(raw)`; só se aceptan díxitos.
        let keep_latest_count = match keep_raw.trim() {
            "" => None,
            raw => match raw.parse::<u32>() {
                Ok(n) if n >= 1 => Some(n),
                _ => {
                    self.errors.insert("keepLatestCount", "Must be at least 1");
                    None
                }
            },
        };
        if self.destination_id.as_deref().is_none_or(str::is_empty) {
            self.errors.insert("destinationId", "Destination required");
        }
        if self.target.service_type == "compose" && service_name.is_empty() {
            self.errors.insert("serviceName", "Service name is required");
        }
        if !self.errors.is_empty() {
            cx.notify();
            return;
        }

        let mut input = VolumeBackupInput {
            volume_backup_id: self.volume_backup_id.clone(),
            name,
            cron_expression: cron,
            volume_name,
            prefix: Self::value(&self.prefix, cx),
            keep_latest_count,
            turn_off: self.turn_off,
            enabled: self.enabled,
            service_type: self.target.service_type.into(),
            service_name,
            destination_id: self.destination_id.clone().unwrap_or_default(),
            owner: Default::default(),
        };
        input
            .owner
            .insert(format!("{}Id", self.target.service_type), self.target.id.clone());

        let editing = self.volume_backup_id.is_some();
        self.pending = true;
        cx.notify();
        let request = api::call(cx, move |c| async move {
            if editing {
                volume_backups::update(&c, &input).await
            } else {
                volume_backups::create(&c, &input).await
            }
        });
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| {
                this.pending = false;
                match result {
                    Ok(()) => {
                        let verb = if editing { "updated" } else { "created" };
                        sonner::success(format!("Volume backup {verb} successfully"), None, cx);
                        (this.on_saved)(window, cx);
                        window.close_dialog(cx);
                    }
                    Err(err) => {
                        sonner::error(api_message(&err), cx);
                    }
                }
                cx.notify();
            })
            .ok();
        })
        .detach();
    }

    fn field(
        &self,
        key: &str,
        label: impl IntoElement,
        control: impl IntoElement,
        description: Option<&'static str>,
    ) -> Div {
        div()
            .flex()
            .flex_col()
            .gap_2()
            .child(div().flex().items_center().gap_2().text_sm().font_weight(FontWeight::MEDIUM).child(label))
            .child(control)
            .when_some(description, |el, d| {
                el.child(div().text_sm().text_color(color::muted_foreground()).child(d))
            })
            .when_some(self.errors.get(key), |el, e| {
                el.child(div().text_sm().text_color(color::destructive()).child(*e))
            })
    }

    /// `FormLabel className="flex items-center gap-2"` cun `Switch` diante.
    fn switch_label(
        &self,
        id: &'static str,
        checked: bool,
        label: &'static str,
        toggle: impl Fn(&mut Self) + 'static,
        cx: &Context<Self>,
    ) -> Div {
        div()
            .flex()
            .items_center()
            .gap_2()
            .text_sm()
            .font_weight(FontWeight::MEDIUM)
            .child(switch(
                id,
                checked,
                false,
                cx.listener(move |this, _, _, cx| {
                    toggle(this);
                    cx.notify();
                }),
            ))
            .child(label)
    }
}

impl Render for HandleVolumeBackups {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let encrypted = self
            .destinations
            .iter()
            .find(|d| Some(&d.destination_id) == self.destination_id.as_ref())
            .is_some_and(|d| d.encryption_enabled);
        let volumes_description =
            "Choose the volume to backup. If you do not see the volume here, you can type the volume name manually";
        let volumes_select = |placeholder: &'static str| Select::new(&self.volumes).placeholder(placeholder);
        let editing = self.volume_backup_id.is_some();

        div()
            .flex()
            .flex_col()
            .gap_6()
            .pr_1()
            .child(self.field(
                "name",
                "Task Name",
                Input::new(&self.name).h_10(),
                Some("A descriptive name for your scheduled task"),
            ))
            .child(self.field(
                "cronExpression",
                div().flex().items_center().gap_2().child("Schedule").child(
                    div()
                        .id("vb-cron-info")
                        .child(icon(Lucide::Info).text_color(color::muted_foreground()))
                        .tooltip(|window, cx| {
                            Tooltip::new(
                                "Cron expression format: minute hour day month weekday\nExample: 0 0 * * * (daily at midnight)",
                            )
                            .build(window, cx)
                        }),
                ),
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(Select::new(&self.preset).placeholder("Select a predefined schedule"))
                    .child(Input::new(&self.cron).h_10()),
                Some("Choose a predefined schedule or enter a custom cron expression"),
            ))
            .child(self.field(
                "destinationId",
                div().flex().items_center().gap_2().child("Destination").when(encrypted, |el| {
                    el.child(icon_badge(BadgeVariant::Outline, Some(Lucide::Lock), "Encrypted"))
                }),
                Select::new(&self.destination).placeholder("Select a destination"),
                Some("Choose the backup destination where files will be stored"),
            ))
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
                .when(self.volume_count > 0, |el| {
                    el.child(self.field(
                        "volumes",
                        "Volumes",
                        volumes_select("Select a volume name"),
                        Some(volumes_description),
                    ))
                })
            })
            .when(self.target.service_type == "application", |el| {
                el.child(self.field(
                    "volumes",
                    "Volumes",
                    volumes_select(if self.volume_count > 0 { "Select a volume name" } else { "No volumes found" }),
                    Some(volumes_description),
                ))
            })
            .child(self.field(
                "volumeName",
                "Volume Name",
                Input::new(&self.volume_name).h_10(),
                Some("The name of the Docker volume to backup"),
            ))
            .child(self.field(
                "prefix",
                "Backup Prefix",
                Input::new(&self.prefix).h_10(),
                Some("Path in your bucket where backups are stored. Each service gets its own folder inside it."),
            ))
            .child(self.field(
                "keepLatestCount",
                "Keep Latest Backups",
                Input::new(&self.keep_latest).h_10(),
                Some("How many recent backups to keep. Empty means no cleanup."),
            ))
            .child(
                div()
                    .flex()
                    .flex_col()
                    .gap_2()
                    .child(self.switch_label(
                        "vb-turn-off",
                        self.turn_off,
                        "Turn Off Container During Backup",
                        |this| this.turn_off = !this.turn_off,
                        cx,
                    ))
                    .child(div().text_sm().text_color(rgb(0xffb900)).child(
                        "⚠️ The container will be temporarily stopped during backup to prevent file corruption. This ensures data integrity but may cause temporary service interruption.",
                    )),
            )
            .child(self.switch_label("vb-enabled", self.enabled, "Enabled", |this| this.enabled = !this.enabled, cx))
            .child(
                Button::new("submit-volume-backup")
                    .full_width()
                    .loading(self.pending)
                    .on_click(cx.listener(|this, _, window, cx| this.submit(window, cx)))
                    .child(if editing { "Update Volume Backup" } else { "Create Volume Backup" }),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::valid_volume_name;

    #[test]
    fn volume_name_regex() {
        assert!(valid_volume_name("my-volume_1.data"));
        assert!(!valid_volume_name("-vol"));
        assert!(!valid_volume_name(""));
        assert!(!valid_volume_name("a/b"));
    }
}
