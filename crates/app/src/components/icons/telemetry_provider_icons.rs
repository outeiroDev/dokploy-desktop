//! ≈ `components/icons/telemetry-provider-icons.tsx` (`telemetryProviderIcons`; `AwsIcon`
//! vén de `vault-provider-icons.tsx`). Os SVG están en `crates/app/assets/telemetry-provider-icons/`;
//! os que usan `currentColor` levan xa a cor `foreground` do tema escuro (`#fafafa`).

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use gpui_kit::*;

use crate::utils::session::image_from_bytes;

static ICONS: LazyLock<HashMap<&'static str, Arc<Image>>> = LazyLock::new(|| {
    let svg = |bytes: &[u8]| image_from_bytes(bytes.to_vec()).expect("svg");
    HashMap::from([
        ("loki", svg(include_bytes!("../../../assets/telemetry-provider-icons/loki.svg"))),
        (
            "prometheus_remote_write",
            svg(include_bytes!("../../../assets/telemetry-provider-icons/prometheus_remote_write.svg")),
        ),
        ("new_relic", svg(include_bytes!("../../../assets/telemetry-provider-icons/new_relic.svg"))),
        ("influxdb", svg(include_bytes!("../../../assets/telemetry-provider-icons/influxdb.svg"))),
        ("datadog", svg(include_bytes!("../../../assets/telemetry-provider-icons/datadog.svg"))),
        ("aws_cloudwatch", svg(include_bytes!("../../../assets/telemetry-provider-icons/aws_cloudwatch.svg"))),
        ("splunk_hec", svg(include_bytes!("../../../assets/telemetry-provider-icons/splunk_hec.svg"))),
        ("elasticsearch", svg(include_bytes!("../../../assets/telemetry-provider-icons/elasticsearch.svg"))),
        ("betterstack", svg(include_bytes!("../../../assets/telemetry-provider-icons/betterstack.svg"))),
    ])
});

/// `telemetryProviderIcons[providerType]` de tamaño `size` (`None` se o tipo non ten icona).
pub fn telemetry_provider_icon(provider_type: &str, size: Pixels) -> Option<Img> {
    ICONS
        .get(provider_type)
        .map(|image| img(image.clone()).size(size).flex_shrink_0().object_fit(ObjectFit::Contain))
}
