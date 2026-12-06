//! ≈ `components/ui/dropzone.tsx`

use gpui_kit::*;

use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};

/// Recadro `border-2 border-dashed bg-muted/20` que abre o selector de ficheiros ao premer
/// e acepta ficheiros arrastrados. `on_file` recibe a primeira ruta.
pub fn dropzone(
    id: impl Into<ElementId>,
    drop_message: &'static str,
    height: Pixels,
    on_file: impl Fn(std::path::PathBuf, &mut Window, &mut App) + 'static,
) -> Stateful<Div> {
    let on_file = std::rc::Rc::new(on_file);
    let on_drop = on_file.clone();
    div()
        .id(id.into())
        .flex()
        .flex_col()
        .items_center()
        .justify_center()
        .gap_2()
        .h(height)
        .px_2()
        .py_4()
        .rounded(radius::xl())
        .border_2()
        .border_dashed()
        .border_color(color::border())
        .bg(color::alpha(color::muted(), 0.2))
        .text_color(color::muted_foreground())
        .cursor_pointer()
        .hover(|s| s.border_color(color::alpha(color::muted_foreground(), 0.5)))
        .drag_over::<ExternalPaths>(|s, _, _, _| s.border_color(color::alpha(color::muted_foreground(), 0.5)))
        .on_drop(move |paths: &ExternalPaths, window, cx| {
            if let Some(path) = paths.paths().first() {
                on_drop(path.clone(), window, cx);
            }
        })
        .on_click(move |_, window, cx| {
            let receiver = cx.prompt_for_paths(PathPromptOptions {
                files: true,
                directories: false,
                multiple: false,
                prompt: None,
            });
            let on_file = on_file.clone();
            window
                .spawn(cx, async move |cx| {
                    if let Ok(Ok(Some(paths))) = receiver.await
                        && let Some(path) = paths.into_iter().next()
                    {
                        cx.update(|window, cx| on_file(path, window, cx)).ok();
                    }
                })
                .detach();
        })
        .child(icon(Lucide::Folder).size_6())
        .child(div().text_xl().font_weight(FontWeight::MEDIUM).text_center().child(drop_message))
}
