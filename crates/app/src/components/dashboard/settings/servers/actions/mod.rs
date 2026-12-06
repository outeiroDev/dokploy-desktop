//! ≈ `components/dashboard/settings/servers/actions/`: os menús "Server", "Traefik" e
//! "Space" e o interruptor de limpeza de Docker. Cun `server_id` serven tamén para un
//! servidor remoto (`ShowServerActions`).

pub mod builds_concurrency;
pub mod fix_certificate_conflicts;
pub mod show_dokploy_actions;
pub mod show_server_actions;
pub mod show_storage_actions;
pub mod show_traefik_actions;
pub mod toggle_docker_cleanup;
pub mod toggle_enforce_sso;
pub mod toggle_remote_servers_only;

use std::time::{Duration, Instant};

use gpui_kit::*;

use crate::components::ui::button::{Button, Variant};
use crate::components::ui::dropdown_menu;

/// Estado aberto/pechado dun `<DropdownMenu>`.
#[derive(Default)]
pub struct Menu {
    open: bool,
    closed_at: Option<Instant>,
}

impl Menu {
    /// Premer o disparador: abre, ou pecha se estaba aberto (ou se acaba de pecharse
    /// polo clic fóra, que chega antes ca este).
    pub fn toggle(&mut self) {
        let just_closed = self.closed_at.is_some_and(|t| t.elapsed() < Duration::from_millis(200));
        self.open = !self.open && !just_closed;
    }

    pub fn close(&mut self) {
        self.open = false;
        self.closed_at = Some(Instant::now());
    }

    /// `<DropdownMenu><DropdownMenuTrigger><Button variant="outline">` + o panel
    /// (`w-56`/`w-64`, `align="start"`) coa etiqueta "Actions" e o separador.
    pub fn render<V: 'static>(
        &self,
        label: &'static str,
        loading: bool,
        width: Pixels,
        items: Vec<AnyElement>,
        menu_of: fn(&mut V) -> &mut Menu,
        cx: &mut Context<V>,
    ) -> Div {
        let trigger = Button::new(label)
            .variant(Variant::Outline)
            .full_width()
            .loading(loading)
            .on_click(cx.listener(move |this, _, _, cx| {
                menu_of(this).toggle();
                cx.notify();
            }))
            .child(label);
        let menu = self.open.then(|| {
            let content = dropdown_menu::content()
                .w(width)
                .on_mouse_down_out(cx.listener(move |this, _, _, cx| {
                    menu_of(this).close();
                    cx.notify();
                }))
                .child(dropdown_menu::label("Actions"))
                .child(div().h_px().my_1().mx(px(-4.)).bg(crate::globals::color::border()))
                .children(items);
            dropdown_menu::popover_below(false, content)
        });
        div().relative().w_full().child(trigger).children(menu)
    }
}
