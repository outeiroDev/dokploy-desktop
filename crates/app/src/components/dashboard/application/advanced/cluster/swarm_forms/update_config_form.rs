//! ≈ `swarm-forms/update-config-form.tsx` (`updateConfigSwarm`).

use super::{Field, ScalarSpec};

pub const SPEC: ScalarSpec = ScalarSpec {
    service_key: "updateConfigSwarm",
    fields: &[
        Field::Number {
            key: "Parallelism",
            label: "Parallelism",
            desc: "Number of tasks to update simultaneously",
            placeholder: "1",
        },
        Field::Number {
            key: "Delay",
            label: "Delay (nanoseconds)",
            desc: "Delay between task updates",
            placeholder: "10000000000",
        },
        Field::Select {
            key: "FailureAction",
            label: "Failure Action",
            desc: "Action on update failure",
            placeholder: "Select failure action",
            options: &[("pause", "Pause"), ("continue", "Continue"), ("rollback", "Rollback")],
        },
        Field::Number {
            key: "Monitor",
            label: "Monitor (nanoseconds)",
            desc: "Duration to monitor for failure after update",
            placeholder: "10000000000",
        },
        Field::Number {
            key: "MaxFailureRatio",
            label: "Max Failure Ratio",
            desc: "Maximum failure ratio tolerated (0-1)",
            placeholder: "0.1",
        },
        Field::Select {
            key: "Order",
            label: "Order",
            desc: "Update order strategy",
            placeholder: "Select order",
            options: &[("stop-first", "Stop First"), ("start-first", "Start First")],
        },
    ],
    success: "Update config updated successfully",
    error: "Error updating update config",
    save_label: "Save Update Config",
};
