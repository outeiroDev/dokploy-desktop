//! ≈ `components/dashboard/docker/logs/terminal-line.tsx` + `virtual-log-list.tsx`:
//! unha liña de log (marca de cor, hora, tipo e mensaxe con busca resaltada) e a
//! lista con desprazamento que segue o final mentres se está abaixo.
//!
//! Diferenzas: as cores ANSI quítanse (Dokploy pásaas a HTML con `fancy-ansi`) e a
//! lista non se virtualiza.

use chrono::Local;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use super::utils::{LogLine, LogType, get_log_type, strip_ansi};
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::globals::color;

fn rgba(hex: u32, alpha: f32) -> Hsla {
    color::alpha(rgb(hex).into(), alpha)
}

/// `<TerminalLine log noTimestamp searchTerm>`
pub fn terminal_line(id: impl Into<ElementId>, log: &LogLine, no_timestamp: bool, search: &str) -> Stateful<Div> {
    let kind = get_log_type(&log.message);
    // `LOG_STYLES[type].color` (`bg-<cor>/40`) e `variant`.
    let (square, variant) = match kind {
        LogType::Error => (rgba(0xfb2c36, 0.4), BadgeVariant::Red),
        LogType::Warning => (rgba(0xff6900, 0.4), BadgeVariant::Orange),
        LogType::Debug => (rgba(0xefb100, 0.4), BadgeVariant::Yellow),
        LogType::Success => (rgba(0x00c950, 0.4), BadgeVariant::Green),
        LogType::Info => (rgba(0x155dfc, 0.4), BadgeVariant::Blue),
    };
    let (bg, hover) = match kind {
        LogType::Error => (Some(rgba(0xfb2c36, 0.1)), rgba(0xfb2c36, 0.15)),
        LogType::Warning => (Some(rgba(0xefb100, 0.1)), rgba(0xefb100, 0.15)),
        LogType::Debug => (Some(rgba(0xff6900, 0.1)), rgba(0xff6900, 0.15)),
        _ => (None, rgba(0x1e2939, 0.5)),
    };
    // `toLocaleString([], { month, day, year: "2-digit", hour, minute, second })`
    let time = log
        .timestamp
        .map(|t| t.with_timezone(&Local).format("%m/%d/%y, %I:%M:%S %p").to_string())
        .unwrap_or_else(|| "--- No time found ---".to_string());

    let message = strip_ansi(&log.message);
    let highlights = if search.is_empty() {
        Vec::new()
    } else {
        let lower = message.to_lowercase();
        let needle = search.to_lowercase();
        // Só se o texto en minúsculas mantén as posicións (ASCII), coma o `gi` de JS.
        if lower.len() == message.len() {
            lower
                .match_indices(&needle)
                .map(|(start, m)| {
                    (
                        start..start + m.len(),
                        HighlightStyle {
                            background_color: Some(rgba(0x7e2a0c, 0.8)),
                            font_weight: Some(FontWeight::BOLD),
                            ..Default::default()
                        },
                    )
                })
                .collect()
        } else {
            Vec::new()
        }
    };

    let raw = log.raw_timestamp.clone();
    let marker = div().w_2().min_h_4().flex_shrink_0().rounded(px(3.)).bg(square);
    let marker = match raw {
        Some(raw) => div()
            .id("ts")
            .flex()
            .child(marker)
            .tooltip(move |window, cx| Tooltip::new(raw.clone()).build(window, cx))
            .into_any_element(),
        None => marker.into_any_element(),
    };

    div()
        .id(id.into())
        .flex()
        .gap_3()
        .py_0p5()
        .font_family("monospace")
        .text_xs()
        .when_some(bg, |el, bg| el.bg(bg))
        .hover(move |s| s.bg(hover))
        .child(
            div()
                .flex()
                .items_start()
                .gap_x_2()
                .flex_shrink_0()
                .child(marker)
                .when(!no_timestamp, |el| {
                    el.child(
                        div()
                            .pl_2()
                            .w_40()
                            .flex_shrink_0()
                            .text_color(color::muted_foreground())
                            .child(time),
                    )
                })
                .child(
                    badge(variant, kind.as_str())
                        .w(px(56.))
                        .justify_center()
                        .text_size(px(10.))
                        .px_1()
                        .py_0(),
                ),
        )
        .child(
            div()
                .flex_1()
                .min_w_0()
                .text_color(rgb(0xe5e7eb))
                .whitespace_normal()
                .child(StyledText::new(message).with_highlights(highlights)),
        )
}

/// Lista con borde (`overflow-y-auto border rounded p-4`) que segue o final.
pub struct LogList {
    scroll: ScrollHandle,
    /// `autoScroll`: estaba abaixo de todo no último desprazamento.
    auto_scroll: bool,
    last_len: usize,
}

impl Default for LogList {
    fn default() -> Self {
        Self {
            scroll: ScrollHandle::new(),
            auto_scroll: true,
            last_len: 0,
        }
    }
}

impl LogList {
    /// Pinta `logs` (ou `empty` se non hai ningunha) cun alto fixo.
    pub fn render(
        &mut self,
        id: impl Into<ElementId>,
        logs: &[LogLine],
        no_timestamp: bool,
        search: &str,
        height: Pixels,
        empty: AnyElement,
    ) -> Stateful<Div> {
        // Mira se o usuario subiu (con 10 px de marxe, coma `handleScroll`).
        let offset = self.scroll.offset().y;
        let max = self.scroll.max_offset().y;
        if self.last_len > 0 {
            self.auto_scroll = (max + offset).abs() < px(10.);
        }
        if self.auto_scroll && logs.len() != self.last_len {
            self.scroll.scroll_to_bottom();
        }
        self.last_len = logs.len();

        div()
            .id(id.into())
            .h(height)
            .overflow_y_scroll()
            .track_scroll(&self.scroll)
            .rounded_sm()
            .border_1()
            .border_color(color::border())
            .bg(rgb(0x050506))
            .p_4()
            .when(logs.is_empty(), |el| el.flex().flex_col().child(div().flex_1().size_full().child(empty)))
            .children(
                logs.iter()
                    .enumerate()
                    .map(|(i, log)| terminal_line(("log-line", i), log, no_timestamp, search)),
            )
    }
}
