//! crew-render: winit window + wgpu surface + glyphon text.
mod bgruns;
mod blend;
mod bloom;
mod boxglyph;
mod cellcols;
mod cellgrid;
mod celltext;
mod cellveil;
pub mod color;
mod corners;
mod crt;
mod crtchain;
mod deco;
mod embedfont;
mod fadepass;
mod fontlist;
mod fontverify;
mod frame;
mod glass;
mod glyphmap;
mod gpu;
mod gridbase;
pub mod holo;
mod images;
mod ligature;
#[cfg(test)]
mod ligature_tests;
pub mod notch;
mod outlinegrow;
mod outlineink;
mod paint;
mod picture;
mod popupback;
mod postfx;
mod prewarm;
mod quads;
mod relief;
pub use relief::SHADOW_ROOM as RELIEF_SHADOW_ROOM;
mod renderer;
mod roundborder;
mod rules;
mod scene;
mod scenecache;
mod scenetarget;
mod scriptplace;
mod scriptrun;
mod scriptshape;
mod scrollclip;
mod sizeadjust;
mod smoothing;
mod solidcard;
pub mod stage3d;
mod stage3dblit;
mod stage3dprism;
mod stage3dscene;
mod stretch;
mod textgamma;
mod textprep;
mod textsize;
pub use cellgrid::CellGrid;

/// How far in from a card's rect its frame's `│` and `─` strokes are
/// centred, per axis — what a layout needs to space cards by their LINES
/// rather than their rects.
pub fn stroke_inset(cell_w: f32, cell_h: f32) -> (f32, f32) {
    scene::stroke_inset(cell_w, cell_h)
}
pub use cellgrid::CellView;
pub use celltext::CELL_H_RATIO;
pub use corners::radius as corner_radius;
pub use crtchain::{premultiplies, CrtChain};
pub use embedfont::font_system;
pub use fadepass::FadePass;
pub use glass::{GlassCard, GlassLayer};
pub use glyphmap::has_glyph;
pub use paint::Paint;
pub use picture::{Picture, Pixels};
pub use renderer::Renderer;
pub use scene::PaneScene;
pub use smoothing::DEFAULT_SMOOTH;
pub use solidcard::SolidCardPass;
pub use textgamma::DEFAULT_TEXT_GAMMA;
pub use textsize::TextSize;

/// Sorted, de-duplicated names of every installed monospace font family —
/// flagged/name-matched candidates verified to render fixed-pitch Latin (see
/// [`fontlist`]). GPU-free (builds its own font database), so diagnostics
/// like `crew --list-fonts` can call it without a window.
pub fn list_monospace_families() -> Vec<String> {
    // No grid here, so screen at a nominal 16px cell — `snaps_to_cells` is
    // scale-invariant for a fixed-pitch face (its advance is a constant
    // fraction of the size), so this reports what the app will accept.
    const SIZE: f32 = 16.0;
    let cell_w = (SIZE * celltext::CELL_W_RATIO).round();
    let mut fs = embedfont::font_system();
    let mut fams = fontlist::monospace_families(&mut fs);
    fams.retain(|f| fontverify::snaps_to_cells(&mut fs, f, SIZE, cell_w, 600));
    fams
}
