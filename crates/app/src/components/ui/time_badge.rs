//! ≈ `components/ui/time-badge.tsx`: hora do servidor, avanzando cada segundo.

use std::time::Duration;

use chrono::{DateTime, Offset, Utc};
use chrono_tz::Tz;
use dokploy_api::routers::server;
use gpui_kit::*;

use crate::globals::color;
use crate::utils::api;

pub struct TimeBadge {
    time: Option<DateTime<Utc>>,
    timezone: Option<String>,
    _tick: Task<()>,
}

impl TimeBadge {
    pub fn new(cx: &mut Context<Self>) -> Self {
        let request = api::call(cx, |c| async move { server::get_server_time(&c).await });
        let tick = cx.spawn(async move |this, cx| {
            if let Ok(st) = request.await {
                this.update(cx, |this, cx| {
                    this.time = Some(st.time);
                    this.timezone = Some(st.timezone);
                    cx.notify();
                })
                .ok();
            }
            // `setInterval(+1s)` como en Dokploy: a hora non se volve pedir.
            loop {
                cx.background_executor().timer(Duration::from_secs(1)).await;
                let alive = this.update(cx, |this, cx| {
                    if let Some(t) = &mut this.time {
                        *t += chrono::Duration::seconds(1);
                        cx.notify();
                    }
                });
                if alive.is_err() {
                    break;
                }
            }
        });
        Self {
            time: None,
            timezone: None,
            _tick: tick,
        }
    }
}

/// `getUtcOffset(timeZone)` → `UTC+HH:MM`.
fn utc_offset(seconds: i32) -> String {
    let sign = if seconds >= 0 { '+' } else { '-' };
    let abs = seconds.abs();
    format!("UTC{sign}{:02}:{:02}", abs / 3600, (abs % 3600) / 60)
}

impl Render for TimeBadge {
    fn render(&mut self, _: &mut Window, _: &mut Context<Self>) -> impl IntoElement {
        let (Some(time), Some(timezone)) = (self.time, self.timezone.clone()) else {
            return div();
        };
        // `Intl.DateTimeFormat(..., { timeZone, timeStyle: "medium", hour12: false })`
        let (formatted, offset) = match timezone.parse::<Tz>() {
            Ok(tz) => {
                let local = time.with_timezone(&tz);
                (
                    local.format("%H:%M:%S").to_string(),
                    local.offset().fix().local_minus_utc(),
                )
            }
            Err(_) => (time.format("%H:%M:%S").to_string(), 0),
        };

        div()
            .flex()
            .items_center()
            .gap_1()
            .p_1()
            .rounded_full()
            .border_1()
            .border_color(color::border())
            .text_xs()
            .whitespace_nowrap()
            .overflow_hidden()
            .child(
                div()
                    .flex()
                    .items_center()
                    .gap_1()
                    .px_1()
                    .child("Server Time:")
                    .child(div().font_weight(FontWeight::MEDIUM).child(formatted)),
            )
            .child(
                div()
                    .px_1p5()
                    .py_0p5()
                    .rounded_full()
                    .border_1()
                    .border_color(color::border())
                    .bg(color::alpha(color::foreground(), 0.05))
                    .text_color(color::alpha(color::primary(), 0.7))
                    .child(format!("{timezone} | {}", utc_offset(offset))),
            )
    }
}

#[cfg(test)]
mod tests {
    use super::utc_offset;

    #[test]
    fn offsets() {
        assert_eq!(utc_offset(0), "UTC+00:00");
        assert_eq!(utc_offset(3600), "UTC+01:00");
        assert_eq!(utc_offset(-(5 * 3600 + 1800)), "UTC-05:30");
    }
}
