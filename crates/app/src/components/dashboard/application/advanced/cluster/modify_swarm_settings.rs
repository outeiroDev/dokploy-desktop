//! ≈ `advanced/cluster/modify-swarm-settings.tsx`: diálogo "Swarm Settings" cun menú
//! á esquerda e o formulario do apartado escollido á dereita.

use gpui_kit::component::WindowExt as _;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::swarm_forms::{
    ScalarForm, endpoint_spec_form, health_check_form::HealthCheckForm, labels_form::LabelsForm,
    log_driver_form::LogDriverForm, mode_form::ModeForm, network_form::NetworkForm,
    placement_form::PlacementForm, restart_policy_form, rollback_config_form,
    stop_grace_period_form::StopGracePeriodForm, update_config_form,
};
use crate::components::dashboard::application::advanced::ServiceData;
use crate::components::dashboard::application::advanced::form;
use crate::components::shared::alert_block::{AlertType, alert_block};
use crate::components::ui::button::{Button, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};

/// `menuItems`: (id, label, description, docDescription).
const MENU: &[(&str, &str, &str, &str)] = &[
    (
        "health-check",
        "Health Check",
        "Configure health check settings",
        "Configure HEALTHCHECK to test a container's health. Determines if a container is healthy by running a command inside the container. Test, Interval, Timeout, StartPeriod, and Retries control health monitoring.",
    ),
    (
        "restart-policy",
        "Restart Policy",
        "Configure restart policy",
        "Configure the restart policy for containers in the service. Condition (none, on-failure, any), Delay (nanoseconds between restarts), MaxAttempts, and Window control restart behavior.",
    ),
    (
        "placement",
        "Placement",
        "Configure placement constraints",
        "Control which nodes service tasks can be scheduled on. Constraints (node.id==xyz), Preferences (spread.node.labels.zone), MaxReplicas, and Platforms specify task placement rules.",
    ),
    (
        "update-config",
        "Update Config",
        "Configure update strategy",
        "Configure how the service should be updated. Parallelism (tasks updated simultaneously), Delay, FailureAction (pause, continue, rollback), Monitor, MaxFailureRatio, and Order (stop-first, start-first) control updates.",
    ),
    (
        "rollback-config",
        "Rollback Config",
        "Configure rollback strategy",
        "Configure automated rollback on update failure. Uses same parameters as UpdateConfig: Parallelism, Delay, FailureAction, Monitor, MaxFailureRatio, and Order.",
    ),
    (
        "mode",
        "Mode",
        "Configure service mode",
        "Set service mode to either 'Replicated' with a specified number of tasks (Replicas), or 'Global' (one task per node).",
    ),
    (
        "network",
        "Network",
        "Configure network attachments",
        "Attach the service to one or more networks. Specify the network name (Target) and optional network aliases for service discovery.",
    ),
    (
        "labels",
        "Labels",
        "Configure service labels",
        "Add metadata to services using labels. Labels are key-value pairs (e.g., com.example.foo=bar) for organizing and filtering services.",
    ),
    (
        "stop-grace-period",
        "Stop Grace Period",
        "Configure stop grace period",
        "Time to wait before forcefully killing a container. Specified in nanoseconds (e.g., 10000000000 = 10 seconds). Allows containers to shutdown gracefully.",
    ),
    (
        "endpoint-spec",
        "Endpoint Spec",
        "Configure endpoint specification",
        "Configure endpoint mode for service discovery. Mode 'vip' (virtual IP - default) uses a single virtual IP. Mode 'dnsrr' (DNS round-robin) returns DNS entries for all tasks.",
    ),
    (
        "log-driver",
        "Log Driver",
        "Configure logging driver",
        "Set the logging driver and its options for the service containers. Use json-file with max-size and max-file to rotate logs and keep them from filling the disk.",
    ),
];

pub struct AddSwarmSettings {
    service: Entity<ServiceData>,
    active: usize,
    form: AnyView,
}

/// `<Button variant="secondary"><Settings /> Swarm Settings</Button>` que abre o diálogo.
pub fn trigger(service: Entity<ServiceData>) -> Button {
    Button::new("swarm-settings")
        .variant(Variant::Secondary)
        .on_click(move |_, window, cx| open(service.clone(), window, cx))
        .child(icon(Lucide::Settings).text_color(color::muted_foreground()))
        .child("Swarm Settings")
}

pub fn open(service: Entity<ServiceData>, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| AddSwarmSettings::new(service, window, cx));
    window.open_dialog(cx, move |dialog, window, _| {
        dialog
            .w(px(1152.))
            .title(form::dialog_title(
                "Swarm Settings",
                Some("Configure swarm settings for your service.".into()),
            ))
            .child(
                div()
                    .max_h(window.viewport_size().height * 0.85)
                    .child(view.clone()),
            )
    });
}

fn build_form(ix: usize, service: Entity<ServiceData>, window: &mut Window, cx: &mut App) -> AnyView {
    match MENU[ix].0 {
        "health-check" => cx.new(|cx| HealthCheckForm::new(service, window, cx)).into(),
        "restart-policy" => cx.new(|cx| ScalarForm::new(service, &restart_policy_form::SPEC, window, cx)).into(),
        "placement" => cx.new(|cx| PlacementForm::new(service, window, cx)).into(),
        "update-config" => cx.new(|cx| ScalarForm::new(service, &update_config_form::SPEC, window, cx)).into(),
        "rollback-config" => cx.new(|cx| ScalarForm::new(service, &rollback_config_form::SPEC, window, cx)).into(),
        "mode" => cx.new(|cx| ModeForm::new(service, window, cx)).into(),
        "network" => cx.new(|cx| NetworkForm::new(service, window, cx)).into(),
        "labels" => cx.new(|cx| LabelsForm::new(service, window, cx)).into(),
        "stop-grace-period" => cx.new(|cx| StopGracePeriodForm::new(service, window, cx)).into(),
        "endpoint-spec" => cx.new(|cx| ScalarForm::new(service, &endpoint_spec_form::SPEC, window, cx)).into(),
        _ => cx.new(|cx| LogDriverForm::new(service, window, cx)).into(),
    }
}

impl AddSwarmSettings {
    fn new(service: Entity<ServiceData>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let form = build_form(0, service.clone(), window, cx);
        Self {
            service,
            active: 0,
            form,
        }
    }

    fn select(&mut self, ix: usize, window: &mut Window, cx: &mut Context<Self>) {
        if ix == self.active {
            return;
        }
        self.active = ix;
        self.form = build_form(ix, self.service.clone(), window, cx);
        cx.notify();
    }
}

impl Render for AddSwarmSettings {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let height = window.viewport_size().height * 0.6;
        let items = MENU.iter().enumerate().map(|(ix, (_, label, desc, doc))| {
            let active = ix == self.active;
            let doc: &'static str = doc;
            div()
                .id(("swarm-menu", ix))
                .w_full()
                .px_3()
                .py_2()
                .rounded(radius::md())
                .text_sm()
                .cursor_pointer()
                .when(active, |el| el.bg(color::primary()).text_color(color::primary_foreground()))
                .when(!active, |el| el.hover(|s| s.bg(color::muted())))
                .tooltip(move |window, cx| Tooltip::new(doc).build(window, cx))
                .on_click(cx.listener(move |this, _, window, cx| this.select(ix, window, cx)))
                .child(div().font_weight(FontWeight::MEDIUM).child(*label))
                .child(div().text_xs().opacity(0.8).child(*desc))
        });
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(alert_block(
                AlertType::Info,
                "Changing settings such as placements may cause the logs/monitoring, backups and other features to be unavailable.",
            ))
            .child(
                div()
                    .flex()
                    .gap_4()
                    .h(height)
                    .py_4()
                    .child(
                        div()
                            .id("swarm-menu-list")
                            .w_64()
                            .flex_shrink_0()
                            .pr_4()
                            .border_r_1()
                            .border_color(color::border())
                            .overflow_y_scroll()
                            .child(div().flex().flex_col().gap_1().children(items)),
                    )
                    .child(
                        div()
                            .id("swarm-form")
                            .flex_1()
                            .min_w_0()
                            .overflow_y_scroll()
                            .child(self.form.clone()),
                    ),
            )
    }
}
