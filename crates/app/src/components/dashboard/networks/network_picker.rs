//! Selector de redes común a `assign-networks.tsx` e `assign-compose-networks.tsx`:
//! o `Popover` cun `Command` de checkboxes e, debaixo, as badges das redes escollidas.
//!
//! O estado (popover aberto e buscador) vive no [`NetworkPicker`] da vista; a selección
//! é da vista, que a cambia en `on_toggle`.

use std::time::{Duration, Instant};

use dokploy_api::schema::docker::Network;
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

use crate::components::dashboard::application::advanced::form;
use crate::components::ui::badge::{Variant as BadgeVariant, badge};
use crate::components::ui::dropdown_menu;
use crate::components::ui::icon::{Lucide, icon};
use crate::globals::{color, radius};

/// Textos e variantes que cambian entre os dous compoñentes de Dokploy.
#[derive(Clone, Copy)]
pub struct Options {
    /// Texto cando non hai redes que ofrecer.
    pub empty: &'static str,
    /// `CommandEmpty` cando o buscador non atopa nada (`None`: sen aviso).
    pub not_found: Option<&'static str>,
    /// Badges das seleccionadas cun botón `X` para quitalas.
    pub removable: bool,
}

/// Estado do popover: que selector está aberto (índice da fila) e o seu buscador.
pub struct NetworkPicker {
    open: Option<usize>,
    closed_at: Option<Instant>,
    search: Entity<InputState>,
}

impl NetworkPicker {
    /// Crea o estado e a subscrición que repinta a vista ao escribir no buscador.
    pub fn new<V: 'static>(window: &mut Window, cx: &mut Context<V>) -> (Self, Subscription) {
        let search = form::input_state("Search networks...", window, cx);
        let sub = cx.subscribe(&search, |_, _, e: &InputEvent, cx| {
            if matches!(e, InputEvent::Change) {
                cx.notify();
            }
        });
        let this = Self {
            open: None,
            closed_at: None,
            search,
        };
        (this, sub)
    }

    /// Pinta o selector da fila `row`. `picker` devolve este estado dentro da vista e
    /// `on_toggle(vista, fila, networkId, cx)` marca ou desmarca unha rede. Devolve unha
    /// columna sen `gap`: o espazo entre o popover e as badges pono quen o usa.
    #[allow(clippy::too_many_arguments)]
    pub fn render<V: 'static>(
        &self,
        row: usize,
        available: &[Network],
        selected_ids: &[String],
        options: Options,
        picker: fn(&mut V) -> &mut NetworkPicker,
        on_toggle: fn(&mut V, usize, &str, &mut Context<V>),
        cx: &mut Context<V>,
    ) -> Div {
        let open = self.open == Some(row);
        let count = available.iter().filter(|n| selected_ids.contains(&n.network_id)).count();
        let label = if count > 0 {
            format!("{count} network{} selected", if count > 1 { "s" } else { "" })
        } else {
            "Select networks...".into()
        };
        let trigger = div()
            .id(("networks-trigger", row))
            .flex()
            .items_center()
            .justify_between()
            .w_full()
            .h_10()
            .px_4()
            .rounded(radius::lg())
            .border_1()
            .border_color(color::input())
            .bg(color::alpha(color::input(), if open { 0.5 } else { 0.3 }))
            .hover(|s| s.bg(color::alpha(color::input(), 0.5)))
            .text_sm()
            .cursor_pointer()
            .on_click(cx.listener(move |this, _, _, cx| {
                let state = picker(this);
                let just_closed = state.closed_at.is_some_and(|t| t.elapsed() < Duration::from_millis(200));
                state.open = if state.open == Some(row) || just_closed { None } else { Some(row) };
                cx.notify();
            }))
            .child(div().text_color(color::muted_foreground()).child(label))
            .child(icon(Lucide::ChevronsUpDown).ml_2().opacity(0.5));

        let menu = open.then(|| {
            let query = self.search.read(cx).value().to_lowercase();
            let items = available
                .iter()
                .filter(|n| query.is_empty() || n.name.to_lowercase().contains(&query))
                .enumerate()
                .map(|(i, n)| {
                    let is_selected = selected_ids.contains(&n.network_id);
                    let id = n.network_id.clone();
                    let id2 = id.clone();
                    dropdown_menu::item(("network-item", row * 1000 + i))
                        .py_1p5()
                        .on_click(cx.listener(move |this, _, _, cx| on_toggle(this, row, &id, cx)))
                        .child(
                            Checkbox::new(("network-check", row * 1000 + i))
                                .checked(is_selected)
                                .on_click(cx.listener(move |this, _: &bool, _, cx| on_toggle(this, row, &id2, cx)))
                                .mr_2(),
                        )
                        .child(div().truncate().child(n.name.clone()))
                        .child(badge(BadgeVariant::Outline, n.driver.clone()).ml_2())
                        .child(icon(Lucide::Check).ml_auto().opacity(if is_selected { 1. } else { 0. }))
                })
                .collect::<Vec<_>>();
            let not_found = options.not_found.filter(|_| !available.is_empty() && items.is_empty());
            let message = |text: &'static str| {
                div()
                    .py_6()
                    .text_center()
                    .text_sm()
                    .text_color(color::muted_foreground())
                    .child(text)
            };
            let content = dropdown_menu::content()
                .id(("networks-content", row))
                .w(px(420.))
                .p_0()
                .on_mouse_down_out(cx.listener(move |this, _, _, cx| {
                    let state = picker(this);
                    state.open = None;
                    state.closed_at = Some(Instant::now());
                    cx.notify();
                }))
                .child(
                    div()
                        .flex()
                        .items_center()
                        .gap_2()
                        .px_3()
                        .border_b_1()
                        .border_color(color::border())
                        .child(icon(Lucide::Search).opacity(0.5))
                        .child(div().flex_1().child(Input::new(&self.search).h_9().appearance(false).text_sm())),
                )
                .when(available.is_empty(), |el| el.child(message(options.empty)))
                .children(not_found.map(message))
                .child(
                    div()
                        .id(("networks-list", row))
                        .flex()
                        .flex_col()
                        .p_1()
                        .max_h(px(240.))
                        .overflow_y_scroll()
                        .children(items),
                );
            dropdown_menu::popover_below(false, content)
        });

        let selected = available
            .iter()
            .filter(|n| selected_ids.contains(&n.network_id))
            .enumerate()
            .map(|(i, n)| {
                let el = badge(BadgeVariant::Secondary, n.name.clone());
                if !options.removable {
                    return el;
                }
                let id = n.network_id.clone();
                el.pr_1().child(
                    div()
                        .id(("network-remove", row * 1000 + i))
                        .ml_0p5()
                        .rounded_full()
                        .cursor_pointer()
                        .hover(|s| s.opacity(0.7))
                        .on_click(cx.listener(move |this, _, _, cx| on_toggle(this, row, &id, cx)))
                        .child(icon(Lucide::X).size_3()),
                )
            });
        div()
            .flex()
            .flex_col()
            .child(div().relative().w_full().child(trigger).children(menu))
            .when(count > 0, |el| el.child(div().flex().flex_wrap().gap_1p5().children(selected)))
    }
}
