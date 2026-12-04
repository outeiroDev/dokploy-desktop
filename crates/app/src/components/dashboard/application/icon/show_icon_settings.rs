//! ≈ `components/dashboard/application/icon/show-icon-settings.tsx`: icona do servizo
//! (data URL gardada en `icon`) e o diálogo "Change Icon" (logos de simple-icons ou
//! un ficheiro propio JPG/PNG/SVG de ata 2 MB).

use std::path::PathBuf;
use std::sync::{Arc, LazyLock};

use base64::Engine as _;
use dokploy_api::schema::ServiceKind;
use gpui_kit::component::WindowExt as _;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::bundled_icons::{BUNDLED_ICONS, BundledIcon};
use crate::components::dashboard::application::form;
use crate::components::ui::button::{Button, Size, Variant};
use crate::components::ui::icon::{Lucide, icon};
use crate::components::ui::sonner;
use crate::globals::{color, radius};
use crate::utils::session::image_from_bytes;
use crate::utils::{Callback, api};

/// `svgToDataUrl(icon)`: o SVG do logo coa súa cor.
fn icon_svg(icon: &BundledIcon) -> String {
    format!(
        r##"<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 24 24" fill="#{}"><path d="{}"/></svg>"##,
        icon.hex, icon.path
    )
}

fn data_url(mime: &str, bytes: &[u8]) -> String {
    format!("data:{mime};base64,{}", base64::engine::general_purpose::STANDARD.encode(bytes))
}

/// Imaxes dos logos, xeradas unha vez.
static BUNDLED_IMAGES: LazyLock<Vec<Option<Arc<Image>>>> = LazyLock::new(|| {
    BUNDLED_ICONS
        .iter()
        .map(|i| image_from_bytes(icon_svg(i).into_bytes()))
        .collect()
});

/// Decodifica a data URL de `icon` (`data:image/...;base64,...`).
pub fn image_from_data_url(url: &str) -> Option<Arc<Image>> {
    let (meta, data) = url.strip_prefix("data:")?.split_once(',')?;
    let bytes = if meta.ends_with(";base64") {
        base64::engine::general_purpose::STANDARD.decode(data.trim()).ok()?
    } else {
        data.as_bytes().to_vec()
    };
    image_from_bytes(bytes)
}

/// `sanitizeSvg`: quita `<script>`, `<foreignObject>` e os atributos `on*` (DOMPurify en Dokploy).
fn sanitize_svg(text: &str) -> Option<String> {
    if !text.contains("<svg") {
        return None;
    }
    let script = regex::Regex::new(r"(?is)<(script|foreignObject)\b.*?</(script|foreignObject)\s*>").ok()?;
    let handlers = regex::Regex::new(r#"(?i)\s+on[a-z]+\s*=\s*("[^"]*"|'[^']*'|[^\s>]+)"#).ok()?;
    let js_href = regex::Regex::new(r#"(?i)(href\s*=\s*["'])\s*javascript:[^"']*"#).ok()?;
    let clean = script.replace_all(text, "");
    let clean = handlers.replace_all(&clean, "");
    let clean = js_href.replace_all(&clean, "$1#");
    Some(data_url("image/svg+xml", clean.as_bytes()))
}

/// O botón da cabeceira: a icona (ou `GlobeIcon`/`CircuitBoard`) cun lapis ao pasar o rato.
pub fn trigger(
    id: impl Into<ElementId>,
    image: Option<Arc<Image>>,
    kind: ServiceKind,
    on_click: impl Fn(&ClickEvent, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let fallback = if kind == ServiceKind::Compose { Lucide::CircuitBoard } else { Lucide::Globe };
    div()
        .id(id.into())
        .group("icon-trigger")
        .relative()
        .flex()
        .items_center()
        .justify_center()
        .cursor_pointer()
        .on_click(on_click)
        .child(match image {
            Some(image) => img(image).size_8().object_fit(ObjectFit::Contain).into_any_element(),
            None => icon(fallback).size_6().text_color(color::muted_foreground()).into_any_element(),
        })
        // `absolute inset-0 bg-black/50 rounded opacity-0 group-hover:opacity-100`
        .child(
            div()
                .absolute()
                .inset_0()
                .flex()
                .items_center()
                .justify_center()
                .rounded(radius::sm())
                .bg(hsla(0., 0., 0., 0.5))
                .opacity(0.)
                .group_hover("icon-trigger", |s| s.opacity(1.))
                .child(icon(Lucide::Pencil).size_3().text_color(white())),
        )
}

pub struct ShowIconSettings {
    service_id: String,
    kind: ServiceKind,
    has_icon: bool,
    search: Entity<InputState>,
    icons_to_show: usize,
    on_saved: Callback,
    _sub: Subscription,
}

/// Abre "Change Icon". `on_saved` = `utils.application.one.invalidate`.
pub fn open(service_id: String, kind: ServiceKind, has_icon: bool, on_saved: Callback, window: &mut Window, cx: &mut App) {
    let view = cx.new(|cx| ShowIconSettings::new(service_id, kind, has_icon, on_saved, window, cx));
    window.open_dialog(cx, move |dialog, _, _| dialog.w(px(672.)).child(view.clone()));
}

impl ShowIconSettings {
    fn new(
        service_id: String,
        kind: ServiceKind,
        has_icon: bool,
        on_saved: Callback,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let search = form::input_state("Search icons (e.g. react, vue, docker)...", window, cx);
        let sub = cx.subscribe(&search, |this, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                this.icons_to_show = 24;
                cx.notify();
            }
        });
        Self {
            service_id,
            kind,
            has_icon,
            search,
            icons_to_show: 24,
            on_saved,
            _sub: sub,
        }
    }

    /// `updateIcon(newIcon)`: `application.update` / `compose.update` con `icon`.
    fn update_icon(
        &mut self,
        icon: Option<String>,
        ok: &'static str,
        close: bool,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) {
        let kind = self.kind;
        let mut input = serde_json::Map::new();
        input.insert(kind.id_field().into(), self.service_id.clone().into());
        input.insert("icon".into(), icon.clone().map_or(serde_json::Value::Null, Into::into));
        let request = api::call(cx, move |c| async move {
            c.mutate::<_, serde_json::Value>(&format!("{}.update", kind.router()), &input)
                .await
                .map(drop)
        });
        let removing = icon.is_none();
        cx.spawn_in(window, async move |this, cx| {
            let result = request.await;
            this.update_in(cx, |this, window, cx| match result {
                Ok(()) => {
                    this.has_icon = !removing;
                    sonner::success(ok, None, cx);
                    (this.on_saved)(window, cx);
                    if close {
                        window.close_dialog(cx);
                    }
                    cx.notify();
                }
                Err(_) => {
                    sonner::error(if removing { "Error removing icon" } else { "Error saving icon" }, cx);
                }
            })
            .ok();
        })
        .detach();
    }

    /// `handleFileUpload`
    fn upload(&mut self, path: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        let ext = path
            .extension()
            .and_then(|e| e.to_str())
            .map(str::to_lowercase)
            .unwrap_or_default();
        if !["jpg", "jpeg", "png", "svg"].contains(&ext.as_str()) {
            sonner::error("Only JPG, JPEG, PNG, and SVG files are allowed", cx);
            return;
        }
        let Ok(bytes) = std::fs::read(&path) else {
            sonner::error("Error saving icon", cx);
            return;
        };
        if bytes.len() > 2 * 1024 * 1024 {
            sonner::error("Image size must be less than 2MB", cx);
            return;
        }
        let url = if ext == "svg" {
            match sanitize_svg(&String::from_utf8_lossy(&bytes)) {
                Some(url) => url,
                None => {
                    sonner::error("Invalid SVG file", cx);
                    return;
                }
            }
        } else {
            let mime = if ext == "png" { "image/png" } else { "image/jpeg" };
            data_url(mime, &bytes)
        };
        self.update_icon(Some(url), "Icon saved!", true, window, cx);
    }
}

impl Render for ShowIconSettings {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let query = self.search.read(cx).value().to_lowercase();
        let filtered: Vec<usize> = BUNDLED_ICONS
            .iter()
            .enumerate()
            .filter(|(_, i)| query.is_empty() || i.title.to_lowercase().contains(&query) || i.slug.contains(&query))
            .map(|(ix, _)| ix)
            .collect();
        let total = filtered.len();
        let shown = self.icons_to_show.min(total);

        let cells = filtered.into_iter().take(shown).map(|ix| {
            let bundled = &BUNDLED_ICONS[ix];
            div()
                .id(("bundled-icon", ix))
                .group("bundled")
                .flex()
                .flex_col()
                .items_center()
                .gap_1p5()
                .p_2()
                .w(px(68.))
                .rounded(radius::lg())
                .border_1()
                .border_color(color::border())
                .cursor_pointer()
                .hover(|s| s.border_color(color::primary()).bg(color::muted()))
                .on_click(cx.listener(move |this, _, window, cx| {
                    let url = data_url("image/svg+xml", icon_svg(&BUNDLED_ICONS[ix]).as_bytes());
                    this.update_icon(Some(url), "Icon saved successfully", true, window, cx);
                }))
                .children(BUNDLED_IMAGES[ix].clone().map(|image| img(image).size_7()))
                .child(
                    div()
                        .w_full()
                        .truncate()
                        .text_center()
                        .text_size(px(10.))
                        .text_color(color::muted_foreground())
                        .child(bundled.title),
                )
        });

        let weak = cx.entity().downgrade();
        div()
            .flex()
            .flex_col()
            .gap_4()
            .child(
                div()
                    .flex()
                    .items_center()
                    .justify_between()
                    .child(div().text_lg().font_weight(FontWeight::SEMIBOLD).child("Change Icon"))
                    .when(self.has_icon, |el| {
                        el.child(
                            Button::new("remove-icon")
                                .variant(Variant::Ghost)
                                .size(Size::Sm)
                                .text_color(color::muted_foreground())
                                .on_click(cx.listener(|this, _, window, cx| {
                                    this.update_icon(None, "Icon removed", false, window, cx)
                                }))
                                .child(icon(Lucide::X))
                                .child("Remove icon"),
                        )
                    }),
            )
            .child(
                div()
                    .relative()
                    .child(
                        Input::new(&self.search)
                            .h_10()
                            .rounded(radius::lg())
                            .border_color(color::input())
                            .bg(color::alpha(color::input(), 0.3))
                            .text_sm()
                            .prefix(icon(Lucide::Search).text_color(color::muted_foreground())),
                    ),
            )
            .child(
                div()
                    .id("bundled-icons")
                    .max_h(px(300.))
                    .overflow_y_scroll()
                    .rounded(radius::lg())
                    .border_1()
                    .border_color(color::border())
                    .p_4()
                    .when(total == 0, |el| {
                        el.child(
                            div()
                                .py_8()
                                .text_center()
                                .text_sm()
                                .text_color(color::muted_foreground())
                                .child("No icons found"),
                        )
                    })
                    .when(total > 0, |el| {
                        el.child(div().flex().flex_wrap().gap_2().children(cells)).when(total > shown, |el| {
                            el.child(
                                div().flex().justify_center().mt_3().child(
                                    Button::new("load-more-icons")
                                        .variant(Variant::Outline)
                                        .size(Size::Sm)
                                        .on_click(cx.listener(|this, _, _, cx| {
                                            this.icons_to_show += 24;
                                            cx.notify();
                                        }))
                                        .child(format!("Load More ({} remaining)", total - shown)),
                                ),
                            )
                        })
                    }),
            )
            .child(
                div()
                    .flex()
                    .flex_col()
                    .pt_3()
                    .border_t_1()
                    .border_color(color::border())
                    .child(
                        div()
                            .text_sm()
                            .text_center()
                            .mb_3()
                            .text_color(color::muted_foreground())
                            .child("or upload a custom icon"),
                    )
                    .child(form::dropzone(
                        "icon-dropzone",
                        "Drag & drop an icon or click to upload",
                        px(160.),
                        move |path, window, cx| {
                            weak.update(cx, |this, cx| this.upload(path, window, cx)).ok();
                        },
                    ))
                    .child(
                        div()
                            .mt_2()
                            .text_center()
                            .text_xs()
                            .text_color(color::muted_foreground())
                            .child("Supported formats: JPG, JPEG, PNG, SVG (max 2MB)"),
                    ),
            )
    }
}

#[cfg(test)]
mod tests {
    // Sen `use super::*`: traería a macro `test` de GPUI.
    use super::sanitize_svg;
    use base64::Engine as _;

    #[test]
    fn svg_sanitizer_strips_scripts() {
        let url = sanitize_svg(r#"<svg onload="x()"><script>alert(1)</script><path d="M0"/></svg>"#).unwrap();
        let (_, data) = url.split_once(',').unwrap();
        let svg = String::from_utf8(base64::engine::general_purpose::STANDARD.decode(data).unwrap()).unwrap();
        assert_eq!(svg, r#"<svg><path d="M0"/></svg>"#);
        assert!(sanitize_svg("not an image").is_none());
    }
}
