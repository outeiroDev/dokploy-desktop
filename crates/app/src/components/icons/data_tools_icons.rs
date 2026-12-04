//! ≈ `components/icons/data-tools-icons.tsx`: logos a cor dos motores de BD
//! (`DB_ENGINE_ICONS`). Os SVG están en `crates/app/assets/db-icons/`.

use std::collections::HashMap;
use std::sync::{Arc, LazyLock};

use gpui_kit::*;

use crate::utils::session::image_from_bytes;

static ICONS: LazyLock<HashMap<&'static str, Arc<Image>>> = LazyLock::new(|| {
    let svg = |bytes: &[u8]| image_from_bytes(bytes.to_vec()).expect("svg");
    HashMap::from([
        ("postgres", svg(include_bytes!("../../../assets/db-icons/postgres.svg"))),
        ("mariadb", svg(include_bytes!("../../../assets/db-icons/mariadb.svg"))),
        ("mysql", svg(include_bytes!("../../../assets/db-icons/mysql.svg"))),
        ("mongo", svg(include_bytes!("../../../assets/db-icons/mongo.svg"))),
        ("redis", svg(include_bytes!("../../../assets/db-icons/redis.svg"))),
        ("libsql", svg(include_bytes!("../../../assets/db-icons/libsql.svg"))),
    ])
});

/// `DB_ENGINE_ICONS[engine]`, de tamaño `size` (`h-5 w-5` = 20px).
pub fn db_engine_icon(engine: &str, size: Pixels) -> Option<Img> {
    ICONS
        .get(engine)
        .map(|image| img(image.clone()).size(size).flex_shrink_0().object_fit(ObjectFit::Contain))
}
