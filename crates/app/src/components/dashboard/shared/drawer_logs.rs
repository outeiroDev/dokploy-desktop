//! ≈ `components/shared/drawer-logs.tsx`: panel lateral ("Deployment Logs") cos logs que
//! chegan por unha subscription de tRPC (`deployWithLogs`, `restoreBackupWithLogs`,
//! `transfer.start`), e o lector da subscription que os vai engadindo.
//!
//! As liñas pásanse por `parseLogs` (sen marca de tempo, `noTimestamp`) e cada unha leva a
//! cor do seu tipo (`getLogType`) coma en `VirtualLogList`.

use std::future::Future;
use std::sync::Arc;

use dokploy_api::Client;
use futures::StreamExt as _;
use futures::channel::mpsc::{self, UnboundedSender};
use gpui_kit::component::WindowExt as _;
use gpui_kit::*;

use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};
use crate::utils::api;

pub struct DrawerLogs {
    lines: Vec<SharedString>,
    scroll: ScrollHandle,
}

impl DrawerLogs {
    pub fn new(cx: &mut App) -> Entity<Self> {
        cx.new(|_| Self {
            lines: Vec::new(),
            scroll: ScrollHandle::new(),
        })
    }

    /// `setFilteredLogs((prev) => [...prev, ...parseLogs(log)])`
    pub fn push(&mut self, log: &str, cx: &mut Context<Self>) {
        self.lines.extend(parse_logs(log).into_iter().map(SharedString::from));
        self.scroll.scroll_to_bottom();
        cx.notify();
    }

    pub fn clear(&mut self, cx: &mut Context<Self>) {
        self.lines.clear();
        cx.notify();
    }
}

/// Abre o `Sheet` (`sm:max-w-[740px]`). `on_close` corre ao pechalo (o `onClose` de Dokploy).
pub fn open(drawer: Entity<DrawerLogs>, on_close: impl Fn(&mut Window, &mut App) + 'static, window: &mut Window, cx: &mut App) {
    let on_close = std::rc::Rc::new(on_close);
    window.open_sheet(cx, move |sheet, _, _| {
        let on_close = on_close.clone();
        sheet
            .size(px(740.))
            .title(
                div()
                    .flex()
                    .flex_col()
                    .gap_1p5()
                    .child(div().text_base().font_weight(FontWeight::MEDIUM).child("Deployment Logs"))
                    .child(
                        div()
                            .text_sm()
                            .font_weight(FontWeight::NORMAL)
                            .text_color(color::muted_foreground())
                            .child("Details of the request log entry."),
                    ),
            )
            .on_close(move |_, window, cx| on_close(window, cx))
            .child(drawer.clone())
    });
}

/// Lanza a subscription `start` en tokio e chama a `on_line` por cada valor e a `on_end`
/// co resultado final. A tarefa devolta hai que gardala: soltala cancela a subscription.
pub fn subscribe<V, F, Fut>(
    cx: &mut Context<V>,
    start: F,
    on_line: impl Fn(&mut V, String, &mut Context<V>) + 'static,
    on_end: impl FnOnce(&mut V, anyhow::Result<()>, &mut Context<V>) + 'static,
) -> Task<()>
where
    V: 'static,
    F: FnOnce(Arc<Client>, UnboundedSender<String>) -> Fut + 'static,
    Fut: Future<Output = dokploy_api::Result<()>> + Send + 'static,
{
    let (tx, mut rx) = mpsc::unbounded::<String>();
    let request = api::call(cx, move |c| start(c, tx));
    cx.spawn(async move |this, cx| {
        while let Some(line) = rx.next().await {
            if this.update(cx, |view, cx| on_line(view, line, cx)).is_err() {
                return;
            }
        }
        let result = request.await;
        this.update(cx, |view, cx| on_end(view, result, cx)).ok();
    })
}

/// `parseLogs(log)`: unha mensaxe por liña non baleira, sen o número de liña nin a data.
pub fn parse_logs(log: &str) -> Vec<String> {
    log.lines()
        .map(str::trim)
        .filter(|line| !line.is_empty())
        .map(|line| {
            let rest = line
                .split_once(char::is_whitespace)
                .filter(|(n, _)| n.chars().all(|c| c.is_ascii_digit()))
                .map_or(line, |(_, rest)| rest.trim_start());
            let rest = match rest.split_once(char::is_whitespace) {
                Some((ts, msg)) if is_timestamp(ts) => msg.trim_start(),
                _ => rest,
            };
            rest.to_string()
        })
        .filter(|line| !line.is_empty())
        .collect()
}

fn is_timestamp(s: &str) -> bool {
    let b = s.as_bytes();
    b.len() >= 20 && b[4] == b'-' && b[7] == b'-' && b[10] == b'T' && s.ends_with('Z')
}

/// `getLogType(message)` simplificado: a cor do marcador da liña.
fn log_color(line: &str) -> Hsla {
    let l = line.to_lowercase();
    if l.contains("error") || l.contains("failed") || l.contains("fatal") || l.contains('❌') {
        color::red_500()
    } else if l.contains("warn") {
        color::orange_500()
    } else if l.contains("success") || l.contains("completed") || l.contains('✅') {
        color::green_500()
    } else {
        rgb(0x155dfc).into()
    }
}

impl Render for DrawerLogs {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        // `VirtualLogList className="h-[720px] dark:bg-[#050506]"`
        let body = div()
            .id("drawer-logs")
            .h(px(720.))
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .rounded(radius::lg())
            .border_1()
            .border_color(color::border())
            .bg(rgb(0x050506))
            .font_family("monospace")
            .text_xs();
        if self.lines.is_empty() {
            return body
                .flex()
                .items_center()
                .justify_center()
                .text_color(color::muted_foreground())
                .child(
                    icon(Lucide::LoaderCircle).size_6().with_animation(
                        "drawer-logs-loading",
                        Animation::new(std::time::Duration::from_secs(1)).repeat(),
                        |icon, delta| icon.rotate(percentage(delta)),
                    ),
                );
        }
        body.flex().flex_col().py_1().children(self.lines.iter().map(|line| {
            div()
                .flex()
                .items_start()
                .gap_2()
                .px_2()
                .py_0p5()
                .hover(|s| s.bg(color::alpha(color::muted(), 0.5)))
                .child(div().w_1().h_4().flex_shrink_0().rounded_sm().bg(color::alpha(log_color(line), 0.4)))
                .child(div().flex_1().min_w_0().whitespace_normal().child(line.clone()))
        }))
    }
}

#[cfg(test)]
mod tests {
    use super::parse_logs;

    #[test]
    fn strips_line_numbers_and_timestamps() {
        assert_eq!(
            parse_logs("1 2024-12-10T10:00:00.000Z The server is running\n\n  Pulling image  "),
            vec!["The server is running".to_string(), "Pulling image".to_string()]
        );
    }
}
