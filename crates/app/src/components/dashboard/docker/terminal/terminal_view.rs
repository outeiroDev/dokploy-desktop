//! O `xterm.js` dos terminais de Dokploy: emulación VT con `alacritty_terminal` (como
//! `crates/terminal` + `terminal_view` de Zed) pintada en GPUI cunha fonte monoespazo.
//!
//! - Os bytes do WebSocket van ao `Term` (con `convertEol: true`, coma en Dokploy).
//! - A grella píntase en cada frame: fondos, texto con cores ANSI/256/truecolor, negra,
//!   cursiva, subliñado, selección e cursor.
//! - O teclado tradúcese con [`super::keys`]; o texto normal (acentos, IME) chega polo
//!   `InputHandler`. Ctrl+Shift+C / Ctrl+Shift+V copian e pegan (Cmd+C / Cmd+V en macOS).
//! - O tamaño (`FitAddon`) calcúlase co espazo dispoñible; a conexión ábrese co primeiro
//!   tamaño e os cambios mándanse como `{"type":"resize"}`.
//! - A roda do rato move o histórico (ou manda frechas nas apps de pantalla completa).

use std::cell::RefCell;
use std::ops::Range;
use std::rc::Rc;

use alacritty_terminal::event::{Event, EventListener};
use alacritty_terminal::grid::{Dimensions, Scroll};
use alacritty_terminal::index::{Column, Line, Point as GridPoint, Side};
use alacritty_terminal::selection::{Selection, SelectionType};
use alacritty_terminal::term::cell::{Cell, Flags};
use alacritty_terminal::term::color::Colors;
use alacritty_terminal::term::{Config, TermMode};
use alacritty_terminal::vte::ansi::{Color, CursorShape, NamedColor, Processor, Rgb};
use alacritty_terminal::Term;
use dokploy_api::wss::pty::{self, Input};
use futures::StreamExt as _;
use futures::channel::mpsc::{self, UnboundedReceiver, UnboundedSender};
use futures::future::LocalBoxFuture;
use gpui_kit::component::ActiveTheme as _;
use gpui_kit::*;

use super::keys;
use crate::globals::color;

/// Contexto de teclado do terminal: anula os atallos de Root (Tab, Ctrl+C...).
const KEY_CONTEXT: &str = "DokployTerminal";
const FONT_SIZE: f32 = 14.;
/// `lineHeight: 1.4`
const LINE_HEIGHT: f32 = 20.;

/// Abre a conexión co tamaño inicial (`cols`, `rows`): as teclas chegan por `input` e a
/// saída do pty vai por `output`. O future debe estar xa en marcha (`api::call`).
pub type Connect =
    Rc<dyn Fn(u16, u16, UnboundedReceiver<Input>, UnboundedSender<Vec<u8>>, &App) -> LocalBoxFuture<'static, anyhow::Result<()>>>;

// ---------------------------------------------------------------------------------------
// Emulador (sen GPUI)
// ---------------------------------------------------------------------------------------

/// Recolle as respostas que o terminal manda ao pty (p.ex. `ESC[c` → atributos do terminal).
#[derive(Clone, Default)]
struct Listener(Rc<RefCell<Vec<String>>>);

impl EventListener for Listener {
    fn send_event(&self, event: Event) {
        if let Event::PtyWrite(text) = event {
            self.0.borrow_mut().push(text);
        }
    }
}

struct Size2 {
    cols: usize,
    rows: usize,
}

impl Dimensions for Size2 {
    fn total_lines(&self) -> usize {
        self.rows
    }
    fn screen_lines(&self) -> usize {
        self.rows
    }
    fn columns(&self) -> usize {
        self.cols
    }
}

/// `Term` + parser: o que fai xterm.js sen a parte de pintar.
pub struct Emulator {
    term: Term<Listener>,
    parser: Processor,
    listener: Listener,
}

impl Emulator {
    pub fn new(cols: usize, rows: usize) -> Self {
        let listener = Listener::default();
        let config = Config {
            // `scrollback: 1000` de xterm.js
            scrolling_history: 1000,
            ..Config::default()
        };
        Self {
            term: Term::new(config, &Size2 { cols, rows }, listener.clone()),
            parser: Processor::new(),
            listener,
        }
    }

    /// Procesa a saída do pty.
    pub fn feed(&mut self, bytes: &[u8]) {
        let bytes = keys::convert_eol(bytes);
        self.parser.advance(&mut self.term, &bytes);
    }

    pub fn resize(&mut self, cols: usize, rows: usize) {
        self.term.resize(Size2 { cols, rows });
    }

    /// Respostas pendentes para mandar ao pty.
    pub fn take_replies(&mut self) -> Vec<String> {
        std::mem::take(&mut *self.listener.0.borrow_mut())
    }

    pub fn mode(&self) -> TermMode {
        *self.term.mode()
    }

    /// Texto visible, unha liña por fila (sen espazos ao final).
    #[cfg(test)]
    pub fn screen_text(&self) -> Vec<String> {
        let mut rows = vec![String::new(); self.term.screen_lines()];
        let content = self.term.renderable_content();
        let offset = content.display_offset as i32;
        for cell in content.display_iter {
            let row = (cell.point.line.0 + offset) as usize;
            if row < rows.len() && !cell.flags.contains(Flags::WIDE_CHAR_SPACER) {
                rows[row].push(cell.c);
            }
        }
        rows.iter().map(|r| r.trim_end().to_string()).collect()
    }
}

// ---------------------------------------------------------------------------------------
// Cores e grella para pintar
// ---------------------------------------------------------------------------------------

/// Tema do terminal: o de xterm.js (Tango) con fondo transparente e `foreground: currentColor`.
#[derive(Clone)]
pub struct Palette {
    pub foreground: Hsla,
    /// Cor de fondo real (para o vídeo inverso); o fondo por defecto non se pinta.
    pub background: Hsla,
    pub selection: Hsla,
    pub ansi: [Hsla; 16],
}

fn rgb_to_hsla(rgb: Rgb) -> Hsla {
    Rgba {
        r: rgb.r as f32 / 255.,
        g: rgb.g as f32 / 255.,
        b: rgb.b as f32 / 255.,
        a: 1.,
    }
    .into()
}

const fn hex(v: u32) -> Rgb {
    Rgb {
        r: (v >> 16) as u8,
        g: (v >> 8) as u8,
        b: v as u8,
    }
}

/// Paleta por defecto de xterm.js.
const ANSI: [Rgb; 16] = [
    hex(0x2e3436),
    hex(0xcc0000),
    hex(0x4e9a06),
    hex(0xc4a000),
    hex(0x3465a4),
    hex(0x75507b),
    hex(0x06989a),
    hex(0xd3d7cf),
    hex(0x555753),
    hex(0xef2929),
    hex(0x8ae234),
    hex(0xfce94f),
    hex(0x729fcf),
    hex(0xad7fa8),
    hex(0x34e2e2),
    hex(0xeeeeec),
];

/// Cores 16-255: cubo 6x6x6 e escala de grises.
fn indexed_rgb(i: u8) -> Rgb {
    match i {
        0..=15 => ANSI[i as usize],
        16..=231 => {
            let i = i - 16;
            let level = |n: u8| if n == 0 { 0 } else { 55 + 40 * n };
            Rgb {
                r: level(i / 36),
                g: level((i / 6) % 6),
                b: level(i % 6),
            }
        }
        _ => {
            let v = 8 + 10 * (i - 232);
            Rgb { r: v, g: v, b: v }
        }
    }
}

impl Palette {
    pub fn dokploy() -> Self {
        Self {
            foreground: color::foreground(),
            background: color::background(),
            selection: hsla(0., 0., 1., 0.3),
            ansi: ANSI.map(rgb_to_hsla),
        }
    }

    fn resolve(&self, c: Color, colors: &Colors) -> Hsla {
        match c {
            Color::Spec(rgb) => rgb_to_hsla(rgb),
            Color::Indexed(i) => colors[i as usize].map_or_else(|| rgb_to_hsla(indexed_rgb(i)), rgb_to_hsla),
            Color::Named(named) => {
                let i = named as usize;
                if let Some(rgb) = colors[i] {
                    return rgb_to_hsla(rgb);
                }
                match named {
                    NamedColor::Foreground | NamedColor::BrightForeground | NamedColor::Cursor => self.foreground,
                    NamedColor::Background => self.background,
                    NamedColor::DimForeground => self.foreground.opacity(0.66),
                    _ if i < 16 => self.ansi[i],
                    // DimBlack..DimWhite
                    _ => self.ansi[(i - NamedColor::DimBlack as usize).min(7)].opacity(0.66),
                }
            }
        }
    }

    /// Cor do texto e do fondo (`None` = fondo por defecto, sen pintar) dunha cela.
    fn cell_colors(&self, cell: &Cell, colors: &Colors) -> (Hsla, Option<Hsla>) {
        let flags = cell.flags;
        let mut fg_color = cell.fg;
        // `drawBoldTextInBrightColors`
        if flags.contains(Flags::BOLD)
            && let Color::Named(named) = fg_color
            && (named as usize) < 8
        {
            fg_color = Color::Named(named.to_bright());
        }
        let mut fg = self.resolve(fg_color, colors);
        let mut bg = match cell.bg {
            Color::Named(NamedColor::Background) => None,
            c => Some(self.resolve(c, colors)),
        };
        if flags.contains(Flags::INVERSE) {
            let new_fg = bg.unwrap_or(self.background);
            bg = Some(fg);
            fg = new_fg;
        }
        if flags.contains(Flags::DIM) {
            fg = fg.opacity(0.5);
        }
        (fg, bg)
    }
}

/// Texto contiguo cun mesmo estilo, que empeza na columna `col`.
#[derive(Debug, Clone, PartialEq)]
pub struct Span {
    pub col: usize,
    /// Celas que ocupa (un carácter ancho ocupa dúas).
    pub cells: usize,
    pub text: String,
    pub fg: Hsla,
    pub bold: bool,
    pub italic: bool,
    pub underline: bool,
    pub strike: bool,
    wide: bool,
}

/// Fondo de `cols` celas desde `col`.
#[derive(Debug, Clone, PartialEq)]
pub struct Background {
    pub col: usize,
    pub cols: usize,
    pub color: Hsla,
}

#[derive(Debug, Clone, Default, PartialEq)]
pub struct Row {
    pub spans: Vec<Span>,
    pub backgrounds: Vec<Background>,
}

#[derive(Debug, Clone, PartialEq)]
pub struct CursorFrame {
    pub row: usize,
    pub col: usize,
    pub cells: usize,
    pub shape: CursorShape,
    /// O carácter baixo o cursor (para pintalo invertido no cursor de bloque).
    pub text: String,
}

/// O que se pinta nun frame.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct Frame {
    pub rows: Vec<Row>,
    pub cursor: Option<CursorFrame>,
}

impl Emulator {
    pub fn frame(&self, palette: &Palette) -> Frame {
        let content = self.term.renderable_content();
        let offset = content.display_offset as i32;
        let mut rows = vec![Row::default(); self.term.screen_lines()];

        for indexed in content.display_iter {
            let Some(row) = usize::try_from(indexed.point.line.0 + offset).ok().and_then(|r| rows.get_mut(r)) else {
                continue;
            };
            let cell = indexed.cell;
            let flags = cell.flags;
            if flags.intersects(Flags::WIDE_CHAR_SPACER | Flags::LEADING_WIDE_CHAR_SPACER) {
                continue;
            }
            let col = indexed.point.column.0;
            let wide = flags.contains(Flags::WIDE_CHAR);
            let cells = if wide { 2 } else { 1 };
            let (fg, bg) = palette.cell_colors(cell, content.colors);
            let selected = content.selection.is_some_and(|s| s.contains(indexed.point));
            let bg = if selected { Some(palette.selection) } else { bg };

            if let Some(bg) = bg {
                match row.backgrounds.last_mut() {
                    Some(last) if last.col + last.cols == col && last.color == bg => last.cols += cells,
                    _ => row.backgrounds.push(Background { col, cols: cells, color: bg }),
                }
            }

            let mut text = String::new();
            if !flags.contains(Flags::HIDDEN) {
                text.push(if cell.c == '\t' { ' ' } else { cell.c });
                text.extend(cell.zerowidth().into_iter().flatten());
            } else {
                text.push(' ');
            }
            let span = Span {
                col,
                cells,
                text,
                fg,
                bold: flags.contains(Flags::BOLD),
                italic: flags.contains(Flags::ITALIC),
                underline: flags.intersects(Flags::ALL_UNDERLINES),
                strike: flags.contains(Flags::STRIKEOUT),
                wide,
            };
            match row.spans.last_mut() {
                Some(last)
                    if !last.wide
                        && !wide
                        && last.col + last.cells == col
                        && last.fg == span.fg
                        && (last.bold, last.italic, last.underline, last.strike)
                            == (span.bold, span.italic, span.underline, span.strike) =>
                {
                    last.cells += 1;
                    last.text.push_str(&span.text);
                }
                _ => row.spans.push(span),
            }
        }

        // Os espazos ao final non se pintan (salvo que leven subliñado ou riscado).
        for row in &mut rows {
            row.spans.retain_mut(|s| {
                if !s.underline && !s.strike {
                    let trimmed = s.text.trim_end_matches(' ').len();
                    s.text.truncate(trimmed);
                }
                !s.text.trim().is_empty() || s.underline || s.strike
            });
        }

        let cursor = (content.cursor.shape != CursorShape::Hidden)
            .then(|| {
                let point = content.cursor.point;
                let row = usize::try_from(point.line.0 + offset).ok().filter(|r| *r < rows.len())?;
                let cell = &self.term.grid()[point];
                let wide = cell.flags.contains(Flags::WIDE_CHAR);
                Some(CursorFrame {
                    row,
                    col: point.column.0,
                    cells: if wide { 2 } else { 1 },
                    shape: content.cursor.shape,
                    text: if cell.c == '\t' { " ".into() } else { cell.c.to_string() },
                })
            })
            .flatten();

        Frame { rows, cursor }
    }
}

// ---------------------------------------------------------------------------------------
// Vista GPUI
// ---------------------------------------------------------------------------------------

struct KeysBound;
impl Global for KeysBound {}

/// Os atallos de Root (Tab/Shift+Tab para mover o foco, Ctrl+C para copiar) e os do
/// diálogo non deben comer teclas que van ao terminal.
fn bind_keys(cx: &mut App) {
    if cx.has_global::<KeysBound>() {
        return;
    }
    cx.set_global(KeysBound);
    let ctx = Some(KEY_CONTEXT);
    cx.bind_keys(
        [
            "tab", "shift-tab", "escape", "enter", "space", "up", "down", "left", "right", "home", "end", "pageup",
            "pagedown", "backspace", "delete", "ctrl-c",
        ]
        .map(|key| KeyBinding::new(key, NoAction, ctx)),
    );
}

pub struct TerminalView {
    emulator: Emulator,
    connect: Connect,
    input: Option<UnboundedSender<Input>>,
    started: bool,
    size: Option<(usize, usize)>,
    focus: FocusHandle,
    focused_once: bool,
    /// Orixe e tamaño de cela do último frame (para o rato e o IME).
    origin: Point<Pixels>,
    cell: Size<Pixels>,
    scroll_px: f32,
    selecting: bool,
    marked: Option<String>,
    _task: Option<Task<()>>,
}

impl TerminalView {
    pub fn new(connect: Connect, cx: &mut Context<Self>) -> Self {
        bind_keys(cx);
        Self {
            emulator: Emulator::new(80, 24),
            connect,
            input: None,
            started: false,
            size: None,
            focus: cx.focus_handle(),
            focused_once: false,
            origin: Point::default(),
            cell: size(px(8.), px(LINE_HEIGHT)),
            scroll_px: 0.,
            selecting: false,
            marked: None,
            _task: None,
        }
    }

    /// `FitAddon.fit()`: axusta a grella e conecta (a primeira vez) ou manda o resize.
    fn set_size(&mut self, cols: usize, rows: usize, cx: &mut Context<Self>) {
        if self.size == Some((cols, rows)) {
            return;
        }
        self.size = Some((cols, rows));
        self.emulator.resize(cols, rows);
        let (cols, rows) = pty::clamp_size(cols, rows);
        if !self.started {
            self.start(cols, rows, cx);
        } else if let Some(tx) = &self.input {
            tx.unbounded_send(Input::Resize { cols, rows }).ok();
        }
    }

    fn start(&mut self, cols: u16, rows: u16, cx: &mut Context<Self>) {
        self.started = true;
        let (in_tx, in_rx) = mpsc::unbounded();
        let (out_tx, mut out_rx) = mpsc::unbounded::<Vec<u8>>();
        let connection = (self.connect)(cols, rows, in_rx, out_tx, cx);
        self.input = Some(in_tx);
        self._task = Some(cx.spawn(async move |this, cx| {
            while let Some(mut bytes) = out_rx.next().await {
                // Xunta o que xa chegou para pintar unha soa vez.
                while let Ok(more) = out_rx.try_recv() {
                    bytes.extend(more);
                }
                if this.update(cx, |this, cx| this.feed(&bytes, cx)).is_err() {
                    return;
                }
            }
            // O pty pechou: `connection` xa rematou.
            let result = connection.await;
            this.update(cx, |this, cx| {
                if let Err(err) = result {
                    this.feed(format!("\n{err:#}\n").as_bytes(), cx);
                }
                this.input = None;
                cx.notify();
            })
            .ok();
        }));
    }

    fn feed(&mut self, bytes: &[u8], cx: &mut Context<Self>) {
        self.emulator.feed(bytes);
        if let Some(tx) = &self.input {
            for reply in self.emulator.take_replies() {
                tx.unbounded_send(Input::Data(reply)).ok();
            }
        }
        cx.notify();
    }

    /// Manda teclas ou texto ao pty e volve ao final do histórico.
    fn write(&mut self, text: String, cx: &mut Context<Self>) {
        let Some(tx) = &self.input else { return };
        tx.unbounded_send(Input::Data(text)).ok();
        self.emulator.term.selection = None;
        self.emulator.term.scroll_display(Scroll::Bottom);
        cx.notify();
    }

    fn on_key_down(&mut self, event: &KeyDownEvent, _: &mut Window, cx: &mut Context<Self>) {
        let ks = &event.keystroke;
        if keys::is_copy(ks) {
            if let Some(text) = self.emulator.term.selection_to_string().filter(|t| !t.is_empty()) {
                cx.write_to_clipboard(ClipboardItem::new_string(text));
            }
            cx.stop_propagation();
            return;
        }
        if keys::is_paste(ks) {
            if let Some(text) = cx.read_from_clipboard().and_then(|item| item.text()) {
                let bracketed = self.emulator.mode().contains(TermMode::BRACKETED_PASTE);
                self.write(keys::paste_text(&text, bracketed), cx);
            }
            cx.stop_propagation();
            return;
        }
        let app_cursor = self.emulator.mode().contains(TermMode::APP_CURSOR);
        if let Some(bytes) = keys::to_esc_str(ks, app_cursor, keys::ALT_IS_META) {
            self.write(bytes.into_owned(), cx);
            cx.stop_propagation();
        }
    }

    /// Posición do rato → cela da grella.
    fn grid_point(&self, position: Point<Pixels>) -> (GridPoint, Side) {
        let (cols, rows) = self.size.unwrap_or((80, 24));
        let x = ((position.x - self.origin.x) / self.cell.width).max(0.);
        let y = ((position.y - self.origin.y) / self.cell.height).max(0.);
        let col = (x as usize).min(cols.saturating_sub(1));
        let row = (y as usize).min(rows.saturating_sub(1)) as i32;
        let side = if x.fract() < 0.5 { Side::Left } else { Side::Right };
        let offset = self.emulator.term.grid().display_offset() as i32;
        (GridPoint::new(Line(row - offset), Column(col)), side)
    }

    fn on_mouse_down(&mut self, event: &MouseDownEvent, window: &mut Window, cx: &mut Context<Self>) {
        window.focus(&self.focus, cx);
        let (point, side) = self.grid_point(event.position);
        self.emulator.term.selection = Some(Selection::new(SelectionType::Simple, point, side));
        self.selecting = true;
        cx.notify();
    }

    fn on_mouse_move(&mut self, event: &MouseMoveEvent, _: &mut Window, cx: &mut Context<Self>) {
        if !self.selecting || event.pressed_button != Some(MouseButton::Left) {
            return;
        }
        let (point, side) = self.grid_point(event.position);
        if let Some(selection) = self.emulator.term.selection.as_mut() {
            selection.update(point, side);
            cx.notify();
        }
    }

    fn on_mouse_up(&mut self, _: &MouseUpEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.selecting = false;
        if self.emulator.term.selection.as_ref().is_some_and(Selection::is_empty) {
            self.emulator.term.selection = None;
        }
        cx.notify();
    }

    fn on_scroll(&mut self, event: &ScrollEvent, _: &mut Window, cx: &mut Context<Self>) {
        self.scroll_px += event.delta.pixel_delta(self.cell.height).y / self.cell.height;
        cx.stop_propagation();
        let lines = self.scroll_px.trunc() as i32;
        if lines == 0 {
            return;
        }
        self.scroll_px -= lines as f32;
        let mode = self.emulator.mode();
        if mode.contains(TermMode::ALT_SCREEN) && !mode.intersects(TermMode::MOUSE_MODE) {
            // Como xterm.js: en `less`, `vim`... a roda manda frechas.
            let app = mode.contains(TermMode::APP_CURSOR);
            let seq = match (lines > 0, app) {
                (true, true) => "\x1bOA",
                (true, false) => "\x1b[A",
                (false, true) => "\x1bOB",
                (false, false) => "\x1b[B",
            };
            if let Some(tx) = &self.input {
                tx.unbounded_send(Input::Data(seq.repeat(lines.unsigned_abs() as usize))).ok();
            }
        } else {
            self.emulator.term.scroll_display(Scroll::Delta(lines));
        }
        cx.notify();
    }

    fn cursor_bounds(&self) -> Bounds<Pixels> {
        let cursor = self.emulator.term.grid().cursor.point;
        let offset = self.emulator.term.grid().display_offset() as i32;
        Bounds::new(
            point(
                self.origin.x + self.cell.width * cursor.column.0 as f32,
                self.origin.y + self.cell.height * (cursor.line.0 + offset) as f32,
            ),
            self.cell,
        )
    }
}

/// Fonte monoespazo do tema.
fn mono_font(cx: &App) -> Font {
    font(cx.theme().mono_font_family.clone())
}

/// Medidas e estilo co que se pinta un frame.
struct PaintStyle {
    cell: Size<Pixels>,
    base: Font,
    palette: Palette,
    focused: bool,
}

/// Pinta un frame cunha fonte monoespazo, cada anaco na súa columna.
fn paint_frame(frame: &Frame, origin: Point<Pixels>, style: &PaintStyle, window: &mut Window, cx: &mut App) {
    let PaintStyle {
        cell,
        base,
        palette,
        focused,
    } = style;
    let (cell, focused) = (*cell, *focused);
    let font_size = px(FONT_SIZE);
    let cell_origin = |row: usize, col: usize| point(origin.x + cell.width * col as f32, origin.y + cell.height * row as f32);

    for (r, row) in frame.rows.iter().enumerate() {
        for bg in &row.backgrounds {
            window.paint_quad(fill(
                Bounds::new(cell_origin(r, bg.col), size(cell.width * bg.cols as f32, cell.height)),
                bg.color,
            ));
        }
    }

    let paint_text = |text: &str, at: Point<Pixels>, span: &Span, color: Hsla, window: &mut Window, cx: &mut App| {
        let font = Font {
            weight: if span.bold { FontWeight::BOLD } else { FontWeight::NORMAL },
            style: if span.italic { FontStyle::Italic } else { FontStyle::Normal },
            ..base.clone()
        };
        let run = TextRun {
            len: text.len(),
            font,
            color,
            background_color: None,
            underline: span.underline.then_some(UnderlineStyle {
                thickness: px(1.),
                color: Some(color),
                wavy: false,
            }),
            strikethrough: span.strike.then_some(StrikethroughStyle {
                thickness: px(1.),
                color: Some(color),
            }),
        };
        let line = window
            .text_system()
            .shape_line(SharedString::from(text.to_string()), font_size, &[run], None);
        line.paint(at, cell.height, TextAlign::Left, None, window, cx).ok();
    };

    for (r, row) in frame.rows.iter().enumerate() {
        for span in &row.spans {
            paint_text(&span.text, cell_origin(r, span.col), span, span.fg, window, cx);
        }
    }

    let Some(cursor) = &frame.cursor else { return };
    let at = cell_origin(cursor.row, cursor.col);
    let width = cell.width * cursor.cells as f32;
    let fg = palette.foreground;
    match (cursor.shape, focused) {
        (CursorShape::Block, true) => {
            window.paint_quad(fill(Bounds::new(at, size(width, cell.height)), fg));
            let span = frame.rows[cursor.row]
                .spans
                .iter()
                .find(|s| s.col <= cursor.col && cursor.col < s.col + s.cells)
                .cloned();
            if let Some(span) = span {
                paint_text(&cursor.text, at, &span, palette.background, window, cx);
            }
        }
        (CursorShape::Beam, true) => window.paint_quad(fill(Bounds::new(at, size(px(2.), cell.height)), fg)),
        (CursorShape::Underline, true) => window.paint_quad(fill(
            Bounds::new(point(at.x, at.y + cell.height - px(2.)), size(width, px(2.))),
            fg,
        )),
        _ => window.paint_quad(outline(Bounds::new(at, size(width, cell.height)), fg, BorderStyle::Solid)),
    }
}

impl Focusable for TerminalView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus.clone()
    }
}

impl Render for TerminalView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let entity = cx.entity();
        let paint_entity = entity.clone();
        div()
            .id("terminal")
            .key_context(KEY_CONTEXT)
            .track_focus(&self.focus)
            .size_full()
            .overflow_hidden()
            .cursor(CursorStyle::IBeam)
            .on_key_down(cx.listener(Self::on_key_down))
            .on_mouse_down(MouseButton::Left, cx.listener(Self::on_mouse_down))
            .on_mouse_move(cx.listener(Self::on_mouse_move))
            .on_mouse_up(MouseButton::Left, cx.listener(Self::on_mouse_up))
            .on_scroll(cx.listener(Self::on_scroll))
            .child(
                canvas(
                    move |bounds, window, cx| {
                        let base = mono_font(cx);
                        let font_size = px(FONT_SIZE);
                        let text_system = window.text_system();
                        let font_id = text_system.resolve_font(&base);
                        let cell_width = text_system
                            .advance(font_id, font_size, 'm')
                            .map(|s| s.width)
                            .unwrap_or(font_size * 0.6);
                        let cell = size(cell_width, px(LINE_HEIGHT));
                        let cols = ((bounds.size.width / cell.width).floor() as usize).max(2);
                        let rows = ((bounds.size.height / cell.height).floor() as usize).max(1);
                        let focus_first = entity.update(cx, |this, cx| {
                            this.origin = bounds.origin;
                            this.cell = cell;
                            this.set_size(cols, rows, cx);
                            (!this.focused_once).then(|| {
                                this.focused_once = true;
                                this.focus.clone()
                            })
                        });
                        if let Some(focus) = focus_first {
                            window.defer(cx, move |window, cx| window.focus(&focus, cx));
                        }
                        let palette = Palette::dokploy();
                        let view = entity.read(cx);
                        let focused = view.focus.is_focused(window);
                        let frame = view.emulator.frame(&palette);
                        let style = PaintStyle {
                            cell,
                            base,
                            palette,
                            focused,
                        };
                        (frame, style, view.focus.clone())
                    },
                    move |bounds, (frame, style, focus), window, cx| {
                        paint_frame(&frame, bounds.origin, &style, window, cx);
                        window.handle_input(&focus, ElementInputHandler::new(bounds, paint_entity), cx);
                    },
                )
                .size_full(),
            )
    }
}

/// O texto escrito (e o IME) chega por aquí; as teclas especiais van por `on_key_down`.
impl EntityInputHandler for TerminalView {
    fn text_for_range(&mut self, _: Range<usize>, _: &mut Option<Range<usize>>, _: &mut Window, _: &mut Context<Self>) -> Option<String> {
        None
    }

    fn selected_text_range(&mut self, _: bool, _: &mut Window, _: &mut Context<Self>) -> Option<UTF16Selection> {
        Some(UTF16Selection {
            range: 0..0,
            reversed: false,
        })
    }

    fn marked_text_range(&self, _: &mut Window, _: &mut Context<Self>) -> Option<Range<usize>> {
        self.marked.as_ref().map(|text| 0..text.encode_utf16().count())
    }

    fn unmark_text(&mut self, _: &mut Window, _: &mut Context<Self>) {
        self.marked = None;
    }

    fn replace_text_in_range(&mut self, _: Option<Range<usize>>, text: &str, _: &mut Window, cx: &mut Context<Self>) {
        self.marked = None;
        if !text.is_empty() {
            self.write(text.to_string(), cx);
        }
    }

    fn replace_and_mark_text_in_range(
        &mut self,
        _: Option<Range<usize>>,
        text: &str,
        _: Option<Range<usize>>,
        _: &mut Window,
        _: &mut Context<Self>,
    ) {
        self.marked = (!text.is_empty()).then(|| text.to_string());
    }

    fn bounds_for_range(&mut self, _: Range<usize>, _: Bounds<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<Bounds<Pixels>> {
        Some(self.cursor_bounds())
    }

    fn character_index_for_point(&mut self, _: Point<Pixels>, _: &mut Window, _: &mut Context<Self>) -> Option<usize> {
        None
    }
}

#[cfg(test)]
mod tests {
    use alacritty_terminal::grid::{Dimensions as _, Scroll};
    use alacritty_terminal::term::TermMode;
    use alacritty_terminal::vte::ansi::Rgb;
    use gpui_kit::hsla;

    use super::{ANSI, Background, Emulator, Palette, indexed_rgb, rgb_to_hsla};

    fn palette() -> Palette {
        Palette {
            foreground: hsla(0., 0., 1., 1.),
            background: hsla(0., 0., 0., 1.),
            selection: hsla(0., 0., 0.5, 0.3),
            ansi: ANSI.map(rgb_to_hsla),
        }
    }

    #[test]
    fn feeds_text_with_convert_eol() {
        let mut emu = Emulator::new(20, 4);
        emu.feed(b"hello\nworld");
        assert_eq!(emu.screen_text(), ["hello", "world", "", ""]);
    }

    #[test]
    fn handles_cursor_movement_and_clear() {
        let mut emu = Emulator::new(20, 3);
        emu.feed(b"abc\r\ndef");
        emu.feed(b"\x1b[1;2HX");
        assert_eq!(emu.screen_text(), ["aXc", "def", ""]);
        // `\x1bc` (o que manda `/terminal` ao conectar) limpa a pantalla.
        emu.feed(b"\x1bcok");
        assert_eq!(emu.screen_text(), ["ok", "", ""]);
    }

    #[test]
    fn answers_device_attributes() {
        let mut emu = Emulator::new(20, 3);
        emu.feed(b"\x1b[c");
        let replies = emu.take_replies();
        assert_eq!(replies.len(), 1);
        assert!(replies[0].starts_with("\x1b[?"));
    }

    #[test]
    fn frame_has_ansi_colors_and_backgrounds() {
        let mut emu = Emulator::new(20, 2);
        emu.feed(b"\x1b[31mred\x1b[0m \x1b[42mbg\x1b[0m");
        let p = palette();
        let frame = emu.frame(&p);
        let row = &frame.rows[0];
        assert_eq!(row.spans[0].text, "red");
        assert_eq!(row.spans[0].fg, p.ansi[1]);
        assert_eq!(row.spans[0].col, 0);
        let bg = row.spans.iter().find(|s| s.text.contains("bg")).unwrap();
        assert_eq!(bg.fg, p.foreground);
        assert_eq!(
            row.backgrounds,
            [Background {
                col: 4,
                cols: 2,
                color: p.ansi[2]
            }]
        );
    }

    #[test]
    fn bold_uses_bright_colors_and_inverse_swaps() {
        let mut emu = Emulator::new(20, 2);
        emu.feed(b"\x1b[1;34mB\x1b[0m\x1b[7mI\x1b[0m");
        let p = palette();
        let row = &emu.frame(&p).rows[0];
        assert_eq!(row.spans[0].fg, p.ansi[12]);
        assert!(row.spans[0].bold);
        assert_eq!(row.spans[1].fg, p.background);
        assert_eq!(row.backgrounds[0].color, p.foreground);
    }

    #[test]
    fn indexed_and_truecolor() {
        assert_eq!(indexed_rgb(16), Rgb { r: 0, g: 0, b: 0 });
        assert_eq!(indexed_rgb(196), Rgb { r: 255, g: 0, b: 0 });
        assert_eq!(indexed_rgb(232), Rgb { r: 8, g: 8, b: 8 });
        let mut emu = Emulator::new(20, 2);
        emu.feed(b"\x1b[38;2;10;20;30mT");
        let p = palette();
        assert_eq!(emu.frame(&p).rows[0].spans[0].fg, rgb_to_hsla(Rgb { r: 10, g: 20, b: 30 }));
    }

    #[test]
    fn wide_chars_get_their_own_span() {
        let mut emu = Emulator::new(20, 2);
        emu.feed("a漢b".as_bytes());
        let row = &emu.frame(&palette()).rows[0];
        let cols: Vec<(usize, &str)> = row.spans.iter().map(|s| (s.col, s.text.as_str())).collect();
        assert_eq!(cols, [(0, "a"), (1, "漢"), (3, "b")]);
    }

    #[test]
    fn cursor_follows_and_hides() {
        let mut emu = Emulator::new(20, 3);
        emu.feed(b"ab\r\nc");
        let cursor = emu.frame(&palette()).cursor.unwrap();
        assert_eq!((cursor.row, cursor.col), (1, 1));
        emu.feed(b"\x1b[?25l");
        assert_eq!(emu.frame(&palette()).cursor, None);
    }

    #[test]
    fn scrollback_and_resize() {
        let mut emu = Emulator::new(10, 2);
        emu.feed(b"1\n2\n3\n4");
        assert_eq!(emu.screen_text(), ["3", "4"]);
        emu.term.scroll_display(Scroll::Delta(1));
        assert_eq!(emu.screen_text(), ["2", "3"]);
        emu.term.scroll_display(Scroll::Bottom);
        emu.resize(10, 4);
        assert_eq!(emu.term.screen_lines(), 4);
    }

    #[test]
    fn app_cursor_mode_is_tracked() {
        let mut emu = Emulator::new(10, 2);
        assert!(!emu.mode().contains(TermMode::APP_CURSOR));
        emu.feed(b"\x1b[?1h");
        assert!(emu.mode().contains(TermMode::APP_CURSOR));
    }
}
