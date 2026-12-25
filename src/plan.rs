use std::path::Path;
use wasmi::{Caller, Engine, Linker, Module, Store, TypedFunc};
use wuu::{Rect, Viewport};

pub struct PlanInstance {
    store: Store<HostState>,
    render_fn: TypedFunc<(i32, i32), ()>,
    on_key_fn: Option<TypedFunc<i32, ()>>,
}
/// Commandes de dessin émises par un Plan WASM vers son panel.
enum DrawCmd {
    FillRect {
        x: usize,
        y: usize,
        w: usize,
        h: usize,
        rgb: (u8, u8, u8),
    },
    DrawText {
        x: usize,
        y: usize,
        text: String,
        rgb: (u8, u8, u8),
    },
}

struct HostState {
    cmds: Vec<DrawCmd>,
}

impl PlanInstance {
    /// Envoie un code touche au Plan WASM s'il exporte `on_key(i32)`.
    pub fn on_key(&mut self, code: i32) {
        if let Some(ref f) = self.on_key_fn {
            let _ = f.call(&mut self.store, code);
        }
    }

    /// Charge et instancie un fichier `.wasm` en exposant les primitives `env::fill_rect` et `env::draw_text`.
    pub fn from_file(path: impl AsRef<Path>) -> Result<Self, String> {
        let wasm_bytes =
            std::fs::read(path.as_ref()).map_err(|e| format!("lecture wasm impossible: {e}"))?;

        let engine = Engine::default();
        let module =
            Module::new(&engine, &wasm_bytes).map_err(|e| format!("module wasm invalide: {e}"))?;

        let mut store = Store::new(&engine, HostState { cmds: Vec::new() });
        let mut linker = <Linker<HostState>>::new(&engine);

        // env::fill_rect(x, y, w, h, rgb_0xRRGGBB)
        linker
            .func_wrap(
                "env",
                "fill_rect",
                |mut caller: Caller<'_, HostState>, x: i32, y: i32, w: i32, h: i32, rgb: i32| {
                    caller.data_mut().cmds.push(DrawCmd::FillRect {
                        x: x.max(0) as usize,
                        y: y.max(0) as usize,
                        w: w.max(0) as usize,
                        h: h.max(0) as usize,
                        rgb: unpack_rgb(rgb as u32),
                    });
                },
            )
            .map_err(|e| format!("link fill_rect: {e}"))?;

        // env::draw_text(x, y, ptr, len, rgb_0xRRGGBB)
        linker
            .func_wrap(
                "env",
                "draw_text",
                |mut caller: Caller<'_, HostState>,
                 x: i32,
                 y: i32,
                 ptr: i32,
                 len: i32,
                 rgb: i32| {
                    let Some(mem) = caller.get_export("memory").and_then(|e| e.into_memory())
                    else {
                        return;
                    };
                    let start = ptr.max(0) as usize;
                    let size = len.max(0) as usize;
                    let mut buf = vec![0u8; size];
                    if mem.read(&caller, start, &mut buf).is_ok() {
                        if let Ok(text) = String::from_utf8(buf) {
                            caller.data_mut().cmds.push(DrawCmd::DrawText {
                                x: x.max(0) as usize,
                                y: y.max(0) as usize,
                                text,
                                rgb: unpack_rgb(rgb as u32),
                            });
                        }
                    }
                },
            )
            .map_err(|e| format!("link draw_text: {e}"))?;

        let instance = linker
            .instantiate_and_start(&mut store, &module)
            .map_err(|e| format!("instanciation wasm: {e}"))?;

        let render_fn = instance
            .get_typed_func::<(i32, i32), ()>(&store, "render")
            .map_err(|e| format!("export `render(i32, i32)` manquant: {e}"))?;
        let on_key_fn = instance.get_typed_func::<i32, ()>(&store, "on_key").ok();

        Ok(Self {
            store,
            render_fn,
            on_key_fn,
        })
    }

    /// Exécute `render(w, h)` dans le Plan WASM et dessine le résultat dans le `Viewport`.
    pub fn render<F>(&mut self, vp: &mut Viewport<'_>, scale: usize, mut glyph: F)
    where
        F: FnMut(char) -> [u8; 8],
    {
        let (w, h) = vp.size();
        self.store.data_mut().cmds.clear();

        if self
            .render_fn
            .call(&mut self.store, (w as i32, h as i32))
            .is_err()
        {
            return;
        }

        for cmd in &self.store.data().cmds {
            match cmd {
                DrawCmd::FillRect { x, y, w, h, rgb } => {
                    vp.fill_rect(Rect::new(*x, *y, *w, *h), *rgb);
                }
                DrawCmd::DrawText { x, y, text, rgb } => {
                    vp.draw_text_8x8_scaled(*x, *y, text, scale, *rgb, &mut glyph);
                }
            }
        }
    }
}

#[inline]
const fn unpack_rgb(rgb: u32) -> (u8, u8, u8) {
    (
        ((rgb >> 16) & 0xFF) as u8,
        ((rgb >> 8) & 0xFF) as u8,
        (rgb & 0xFF) as u8,
    )
}
