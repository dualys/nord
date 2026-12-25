use std::process::Command;

use font8x8::{BASIC_FONTS, UnicodeFonts};
use minifb::{Key, KeyRepeat, Window, WindowOptions};
use plan::PlanInstance;
use wuu::{Direction, Grid, PromptKey, Rect, ScreenData, Tile, TileAction, TileMenu, TileTheme};
mod plan;
const GAP: usize = 4;

const TILES: [Tile<'static>; 4] = [
    Tile::new("term", "Terminal", Some('t'), (80, 160, 255)),
    Tile::new("edit", "Editor", Some('e'), (120, 220, 120)),
    Tile::new("plan", "Plan Manager", Some('p'), (255, 180, 60)),
    Tile::new("logs", "System Logs", Some('l'), (200, 100, 255)),
];

struct PanelBg {
    pixels: Vec<u32>,
    width: usize,
    height: usize,
}

fn main() {
    let (width, height) = detect_resolution();

    // Charge jusqu'à 4 fonds d'écran (un par panel : 0=HG, 1=HD, 2=BG, 3=BD)
    let mut args = std::env::args().skip(1);
    let panel_bgs: [Option<PanelBg>; 4] =
        std::array::from_fn(|_| args.next().and_then(|path| load_panel_bg(&path)));

    let mut window = Window::new(
        "nord",
        width,
        height,
        WindowOptions {
            borderless: true,
            title: false,
            ..WindowOptions::default()
        },
    )
    .expect("impossible d'ouvrir la fenêtre X11");

    window.set_target_fps(60);

    let mut scale: usize = if width >= 2560 {
        3
    } else if width >= 1600 {
        2
    } else {
        1
    };

    let mut buffer = vec![0u32; width * height];
    let mut grid = Grid::new();
    let mut menus = [TileMenu::new(2); 4];
    let mut panel_apps: [&str; 4] = ["[vide]"; 4];
    let mut panel_plans: [Option<PlanInstance>; 4] = [None, None, None, None];
    let mut fuse_mode = false;
    let theme = TileTheme::default();

    let glyph = |ch: char| BASIC_FONTS.get(ch).unwrap_or([0; 8]);

    while window.is_open() {
        let ctrl = window.is_key_down(Key::LeftCtrl) || window.is_key_down(Key::RightCtrl);
        let alt = window.is_key_down(Key::LeftAlt) || window.is_key_down(Key::RightAlt);

        for key in window.get_keys_pressed(KeyRepeat::No) {
            if ctrl && key == Key::Q {
                return;
            }

            let active = grid.focused();

            if menus[active].is_open() {
                if let Some(pk) = map_key(key, ctrl, alt) {
                    if let TileAction::Selected(tile) = menus[active].handle_key(pk, &TILES) {
                        panel_apps[active] = tile.label;
                        let wasm_path = format!("plans/{}.wasm", tile.id);
                        panel_plans[active] = match PlanInstance::from_file(&wasm_path) {
                            Ok(instance) => Some(instance),
                            Err(err) => {
                                eprintln!("[panel {active}] {wasm_path}: {err}");
                                None
                            }
                        };
                    }
                }
                continue;
            }

            if fuse_mode {
                match key {
                    Key::H => {
                        grid.fuse(Direction::Left);
                    }
                    Key::L => {
                        grid.fuse(Direction::Right);
                    }
                    Key::K => {
                        grid.fuse(Direction::Up);
                    }
                    Key::J => {
                        grid.fuse(Direction::Down);
                    }
                    Key::Q => {
                        grid.reset_fusion();
                    }
                    _ => {}
                }
                fuse_mode = false;
                continue;
            }

            match key {
                Key::Space => menus[active].toggle(),
                Key::F if ctrl => fuse_mode = true,
                Key::Z if alt => grid.toggle_zen(),
                Key::H if ctrl => {
                    grid.focus(Direction::Left);
                }
                Key::L if ctrl => {
                    grid.focus(Direction::Right);
                }
                Key::K if ctrl => {
                    grid.focus(Direction::Up);
                }
                Key::J if ctrl => {
                    grid.focus(Direction::Down);
                }

                Key::Equal | Key::NumPadPlus => scale = (scale + 1).min(4),
                Key::Minus | Key::NumPadMinus => scale = scale.saturating_sub(1).max(1),
                other => {
                    if !ctrl && !alt {
                        if let Some(ref mut plan) = panel_plans[active] {
                            if let Some(code) = map_wasm_key(other) {
                                plan.on_key(code);
                            }
                        }
                    }
                }
            }
        }

        {
            // SAFETY: `buffer` reste vivant et exclusivement emprunté le temps de ce bloc.
            let mut screen = unsafe {
                ScreenData::from_raw_parts(
                    buffer.as_mut_ptr().cast(),
                    buffer.len() * 4,
                    width,
                    height,
                    width * 4,
                )
                .unwrap()
            };

            let area = screen.rect();
            screen.full_viewport().fill_rect(area, theme.background);

            for panel_id in 0..4 {
                let Some(rect) = grid.panel_rect(panel_id, area, GAP) else {
                    continue;
                };
                let is_focused = grid.focused() == panel_id;
                let mut vp = screen.viewport(rect);

                if menus[panel_id].is_open() {
                    menus[panel_id].render_with_font(&mut vp, &TILES, &theme, scale, glyph);
                } else {
                    if let Some(ref bg) = panel_bgs[panel_id] {
                        vp.blit_scaled(&bg.pixels, bg.width, bg.height);
                    } else {
                        let (w, h) = vp.size();
                        vp.fill_rect(Rect::new(0, 0, w, h), theme.background);
                    }

                    if let Some(ref mut plan) = panel_plans[panel_id] {
                        plan.render(&mut vp, scale, glyph);
                    } else {
                        vp.draw_text_8x8_scaled(
                            12,
                            12,
                            panel_apps[panel_id],
                            scale,
                            theme.text,
                            glyph,
                        );
                        if is_focused {
                            vp.draw_text_8x8_scaled(
                                12,
                                12 + 12 * scale,
                                "Space: menu | +/-: scale",
                                scale,
                                theme.text_muted,
                                glyph,
                            );
                        }
                    }
                }

                let (w, h) = vp.size();
                let border = if is_focused {
                    theme.border_selected
                } else {
                    theme.border
                };
                vp.draw_border(Rect::new(0, 0, w, h), border);
            }
        }
        window
            .update_with_buffer(&buffer, width, height)
            .expect("erreur de rafraîchissement du framebuffer");
    }
}
/// Détecte la résolution X11 courante via `xrandr --current` (fallback 1366x768).
fn detect_resolution() -> (usize, usize) {
    let Ok(output) = Command::new("xrandr").arg("--current").output() else {
        return (1366, 768);
    };
    let text = String::from_utf8_lossy(&output.stdout);
    if let Some(after) = text.split("current ").nth(1) {
        let mut parts = after.split_whitespace();
        let w = parts.next().and_then(|s| s.parse::<usize>().ok());
        let _x = parts.next();
        let h = parts
            .next()
            .map(|s| s.trim_end_matches(','))
            .and_then(|s| s.parse::<usize>().ok());
        if let (Some(w), Some(h)) = (w, h) {
            if w > 0 && h > 0 {
                return (w, h);
            }
        }
    }
    (1366, 768)
}

/// Charge une image PNG/JPG brute en `0x00RRGGBB` pour un panel.
fn load_panel_bg(path: &str) -> Option<PanelBg> {
    let img = image::open(path).ok()?.to_rgb8();
    let (w, h) = img.dimensions();
    let pixels = img
        .pixels()
        .map(|p| ((p[0] as u32) << 16) | ((p[1] as u32) << 8) | (p[2] as u32))
        .collect();
    Some(PanelBg {
        pixels,
        width: w as usize,
        height: h as usize,
    })
}

fn map_key(key: Key, ctrl: bool, alt: bool) -> Option<PromptKey> {
    if ctrl {
        return match key {
            Key::H => Some(PromptKey::Control('h')),
            Key::J => Some(PromptKey::Control('j')),
            Key::K => Some(PromptKey::Control('k')),
            Key::L => Some(PromptKey::Control('l')),
            _ => None,
        };
    }
    let ch = match key {
        Key::A => Some('a'),
        Key::B => Some('b'),
        Key::C => Some('c'),
        Key::D => Some('d'),
        Key::E => Some('e'),
        Key::F => Some('f'),
        Key::G => Some('g'),
        Key::H => Some('h'),
        Key::I => Some('i'),
        Key::J => Some('j'),
        Key::K => Some('k'),
        Key::L => Some('l'),
        Key::M => Some('m'),
        Key::N => Some('n'),
        Key::O => Some('o'),
        Key::P => Some('p'),
        Key::Q => Some('q'),
        Key::R => Some('r'),
        Key::S => Some('s'),
        Key::T => Some('t'),
        Key::U => Some('u'),
        Key::V => Some('v'),
        Key::W => Some('w'),
        Key::X => Some('x'),
        Key::Y => Some('y'),
        Key::Z => Some('z'),
        _ => None,
    };
    if let Some(c) = ch {
        return Some(if alt {
            PromptKey::Alt(c)
        } else {
            PromptKey::Character(c)
        });
    }
    match key {
        Key::Enter => Some(PromptKey::Enter),
        Key::Escape => Some(PromptKey::Escape),
        Key::Backspace => Some(PromptKey::Backspace),
        Key::Left => Some(PromptKey::Left),
        Key::Right => Some(PromptKey::Right),
        Key::Up => Some(PromptKey::Up),
        Key::Down => Some(PromptKey::Down),
        _ => None,
    }
}
fn map_wasm_key(key: Key) -> Option<i32> {
    match key {
        Key::Enter => Some(10),
        Key::Escape => Some(27),
        Key::Backspace => Some(8),
        Key::Up => Some(0x100),
        Key::Down => Some(0x101),
        Key::Left => Some(0x102),
        Key::Right => Some(0x103),
        Key::A => Some('a' as i32),
        Key::B => Some('b' as i32),
        Key::C => Some('c' as i32),
        Key::D => Some('d' as i32),
        Key::E => Some('e' as i32),
        Key::F => Some('f' as i32),
        Key::G => Some('g' as i32),
        Key::H => Some('h' as i32),
        Key::I => Some('i' as i32),
        Key::J => Some('j' as i32),
        Key::K => Some('k' as i32),
        Key::L => Some('l' as i32),
        Key::M => Some('m' as i32),
        Key::N => Some('n' as i32),
        Key::O => Some('o' as i32),
        Key::P => Some('p' as i32),
        Key::Q => Some('q' as i32),
        Key::R => Some('r' as i32),
        Key::S => Some('s' as i32),
        Key::T => Some('t' as i32),
        Key::U => Some('u' as i32),
        Key::V => Some('v' as i32),
        Key::W => Some('w' as i32),
        Key::X => Some('x' as i32),
        Key::Y => Some('y' as i32),
        Key::Z => Some('z' as i32),
        _ => None,
    }
}
