//! ≈ `components/shared/service-type-icon.tsx` (`ServiceTypeIcon`, `SERVICE_TYPE_OPTIONS`)
//! e as iconas propias das aplicacións/composes, que en Dokploy son un `<img src="data:...">`.

use std::cell::RefCell;
use std::collections::HashMap;
use std::sync::Arc;

use dokploy_api::schema::ServiceKind;
use gpui_kit::*;

use crate::components::icons::data_tools_icons::db_engine_icon;
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::radius;
use crate::utils::session::image_from_bytes;

/// `SERVICE_TYPE_OPTIONS`: (tipo, etiqueta), na mesma orde que en Dokploy.
pub const SERVICE_TYPE_OPTIONS: [(ServiceKind, &str); 8] = [
    (ServiceKind::Application, "Application"),
    (ServiceKind::Postgres, "PostgreSQL"),
    (ServiceKind::Mariadb, "MariaDB"),
    (ServiceKind::Mongo, "MongoDB"),
    (ServiceKind::Mysql, "MySQL"),
    (ServiceKind::Redis, "Redis"),
    (ServiceKind::Compose, "Compose"),
    (ServiceKind::Libsql, "Libsql"),
];

/// Icona do tipo de servizo: logo da BD, `Globe` (application) ou `CircuitBoard` (compose).
pub fn type_icon(kind: ServiceKind, size: Pixels) -> AnyElement {
    match kind {
        ServiceKind::Application => icon(Lucide::Globe).size(size).into_any_element(),
        ServiceKind::Compose => icon(Lucide::CircuitBoard).size(size).into_any_element(),
        db => db_engine_icon(db.router(), size)
            .map_or_else(|| div().size(size).into_any_element(), IntoElement::into_any_element),
    }
}

/// `<ServiceTypeIcon type icon />`: a icona propia ten prioridade sobre a do tipo.
pub fn service_type_icon(kind: ServiceKind, custom: Option<&str>, size: Pixels) -> AnyElement {
    match custom.and_then(data_url_image) {
        Some(image) => img(image)
            .size(size)
            .flex_shrink_0()
            .rounded(radius::sm())
            .object_fit(ObjectFit::Contain)
            .into_any_element(),
        None => type_icon(kind, size),
    }
}

thread_local! {
    /// As data URLs decodifícanse unha soa vez (as tarxetas repíntanse moito).
    static IMAGES: RefCell<HashMap<String, Option<Arc<Image>>>> = RefCell::new(HashMap::new());
}

/// Imaxe dunha data URL (`data:image/png;base64,...`). `None` se non se pode ler.
pub fn data_url_image(url: &str) -> Option<Arc<Image>> {
    IMAGES.with(|cache| {
        cache
            .borrow_mut()
            .entry(url.to_string())
            .or_insert_with(|| {
                let (_, payload) = url.strip_prefix("data:")?.split_once(";base64,")?;
                image_from_bytes(decode_base64(payload)?)
            })
            .clone()
    })
}

/// Base64 estándar (con ou sen `=`), ignorando espazos e saltos de liña.
pub fn decode_base64(input: &str) -> Option<Vec<u8>> {
    fn value(c: u8) -> Option<u32> {
        Some(match c {
            b'A'..=b'Z' => c - b'A',
            b'a'..=b'z' => c - b'a' + 26,
            b'0'..=b'9' => c - b'0' + 52,
            b'+' | b'-' => 62,
            b'/' | b'_' => 63,
            _ => return None,
        } as u32)
    }
    let mut out = Vec::with_capacity(input.len() * 3 / 4);
    let (mut acc, mut bits) = (0u32, 0u32);
    for c in input.bytes().filter(|c| !c.is_ascii_whitespace() && *c != b'=') {
        acc = (acc << 6) | value(c)?;
        bits += 6;
        if bits >= 8 {
            bits -= 8;
            out.push((acc >> bits) as u8);
        }
    }
    Some(out)
}

#[cfg(test)]
mod tests {
    use super::decode_base64;

    #[test]
    fn base64_roundtrip() {
        assert_eq!(decode_base64("aGVsbG8=").unwrap(), b"hello");
        assert_eq!(decode_base64("aGVs\nbG8").unwrap(), b"hello");
        assert!(decode_base64("a*b").is_none());
    }
}
