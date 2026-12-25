use font8x8::{BASIC_FONTS, UnicodeFonts};
use minifb::{Key, KeyRepeat, Window, WindowOptions};
use wuu::{Direction, Grid, PromptKey, Rect, ScreenData, Tile, TileAction, TileMenu, TileTheme};

const WIDTH: usize = 960;
const HEIGHT: usize = 600;
const GAP: usize = 4;

const TILES: [Tile<'static>; 4] = [
    Tile::new("term", "Terminal", Some('t'), (80, 160, 255)),
    Tile::new("edit", "Editor", Some('e'), (120, 220, 120)),
    Tile::new("plan", "Plan Manager", Some('p'), (255, 180, 60)),
    Tile::new("logs", "System Logs", Some('l'), (200, 100, 255)),
];

fn main() {
    let mut window = Window::new(
        "nord - wuu 2x2 Grid (Ctrl+h/j/k/l focus | Space menu | Alt+z zen | Ctrl+q quit)",
        WIDTH,
        HEIGHT,
        WindowOptions::default(),
    )
    .expect("impossible d'ouvrir la fenêtre X11");

    window.set_target_fps(60);
    let mut scale: usize = 2;
    let mut buffer = vec![0u32; WIDTH * HEIGHT];
    let mut grid = Grid::new();
    let mut menus = [TileMenu::new(2); 4];
    let mut panel_apps: [&str; 4] = ["[vide]"; 4];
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
                _ => {}
            }
        }

        {
            // SAFETY: `buffer` reste vivant et exclusivement emprunté le temps de ce bloc.
            let mut screen = unsafe {
                ScreenData::from_raw_parts(
                    buffer.as_mut_ptr().cast(),
                    buffer.len() * 4,
                    WIDTH,
                    HEIGHT,
                    WIDTH * 4,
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
                    let (w, h) = vp.size();
                    vp.fill_rect(Rect::new(0, 0, w, h), theme.background);
                    vp.draw_text_8x8_scaled(12, 12, panel_apps[panel_id], scale, theme.text, glyph);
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
            .update_with_buffer(&buffer, WIDTH, HEIGHT)
            .expect("erreur de rafraîchissement du framebuffer");
    }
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
