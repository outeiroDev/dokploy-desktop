//! ≈ `swarm-forms/endpoint-spec-form.tsx` (`endpointSpecSwarm`).

use super::{Field, ScalarSpec};

pub const SPEC: ScalarSpec = ScalarSpec {
    service_key: "endpointSpecSwarm",
    fields: &[Field::Select {
        key: "Mode",
        label: "Mode",
        desc: "Endpoint mode (vip or dnsrr)",
        placeholder: "Select endpoint mode",
        options: &[("vip", "VIP (Virtual IP)"), ("dnsrr", "DNS Round Robin")],
    }],
    success: "Endpoint spec updated successfully",
    error: "Error updating endpoint spec",
    save_label: "Save Endpoint Spec",
};
