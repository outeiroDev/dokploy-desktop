//! Guion de probas manuais (só builds debug): `DOKPLOY_DESK_SCRIPT=<ficheiro>` reproduce
//! clics e teclas sobre a ventá para revisar fluxos sen tocar o rato do escritorio.
//!
//! Unha orde por liña (`#` comenta):
//! - `wait <ms>`
//! - `click <x> <y>`: clic esquerdo en píxeles lóxicos da ventá
//! - `move <x> <y>`: mover o punteiro (hover)
//! - `scroll <x> <y> <dy>`: roda do rato en (x, y); `dy` negativo baixa
//! - `key <tecla>`: formato de `Keystroke::parse` (`enter`, `ctrl-c`, `down`...)
//! - `type <texto>`: escribe o texto carácter a carácter
//! - `exec <orde>`: executa unha orde do sistema (`sh -c`), p.ex. unha captura
//! - `quit`

use std::time::Duration;

use gpui_kit::*;

enum Step {
    Wait(u64),
    Click(f32, f32),
    Move(f32, f32),
    Scroll(f32, f32, f32),
    Key(String),
    Type(String),
    Exec(String),
    Quit,
}

fn parse(script: &str) -> Vec<Step> {
    script
        .lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
        .filter_map(|line| {
            let (cmd, rest) = line.split_once(' ').unwrap_or((line, ""));
            let xy = || {
                let mut it = rest.split_whitespace().filter_map(|n| n.parse::<f32>().ok());
                Some((it.next()?, it.next()?))
            };
            Some(match cmd {
                "wait" => Step::Wait(rest.trim().parse().ok()?),
                "click" => xy().map(|(x, y)| Step::Click(x, y))?,
                "move" => xy().map(|(x, y)| Step::Move(x, y))?,
                "scroll" => {
                    let n: Vec<f32> = rest.split_whitespace().filter_map(|n| n.parse().ok()).collect();
                    match n[..] {
                        [x, y, dy] => Step::Scroll(x, y, dy),
                        _ => return None,
                    }
                }
                "key" => Step::Key(rest.trim().to_string()),
                "type" => Step::Type(rest.to_string()),
                "exec" => Step::Exec(rest.to_string()),
                "quit" => Step::Quit,
                _ => {
                    eprintln!("dev_script: orde descoñecida: {line}");
                    return None;
                }
            })
        })
        .collect()
}

/// `Keystroke::parse` pide `&'static str`; o guion é curto e só vive en debug.
fn leak(s: &str) -> &'static str {
    Box::leak(s.to_string().into_boxed_str())
}

/// Lanza o guion se hai `DOKPLOY_DESK_SCRIPT`.
pub fn run(window: AnyWindowHandle, cx: &mut App) {
    if !cfg!(debug_assertions) {
        return;
    }
    let Ok(path) = std::env::var("DOKPLOY_DESK_SCRIPT") else { return };
    let script = match std::fs::read_to_string(&path) {
        Ok(s) => s,
        Err(err) => return eprintln!("dev_script: {path}: {err}"),
    };
    let steps = parse(&script);
    cx.spawn(async move |cx| {
        for step in steps {
            let input = |cx: &mut AsyncApp, f: &dyn Fn(&mut Window, &mut App)| {
                cx.update_window(window, |_, window, cx| {
                    f(window, cx);
                    window.refresh();
                })
                .ok();
            };
            match step {
                Step::Wait(ms) => cx.background_executor().timer(Duration::from_millis(ms)).await,
                Step::Move(x, y) => input(cx, &|window, cx| {
                    window.dispatch_event(
                        PlatformInput::MouseMove(MouseMoveEvent {
                            position: point(px(x), px(y)),
                            pressed_button: None,
                            modifiers: Modifiers::default(),
                        }),
                        cx,
                    );
                }),
                Step::Scroll(x, y, dy) => input(cx, &|window, cx| {
                    window.dispatch_event(
                        PlatformInput::Scroll(ScrollEvent {
                            position: point(px(x), px(y)),
                            delta: ScrollDelta::Pixels(point(px(0.), px(dy))),
                            modifiers: Modifiers::default(),
                            touch_phase: TouchPhase::Moved,
                            source: ScrollSource::default(),
                        }),
                        cx,
                    );
                }),
                Step::Click(x, y) => {
                    let position = point(px(x), px(y));
                    input(cx, &|window, cx| {
                        window.dispatch_event(
                            PlatformInput::MouseMove(MouseMoveEvent {
                                position,
                                pressed_button: None,
                                modifiers: Modifiers::default(),
                            }),
                            cx,
                        );
                        window.dispatch_event(
                            PlatformInput::MouseDown(MouseDownEvent {
                                button: MouseButton::Left,
                                position,
                                modifiers: Modifiers::default(),
                                click_count: 1,
                                first_mouse: false,
                            }),
                            cx,
                        );
                    });
                    cx.background_executor().timer(Duration::from_millis(60)).await;
                    input(cx, &|window, cx| {
                        window.dispatch_event(
                            PlatformInput::MouseUp(MouseUpEvent {
                                button: MouseButton::Left,
                                position,
                                modifiers: Modifiers::default(),
                                click_count: 1,
                            }),
                            cx,
                        );
                    });
                }
                Step::Key(key) => match Keystroke::parse(leak(&key)) {
                    Ok(k) => input(cx, &|window, cx| {
                        window.dispatch_keystroke(k.clone(), cx);
                    }),
                    Err(err) => eprintln!("dev_script: tecla {key}: {err}"),
                },
                Step::Type(text) => {
                    for ch in text.chars() {
                        let key = if ch == ' ' { "space".to_string() } else { ch.to_string() };
                        if let Ok(mut k) = Keystroke::parse(leak(&key)) {
                            k.key_char = Some(ch.to_string());
                            input(cx, &|window, cx| {
                                window.dispatch_keystroke(k.clone(), cx);
                            });
                        }
                        cx.background_executor().timer(Duration::from_millis(15)).await;
                    }
                }
                Step::Exec(cmd) => {
                    let status = std::process::Command::new("sh").arg("-c").arg(&cmd).status();
                    eprintln!("dev_script: exec {cmd} -> {status:?}");
                }
                Step::Quit => {
                    cx.update(|cx| cx.quit());
                    break;
                }
            }
        }
    })
    .detach();
}

#[cfg(test)]
mod tests {
    use super::{Step, parse};

    #[test]
    fn parses_steps_and_skips_comments() {
        let steps = parse("# x\nwait 100\nclick 10 20.5\nkey ctrl-c\ntype a b\nbogus\nquit\n");
        assert_eq!(steps.len(), 5);
        assert!(matches!(steps[1], Step::Click(x, y) if x == 10. && y == 20.5));
        assert!(matches!(&steps[3], Step::Type(t) if t == "a b"));
    }
}
