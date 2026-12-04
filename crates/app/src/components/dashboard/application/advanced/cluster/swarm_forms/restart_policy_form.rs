//! ≈ `swarm-forms/restart-policy-form.tsx` (`restartPolicySwarm`).

use super::{Field, ScalarSpec};

pub const SPEC: ScalarSpec = ScalarSpec {
    service_key: "restartPolicySwarm",
    fields: &[
        Field::Select {
            key: "Condition",
            label: "Condition",
            desc: "When to restart the container",
            placeholder: "Select restart condition",
            options: &[("none", "None"), ("on-failure", "On Failure"), ("any", "Any")],
        },
        Field::Number {
            key: "Delay",
            label: "Delay (nanoseconds)",
            desc: "Wait time between restart attempts",
            placeholder: "10000000000",
        },
        Field::Number {
            key: "MaxAttempts",
            label: "Max Attempts",
            desc: "Maximum number of restart attempts",
            placeholder: "3",
        },
        Field::Number {
            key: "Window",
            label: "Window (nanoseconds)",
            desc: "Time window to evaluate restart policy",
            placeholder: "10000000000",
        },
    ],
    success: "Restart policy updated successfully",
    error: "Error updating restart policy",
    save_label: "Save Restart Policy",
};
