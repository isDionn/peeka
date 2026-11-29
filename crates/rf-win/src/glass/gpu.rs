//! The glass renderer: device, shaders, the constant buffer, the region pyramid, and the offscreen path. Everything here is
//! plain D3D11 on a device the caller owns; no window, no swap chain, no DirectComposition (those live in `engine.rs`).
//!
//! The live path and `render_offscreen` call the same functions (`prep`, `glass_pass`), so a picture made offscreen is what a window gets.

use std::ffi::c_void;

use super::{LookParams, MAX_LENSES, Shadow, luma};

use windows::Win32::Foundation::{HMODULE, RECT};
use windows::Win32::Graphics::Direct3D::Fxc::{D3DCOMPILE_IEEE_STRICTNESS, D3DCOMPILE_OPTIMIZATION_LEVEL3, D3DCompile};
use windows::Win32::Graphics::Direct3D::{
    D3D_DRIVER_TYPE, D3D_DRIVER_TYPE_HARDWARE, D3D_DRIVER_TYPE_UNKNOWN, D3D_DRIVER_TYPE_WARP, D3D_FEATURE_LEVEL_11_0,
    D3D_FEATURE_LEVEL_11_1, D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST, D3D_SRV_DIMENSION_TEXTURE2D, ID3DBlob,
};
use windows::Win32::Graphics::Direct3D11::*;
use windows::Win32::Graphics::Dxgi::Common::{DXGI_FORMAT, DXGI_FORMAT_B8G8R8A8_UNORM, DXGI_FORMAT_R10G10B10A2_UNORM, DXGI_SAMPLE_DESC};
use windows::Win32::Graphics::Dxgi::IDXGIAdapter;
use windows::core::{Interface, PCSTR};

type R<T> = windows::core::Result<T>;

pub(super) const SHADER_SRC: &str = include_str!("glass.hlsl");

/// Levels of the blur pyramid (0 = sharp), as in the experiment.
const MAX_LEVELS: u32 = 9;
/// The region is allocated in steps of this many pixels, so a live resize does not reallocate at every step.
const REGION_STEP: u32 = 256;
/// The loop guard reads back the first pyramid level at most this wide.
const GUARD_WIDTH: u32 = 160;

// ---------------------------------------------------------------------------------------------------------------------------------
// The look
// ---------------------------------------------------------------------------------------------------------------------------------

/// The numbers of the "Regular" preset of the optical model (see the header of glass.hlsl). Lengths are CSS px (96 dpi).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Look {
    pub depth: f32,
    pub bezel: f32,
    pub max_bezel: f32,
    pub zoom: f32,
    pub dispersion: f32,
    /// Gaussian deviation of the frost, CSS px.
    pub blur: f32,
    pub saturate: f32,
    pub lum: f32,
    pub contrast: f32,
    pub tint: [f32; 4],
    pub rim: f32,
    pub rim_width: f32,
    pub shade: f32,
    /// Direction of the rim light in degrees; y points down, so -135 is the top left.
    pub light: f32,
    /// Share of the frost left at the very edge of the glass (it grows to the whole frost across the rim). The bending happens in the
    /// rim, and frost hides it: the smaller this is, the more of the bending is seen.
    pub rim_frost: f32,
    /// The look of the lenses (selection pills) drawn on top of this glass.
    pub lens: LensLook,
}

/// The look of a lens: the clear, sharp piece in the frosted pane. Lengths are CSS px. These are starting values the user judges live.
/// The lens does not follow the settings itself (only through the pane it sits in: its grade is the window's, and in the light theme its
/// white veil is measured from the pane's tint).
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct LensLook {
    /// Gaussian deviation of the frost inside the lens (the window's glass around it has about 10): nearly none, so the lens is clear.
    pub frost: f32,
    /// The rim is `min(rim_max, rim_frac * the short side)` wide.
    pub rim_max: f32,
    pub rim_frac: f32,
    /// Thickness of the lens as a share of its rim width (the window's glass has 1.6).
    pub depth: f32,
    pub zoom: f32,
    /// Brightness factor on top of the window's grade.
    pub bright: f32,
    pub tint: [f32; 4],
    /// Strength of the highlight line along the edge (strongest where the light comes from) and of the faint dark line inside the
    /// opposite side.
    pub highlight: f32,
    pub dark_line: f32,
    /// The soft shadow the lens throws on the glass around it: opacity at most, offset down, blur radius (a CSS box-shadow's).
    pub shadow: f32,
    pub shadow_dy: f32,
    pub shadow_blur: f32,
}

impl LensLook {
    /// `pane_tint` is the alpha of the tint of the window glass the lens sits in. In the dark theme the lens has its own faint white. In
    /// the light theme its white veil is 40 % of what the pane leaves clear (0.82 over the default pane's 0.70), so a selection is the
    /// lighter piece at every tint setting: with a veil lighter than the pane's own it would be the darker one (it was, at 0.35 over
    /// 0.70), and a fixed veil would fall below the pane when the tint is raised.
    pub(super) fn regular(dark: bool, pane_tint: f32) -> LensLook {
        LensLook {
            // 1.5 at first: so clear that text behind the window (an editor on the second monitor) read through the pill and mixed with
            // the row's own label. 4 is still far sharper than the pane's 10 and blurs letters away.
            frost: 4.0,
            rim_max: 10.0,
            rim_frac: 0.45,
            depth: 0.9,
            zoom: 1.04,
            bright: 1.08,
            tint: [1.0, 1.0, 1.0, if dark { 0.10 } else { pane_tint + (1.0 - pane_tint) * 0.4 }],
            highlight: 0.6,
            dark_line: 0.2,
            shadow: 0.22,
            shadow_dy: 1.5,
            shadow_blur: 8.0,
        }
    }
}

/// A value that is `def` at `at` on the 0..=100 scale, `lo` at 0 and `hi` at 100, straight lines between. Exactly `def` at `at`, so
/// the default setting gives the shipped numbers to the last bit.
fn piece(v: f32, at: f32, lo: f32, def: f32, hi: f32) -> f32 {
    if v <= at { def + (def - lo) * (v / at - 1.0) } else { def + (hi - def) * ((v - at) / (100.0 - at)) }
}

/// A shape whose short side is this many CSS px or more keeps the window's rim as it is: its band is capped by `max_bezel` (44 px)
/// long before the shape's own size matters.
pub(super) const RIM_BOUND_BELOW: f32 = 160.0;
/// The share of a small shape's short side the rim band may take at most.
pub(super) const RIM_SHARE_MAX: f32 = 1.0 / 3.0;

/// The width of the rim band in CSS px for a glass of this short side (CSS px): what the shader works out, `max(4, min(max_bezel,
/// short * bezel))`. Written down so that the rule can be tested without a picture.
#[cfg(test)]
pub(super) fn rim_width(look: &Look, short_side_css: f32) -> f32 {
    4.0f32.max(look.max_bezel.min(short_side_css * look.bezel))
}

impl Look {
    /// This look for a shape of the given short side (CSS px). The rim was tuned for a whole window, where its band (a share of the
    /// short side, at most 44 px) is a thin strip along the edge. On a small piece (a dock island of 48 or 72 px) the same share of the
    /// short side (42 %) is nearly all of it: the bent band covered the whole island and the piece looked like marble, or, when the
    /// rim was made weaker and frostier to cure that, like flat grey. What keeps the character of the glass is the optics, not
    /// weakening them: the same thickness ratio, the same frost, the same rim light, and a band that is bounded by the shape, at most
    /// a third of its short side, so that a clear, frosted centre is left. A shape of `RIM_BOUND_BELOW` or more (every window) comes
    /// back unchanged, to the bit.
    pub(super) fn sized(self, short_side_css: f32) -> Look {
        // a number that is not a number also leaves the look alone
        if short_side_css.is_nan() || short_side_css >= RIM_BOUND_BELOW {
            return self;
        }
        Look { bezel: self.bezel.min(RIM_SHARE_MAX), ..self }
    }

    /// This look with the rim band capped at `cap` CSS px (`None`: as it is). The band is `max(4, min(max_bezel, short * bezel))`, so
    /// a small panel that wants a THIN edge (the dock's hover preview: a thick bent band under 4 px of padding read as a heavy
    /// border) gives its cap and nothing else changes: the same thickness ratio, frost, tint and rim light. A cap that is not a
    /// number leaves the look alone; one below the band's own floor of 4 px is that floor.
    pub(super) fn rim_capped(self, cap: Option<f32>) -> Look {
        match cap {
            Some(c) if c.is_finite() => Look { max_bezel: self.max_bezel.min(c.max(4.0)), ..self },
            _ => self,
        }
    }

    /// The one look the app ships. No outer shadow (DWM draws the window's own), no zoom, no colour fringe. `p` is what the user set; with
    /// the defaults every number below is the shipped one.
    ///
    /// The shape, frost and saturation are the "Regular" preset of the model. The grade and the tint are not: the preset lowers the
    /// contrast to 0.81 (black becomes 24 of 255, white 229) and lays a 36 % dark or 50 % white tint over it, which is right for a
    /// small panel but laid a grey-black veil over a whole window (dark theme: 26 over a black desktop, 158 over a white page, and
    /// the app's own translucent surfaces come on top of that). The user asked for less of that veil, so the dark glass is close to
    /// clear: the contrast is kept, what is behind is dimmed to 80 % and tinted by 10 % only (2 over black, 186 over white, colours
    /// stay colours). The light glass keeps the brightness and tints more towards white (70 %: 182 over a black desktop, was 138).
    ///
    /// What each setting moves (0 / default / 100): frost = the blur, 0 / 10.351 / 20 px; tint = the tint's alpha, 0 / 0.10 / 0.20 dark
    /// and 0 / 0.70 / 0.92 light, and the dark glass's dimming (lum) 1.0 / 0.80 / 0.60; refraction = the rim's thickness factor,
    /// 0 / 1.6 / 2.4; saturation = 1.0 / 2.252 / 3.0.
    pub(super) fn regular(dark: bool, p: &LookParams) -> Look {
        let p = p.clamped();
        let d = LookParams::DEFAULT;
        let (tint_alpha, lum) = if dark {
            (piece(p.tint, d.tint, 0.0, 0.10, 0.20), piece(p.tint, d.tint, 1.0, 0.80, 0.60))
        } else {
            (piece(p.tint, d.tint, 0.0, 0.70, 0.92), 1.0)
        };
        Look {
            // The preset's rim (thickness 1.188, at most 30.6 px wide, 35 % of the frost at the edge) bent the backdrop too little to be
            // noticed on a window (the user: more bending at the edges). Wider, thicker and with less frost on it: the edge now reads the
            // backdrop from up to about 77 px further in (was 39) and shows it almost sharp.
            depth: piece(p.refraction, d.refraction, 0.0, 1.6, 2.4),
            bezel: 0.421,
            max_bezel: 44.0,
            zoom: 1.0,
            dispersion: 0.0,
            blur: piece(p.frost, d.frost, 0.0, 10.351, 20.0),
            saturate: piece(p.saturation, d.saturation, 1.0, 2.252, 3.0),
            lum,
            contrast: if dark { 1.0 } else { 0.9 },
            tint: if dark { [20.0 / 255.0, 20.0 / 255.0, 24.0 / 255.0, tint_alpha] } else { [1.0, 1.0, 1.0, tint_alpha] },
            rim: 0.25,
            rim_width: 0.3,
            shade: 0.03,
            light: -135.0,
            rim_frost: 0.12,
            lens: LensLook::regular(dark, tint_alpha),
        }
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Constant buffer
// ---------------------------------------------------------------------------------------------------------------------------------

/// Constant buffer shared by all passes; mirrors `cbuffer CB` in glass.hlsl field by field (twelve float4).
#[repr(C)]
#[derive(Clone, Copy, Default)]
pub(super) struct Cb {
    pub win: [f32; 4],
    pub reg: [f32; 4],
    pub shape: [f32; 4],
    pub a: [f32; 4],
    pub b: [f32; 4],
    pub c: [f32; 4],
    pub d: [f32; 4],
    pub tint: [f32; 4],
    pub pass: [f32; 4],
    pub ext: [f32; 4],
    pub sub: [f32; 4],
    pub opt: [f32; 4],
    /// x: how many lenses (0 = the lens loop does not run)  y: frost  z: zoom  w: thickness
    pub lens_a: [f32; 4],
    /// x: rim max  y: rim share of the short side  z: brightness  w: highlight
    pub lens_b: [f32; 4],
    /// x: dark line  y: shadow opacity  z: shadow offset  w: shadow blur
    pub lens_c: [f32; 4],
    pub lens_t: [f32; 4],
    /// Per lens i: [i] centre + half size, [MAX_LENSES + i] the clip rectangle as x0 y0 x1 y1, [2 * MAX_LENSES + i] radius + opacity.
    /// Device px.
    pub lens: [[f32; 4]; 3 * MAX_LENSES],
}

/// One lens as the shader draws it. Device px relative to the glass.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(super) struct LensDraw {
    /// x, y, w, h.
    pub rect: [f32; 4],
    /// x, y, w, h: nothing of the lens shows outside it.
    pub clip: [f32; 4],
    pub radius: f32,
    pub opacity: f32,
}

/// The lenses of one draw, in slot order. Part of what the loop guard compares: a moving lens must be presented, a resting one not.
#[derive(Clone, Copy, Debug, PartialEq, Default)]
pub(super) struct LensList {
    pub n: usize,
    pub l: [LensDraw; MAX_LENSES],
}

impl LensList {
    /// The first `MAX_LENSES` entries that are usable (finite, with a size, visible); the others are left out. An opacity above 1 is
    /// cut to 1.
    pub(super) fn from_draws(it: impl IntoIterator<Item = LensDraw>) -> LensList {
        let mut out = LensList::default();
        for d in it {
            let finite = d.rect.iter().chain(&d.clip).chain([&d.radius, &d.opacity]).all(|v| v.is_finite());
            if finite && d.rect[2] > 0.0 && d.rect[3] > 0.0 && d.opacity > 0.0 && out.n < MAX_LENSES {
                // above 1 the shader's blend weight would turn negative and invert the glass under the lens
                out.l[out.n] = LensDraw { opacity: d.opacity.min(1.0), ..d };
                out.n += 1;
            }
        }
        out
    }
}

/// What one draw needs to know besides the look.
#[derive(Clone, Copy, Debug, PartialEq)]
pub(super) struct Geometry {
    /// Size of the glass (the window's client area), device px.
    pub w: u32,
    pub h: u32,
    /// Where the glass's top left corner is in the source picture, source px.
    pub origin: (i32, i32),
    /// Device px per CSS px.
    pub scale: f32,
    /// Corner radius, device px (0 = square corners).
    pub radius_px: f32,
    /// Whether the glass cuts its own corners out (a free-standing shape). A window does not: the system cuts a window's corners to its
    /// own curve, and a second cut here that is not exactly the same leaves empty pixels between the two.
    pub cut_corners: bool,
    /// The glass inside the target: x, y, w, h in device px from the target's top left corner. `None`: the glass is the whole target
    /// (a window). With a shape everything outside it is transparent (but for the shadow), the outline, the rim, the depth and the
    /// corners are the shape's, and the backdrop is read where it is on the screen whatever the shape does: moving or sizing the shape
    /// changes one constant and no picture of the backdrop. A shape always cuts its own corners.
    pub shape: Option<[f32; 4]>,
    /// A soft shadow outside the shape (see [`Shadow`]); only for a glass that is not a whole window, which has the system's own.
    pub shadow: Option<Shadow>,
}

impl Geometry {
    /// The glass's rectangle in the target: the shape cut to the target (it cannot lie outside the window that holds it), else the whole
    /// target. A shape that is not a number, or has no size once cut, has no area: nothing of it is drawn.
    pub(super) fn glass_rect(&self) -> [f32; 4] {
        match self.shape {
            None => [0.0, 0.0, self.w as f32, self.h as f32],
            Some(s) => clamp_rect(s, self.w as f32, self.h as f32),
        }
    }

    /// From the window's centre to the glass's centre, device px: what the shader takes as the sub pixel placement of the glass. A
    /// glass that is the whole window has none (exactly zero), so the numbers of a window do not change.
    pub(super) fn centre_shift(&self) -> [f32; 2] {
        let [x, y, w, h] = self.glass_rect();
        [x + w / 2.0 - self.w as f32 / 2.0, y + h / 2.0 - self.h as f32 / 2.0]
    }
}

/// `r` (x, y, w, h) cut to the rectangle 0, 0, `w`, `h`. Anything that is not a number, or lies outside, gives an empty rectangle.
pub(super) fn clamp_rect(r: [f32; 4], w: f32, h: f32) -> [f32; 4] {
    if !r.iter().all(|v| v.is_finite()) {
        return [0.0; 4];
    }
    let (x0, y0) = (r[0].clamp(0.0, w), r[1].clamp(0.0, h));
    let (x1, y1) = ((r[0] + r[2].max(0.0)).clamp(0.0, w), (r[1] + r[3].max(0.0)).clamp(0.0, h));
    [x0, y0, (x1 - x0).max(0.0), (y1 - y0).max(0.0)]
}

/// Backdrop kept around the glass in the region, device px: the rays reach inward only, the blur needs a little more.
pub(super) fn region_pad(scale: f32) -> u32 {
    (96.0 * scale).round().max(1.0) as u32
}

fn make_cb(g: &Geometry, look: &Look, src: (u32, u32), region: &Region, check: bool) -> Cb {
    let s = g.scale;
    let pad = region.pad;
    let [_, _, gw, gh] = g.glass_rect();
    let sub = g.centre_shift();
    let sh = g.shadow.map_or([0.0; 3], |sh| [sh.opacity, sh.dy, sh.blur]);
    Cb {
        win: [g.w as f32, g.h as f32, region.w as f32, region.h as f32],
        reg: [(g.origin.0 - pad as i32) as f32, (g.origin.1 - pad as i32) as f32, src.0 as f32, src.1 as f32],
        // (half sizes never quite zero: an empty shape then covers no pixel, instead of a division in the corner maths)
        shape: [(gw / (2.0 * s)).max(1e-3), (gh / (2.0 * s)).max(1e-3), g.radius_px / s, s],
        a: [look.depth, look.bezel, look.max_bezel, look.zoom],
        b: [look.dispersion, look.blur, look.saturate, look.lum],
        c: [look.contrast, look.rim, look.rim_width, look.shade],
        // y: the shadow's opacity at the outline (0 = none), z: its offset down and w: its reach, CSS px
        d: [look.light, sh[0], sh[1], sh[2]],
        tint: look.tint,
        pass: [0.0; 4],
        // x: non-finite check, y: debug 0, z: region pad, w: smooth sampling (never the point mode)
        ext: [check as u8 as f32, 0.0, pad as f32, 0.0],
        sub: [sub[0], sub[1], 0.0, 0.0],
        opt: [(!(g.cut_corners || g.shape.is_some())) as u8 as f32, look.rim_frost, 0.0, 0.0],
        // the lenses go in with `Prepared::set_lenses`; none until then
        ..Cb::default()
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Device and shaders
// ---------------------------------------------------------------------------------------------------------------------------------

pub(super) struct Gpu {
    pub dev: ID3D11Device,
    pub ctx: ID3D11DeviceContext,
}

impl Gpu {
    /// A device on one adapter (the one a monitor is attached to).
    pub(super) unsafe fn on_adapter(ad: &windows::Win32::Graphics::Dxgi::IDXGIAdapter1) -> R<Gpu> {
        let adapter: IDXGIAdapter = ad.cast()?;
        Gpu::create(Some(&adapter), D3D_DRIVER_TYPE_UNKNOWN)
    }

    /// Hardware if there is any, else WARP (a CI runner has no GPU). `force_warp` skips the hardware try.
    pub(super) unsafe fn offscreen(force_warp: bool) -> R<Gpu> {
        if !force_warp {
            match Gpu::create(None, D3D_DRIVER_TYPE_HARDWARE) {
                Ok(g) => return Ok(g),
                Err(e) => log::debug!("glass: no hardware device for the offscreen picture ({e}); using WARP"),
            }
        }
        Gpu::create(None, D3D_DRIVER_TYPE_WARP)
    }

    unsafe fn create(adapter: Option<&IDXGIAdapter>, kind: D3D_DRIVER_TYPE) -> R<Gpu> {
        let (mut dev, mut ctx) = (None, None);
        D3D11CreateDevice(
            adapter,
            kind,
            HMODULE::default(),
            D3D11_CREATE_DEVICE_BGRA_SUPPORT,
            Some(&[D3D_FEATURE_LEVEL_11_1, D3D_FEATURE_LEVEL_11_0]),
            D3D11_SDK_VERSION,
            Some(&mut dev),
            None,
            Some(&mut ctx),
        )?;
        match (dev, ctx) {
            (Some(dev), Some(ctx)) => Ok(Gpu { dev, ctx }),
            _ => Err(fail()),
        }
    }
}

pub(super) unsafe fn compile(entry: &str, target: &str, extra_flags: u32) -> Result<Vec<u8>, String> {
    let (mut blob, mut err): (Option<ID3DBlob>, Option<ID3DBlob>) = (None, None);
    let (n, e, t) = ("glass.hlsl\0", format!("{entry}\0"), format!("{target}\0"));
    let r = D3DCompile(
        SHADER_SRC.as_ptr() as *const c_void,
        SHADER_SRC.len(),
        PCSTR(n.as_ptr()),
        None,
        None,
        PCSTR(e.as_ptr()),
        PCSTR(t.as_ptr()),
        D3DCOMPILE_OPTIMIZATION_LEVEL3 | extra_flags,
        0,
        &mut blob,
        Some(&mut err),
    );
    if let Err(er) = r {
        let m = err
            .map(|b| String::from_utf8_lossy(std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize())).into_owned())
            .unwrap_or_default();
        return Err(format!("shader {entry}: {er}: {m}"));
    }
    let b = blob.ok_or_else(|| format!("shader {entry}: no output"))?;
    Ok(std::slice::from_raw_parts(b.GetBufferPointer() as *const u8, b.GetBufferSize()).to_vec())
}

pub(super) struct Renderer {
    pub g: Gpu,
    vs: ID3D11VertexShader,
    ps_crop: ID3D11PixelShader,
    ps_down: ID3D11PixelShader,
    ps_glass: ID3D11PixelShader,
    cb: ID3D11Buffer,
    smp: ID3D11SamplerState,
    smp_ani: ID3D11SamplerState,
    /// The rasterizer with the scissor test on: the copy out of ANOTHER monitor's picture writes only the part of the region that lies on
    /// that monitor (`prep_with`).
    scissor: ID3D11RasterizerState,
}

/// The shaders compiled at build time (`build.rs`, with the flags `compile` uses). An empty one means the build could not make it.
pub(super) mod embedded {
    pub const VS_MAIN: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/vs_main.dxbc"));
    pub const PS_CROP: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ps_crop.dxbc"));
    pub const PS_DOWN: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ps_down.dxbc"));
    pub const PS_GLASS: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ps_glass.dxbc"));
    pub const PS_GLASS_STRICT: &[u8] = include_bytes!(concat!(env!("OUT_DIR"), "/ps_glass_strict.dxbc"));
}

/// Where a shader's bytecode comes from.
#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub(super) enum Shaders {
    /// The bytecode made at build time. A shader the build could not make, or that the device refuses, is compiled instead.
    Embedded,
    /// Every shader compiled now, as the program did before the build made them (the test that compares the two, and the timing).
    #[cfg(test)]
    Compile,
}

unsafe fn create_vs(dev: &ID3D11Device, bytes: &[u8]) -> Result<ID3D11VertexShader, String> {
    let mut vs = None;
    dev.CreateVertexShader(bytes, None::<&ID3D11ClassLinkage>, Some(&mut vs)).map_err(|e| format!("CreateVertexShader: {e}"))?;
    vs.ok_or_else(|| "CreateVertexShader: no shader".to_string())
}

unsafe fn create_ps(dev: &ID3D11Device, bytes: &[u8], entry: &str) -> Result<ID3D11PixelShader, String> {
    let mut ps = None;
    dev.CreatePixelShader(bytes, None::<&ID3D11ClassLinkage>, Some(&mut ps)).map_err(|e| format!("CreatePixelShader {entry}: {e}"))?;
    ps.ok_or_else(|| format!("CreatePixelShader {entry}: no shader"))
}

impl Renderer {
    /// `strict` compiles the glass shader with IEEE strictness, so the shader's own "not finite" check (turned on by the offscreen path)
    /// is not optimised away. The live path does not check and does not need it.
    pub(super) unsafe fn new(g: Gpu, strict: bool) -> Result<Renderer, String> {
        Renderer::with_shaders(g, strict, Shaders::Embedded)
    }

    /// The compile took about 160 ms of CPU at every start of the engine, so the bytecode comes from the build (`build.rs`); the run-time
    /// compile stays as the way out when the build could not make a shader or this device does not take one.
    pub(super) unsafe fn with_shaders(g: Gpu, strict: bool, from: Shaders) -> Result<Renderer, String> {
        let prebuilt = |bytes: &'static [u8]| if from == Shaders::Embedded { bytes } else { &[] };
        let mkps = |bytes: &'static [u8], entry: &str, flags: u32| -> Result<ID3D11PixelShader, String> {
            let bytes = prebuilt(bytes);
            if !bytes.is_empty() {
                match create_ps(&g.dev, bytes, entry) {
                    Ok(ps) => return Ok(ps),
                    Err(e) => log::warn!("glass: the device refused a shader made at build time ({e}); compiling it"),
                }
            }
            create_ps(&g.dev, &compile(entry, "ps_5_0", flags)?, entry)
        };
        let vs = match prebuilt(embedded::VS_MAIN) {
            b if !b.is_empty() => create_vs(&g.dev, b).or_else(|e| {
                log::warn!("glass: the device refused the vertex shader made at build time ({e}); compiling it");
                create_vs(&g.dev, &compile("VSMain", "vs_5_0", 0)?)
            })?,
            _ => create_vs(&g.dev, &compile("VSMain", "vs_5_0", 0)?)?,
        };
        let ps_crop = mkps(embedded::PS_CROP, "PSCrop", 0)?;
        let ps_down = mkps(embedded::PS_DOWN, "PSDown", 0)?;
        let ps_glass =
            if strict { mkps(embedded::PS_GLASS_STRICT, "PSGlass", D3DCOMPILE_IEEE_STRICTNESS)? } else { mkps(embedded::PS_GLASS, "PSGlass", 0)? };
        let (mut cbuf, mut smp, mut smp_ani) = (None, None, None);
        g.dev
            .CreateBuffer(
                &D3D11_BUFFER_DESC {
                    ByteWidth: size_of::<Cb>() as u32,
                    Usage: D3D11_USAGE_DEFAULT,
                    BindFlags: D3D11_BIND_CONSTANT_BUFFER.0 as u32,
                    CPUAccessFlags: 0,
                    MiscFlags: 0,
                    StructureByteStride: 0,
                },
                None,
                Some(&mut cbuf),
            )
            .map_err(|e| format!("CreateBuffer: {e}"))?;
        // s0: plain linear. s1: anisotropic, for the rim where the picture is squeezed in one direction.
        let sampler = |filter: D3D11_FILTER, aniso: u32| D3D11_SAMPLER_DESC {
            Filter: filter,
            AddressU: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressV: D3D11_TEXTURE_ADDRESS_CLAMP,
            AddressW: D3D11_TEXTURE_ADDRESS_CLAMP,
            MaxAnisotropy: aniso,
            ComparisonFunc: D3D11_COMPARISON_NEVER,
            MaxLOD: f32::MAX,
            ..Default::default()
        };
        g.dev.CreateSamplerState(&sampler(D3D11_FILTER_MIN_MAG_MIP_LINEAR, 1), Some(&mut smp)).map_err(|e| format!("CreateSamplerState: {e}"))?;
        g.dev.CreateSamplerState(&sampler(D3D11_FILTER_ANISOTROPIC, 16), Some(&mut smp_ani)).map_err(|e| format!("CreateSamplerState: {e}"))?;
        let mut scissor = None;
        g.dev
            .CreateRasterizerState(
                &D3D11_RASTERIZER_DESC {
                    FillMode: D3D11_FILL_SOLID,
                    CullMode: D3D11_CULL_NONE,
                    DepthClipEnable: true.into(),
                    ScissorEnable: true.into(),
                    ..Default::default()
                },
                Some(&mut scissor),
            )
            .map_err(|e| format!("CreateRasterizerState: {e}"))?;
        match (cbuf, smp, smp_ani, scissor) {
            (Some(cb), Some(smp), Some(smp_ani), Some(scissor)) => Ok(Renderer { g, vs, ps_crop, ps_down, ps_glass, cb, smp, smp_ani, scissor }),
            _ => Err("D3D11 returned no object".into()),
        }
    }

    unsafe fn pass(&self, ps: &ID3D11PixelShader, rtv: &ID3D11RenderTargetView, w: u32, h: u32, srv: &ID3D11ShaderResourceView, cb: &Cb) {
        let c = &self.g.ctx;
        c.PSSetShaderResources(0, Some(&[None])); // never bound for reading and writing at once
        c.UpdateSubresource(&self.cb, 0, None, cb as *const Cb as *const c_void, 0, 0);
        c.OMSetRenderTargets(Some(&[Some(rtv.clone())]), None::<&ID3D11DepthStencilView>);
        c.RSSetViewports(Some(&[D3D11_VIEWPORT { TopLeftX: 0.0, TopLeftY: 0.0, Width: w as f32, Height: h as f32, MinDepth: 0.0, MaxDepth: 1.0 }]));
        c.IASetPrimitiveTopology(D3D_PRIMITIVE_TOPOLOGY_TRIANGLELIST);
        c.VSSetShader(&self.vs, None);
        c.PSSetShader(ps, None);
        c.PSSetConstantBuffers(0, Some(&[Some(self.cb.clone())]));
        c.PSSetShaderResources(0, Some(&[Some(srv.clone())]));
        c.PSSetSamplers(0, Some(&[Some(self.smp.clone()), Some(self.smp_ani.clone())]));
        c.Draw(3, 0);
    }

    /// Unbind the render target and the texture, so a later resize or release of the swap chain's buffer is not held up by this context.
    pub(super) unsafe fn unbind(&self) {
        self.g.ctx.PSSetShaderResources(0, Some(&[None]));
        self.g.ctx.OMSetRenderTargets(None, None::<&ID3D11DepthStencilView>);
    }
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Textures
// ---------------------------------------------------------------------------------------------------------------------------------

unsafe fn tex2d(g: &Gpu, w: u32, h: u32, mips: u32, fmt: DXGI_FORMAT, bind: u32) -> R<ID3D11Texture2D> {
    let mut t = None;
    g.dev.CreateTexture2D(
        &D3D11_TEXTURE2D_DESC {
            Width: w,
            Height: h,
            MipLevels: mips,
            ArraySize: 1,
            Format: fmt,
            SampleDesc: DXGI_SAMPLE_DESC { Count: 1, Quality: 0 },
            Usage: D3D11_USAGE_DEFAULT,
            BindFlags: bind,
            CPUAccessFlags: 0,
            MiscFlags: 0,
        },
        None,
        Some(&mut t),
    )?;
    t.ok_or_else(fail)
}

unsafe fn rtv_mip(g: &Gpu, t: &ID3D11Texture2D, fmt: DXGI_FORMAT, mip: u32) -> R<ID3D11RenderTargetView> {
    let mut v = None;
    g.dev.CreateRenderTargetView(
        t,
        Some(&D3D11_RENDER_TARGET_VIEW_DESC {
            Format: fmt,
            ViewDimension: D3D11_RTV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_RENDER_TARGET_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_RTV { MipSlice: mip } },
        }),
        Some(&mut v),
    )?;
    v.ok_or_else(fail)
}

/// A private BGRA render target of `w` x `h` px (what a swap chain's buffer is, for the measurements that draw without a window).
pub(super) unsafe fn offscreen_target(g: &Gpu, w: u32, h: u32) -> R<ID3D11RenderTargetView> {
    let t = tex2d(g, w, h, 1, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_BIND_RENDER_TARGET.0 as u32)?;
    rtv_mip(g, &t, DXGI_FORMAT_B8G8R8A8_UNORM, 0)
}

unsafe fn srv_mip(g: &Gpu, t: &ID3D11Texture2D, fmt: DXGI_FORMAT, mip: u32, count: u32) -> R<ID3D11ShaderResourceView> {
    let mut v = None;
    g.dev.CreateShaderResourceView(
        t,
        Some(&D3D11_SHADER_RESOURCE_VIEW_DESC {
            Format: fmt,
            ViewDimension: D3D_SRV_DIMENSION_TEXTURE2D,
            Anonymous: D3D11_SHADER_RESOURCE_VIEW_DESC_0 { Texture2D: D3D11_TEX2D_SRV { MostDetailedMip: mip, MipLevels: count } },
        }),
        Some(&mut v),
    )?;
    v.ok_or_else(fail)
}

/// A BGRA8 texture the glass reads (the mirror of a monitor, or a picture the caller gave). `data` is tightly packed BGRA.
pub(super) struct Source {
    pub tex: ID3D11Texture2D,
    pub srv: ID3D11ShaderResourceView,
    pub w: u32,
    pub h: u32,
}

impl Source {
    pub(super) unsafe fn new(g: &Gpu, w: u32, h: u32, data: Option<&[u8]>) -> R<Source> {
        let tex = tex2d(g, w, h, 1, DXGI_FORMAT_B8G8R8A8_UNORM, D3D11_BIND_SHADER_RESOURCE.0 as u32)?;
        if let Some(d) = data {
            g.ctx.UpdateSubresource(&tex, 0, None, d.as_ptr() as *const c_void, w * 4, 0);
        }
        let srv = srv_mip(g, &tex, DXGI_FORMAT_B8G8R8A8_UNORM, 0, 1)?;
        Ok(Source { tex, srv, w, h })
    }
}

/// The backdrop of one glass: the part of the source around the glass (its rectangle plus the padding), copied out and followed by
/// a blur pyramid. Gamma encoded values, 10 bits per channel (half float would be four times the memory for no visible gain).
pub(super) struct Region {
    /// Allocated size of level 0, device px: a multiple of 256, at least the glass plus padding on every side.
    pub w: u32,
    pub h: u32,
    /// Padding around the glass, device px.
    pub pad: u32,
    levels: u32,
    tex: ID3D11Texture2D,
    rtv: Vec<ID3D11RenderTargetView>,
    srv: Vec<ID3D11ShaderResourceView>,
    full_srv: ID3D11ShaderResourceView,
    guard_level: u32,
    staging: ID3D11Texture2D,
}

/// Size of the region texture for a glass of `w` x `h` device px.
pub(super) fn region_size(w: u32, h: u32, pad: u32) -> (u32, u32) {
    let up = |n: u32| n.div_ceil(REGION_STEP).max(1) * REGION_STEP;
    (up(w + 2 * pad), up(h + 2 * pad))
}

impl Region {
    pub(super) unsafe fn new(g: &Gpu, w: u32, h: u32, pad: u32) -> R<Region> {
        let fmt = DXGI_FORMAT_R10G10B10A2_UNORM;
        let (rw, rh) = region_size(w, h, pad);
        // levels as in the experiment (nine), fewer only if the texture is too small for them
        let levels = MAX_LEVELS.min(32 - rw.min(rh).leading_zeros());
        let tex = tex2d(g, rw, rh, levels, fmt, (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32)?;
        let (mut rtv, mut srv) = (vec![], vec![]);
        for m in 0..levels {
            rtv.push(rtv_mip(g, &tex, fmt, m)?);
            srv.push(srv_mip(g, &tex, fmt, m, 1)?);
        }
        let full_srv = srv_mip(g, &tex, fmt, 0, levels)?;
        let guard_level = (0..levels).find(|&l| (rw >> l) <= GUARD_WIDTH).unwrap_or(levels - 1);
        let mut d = D3D11_TEXTURE2D_DESC::default();
        tex.GetDesc(&mut d);
        d.Width = (rw >> guard_level).max(1);
        d.Height = (rh >> guard_level).max(1);
        d.MipLevels = 1;
        d.Usage = D3D11_USAGE_STAGING;
        d.BindFlags = 0;
        d.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
        d.MiscFlags = 0;
        let mut st = None;
        g.dev.CreateTexture2D(&d, None, Some(&mut st))?;
        let staging = st.ok_or_else(fail)?;
        Ok(Region { w: rw, h: rh, pad, levels, tex, rtv, srv, full_srv, guard_level, staging })
    }

    /// Whether this region is the right one for a glass of this size, or has to be allocated again.
    pub(super) fn fits(&self, w: u32, h: u32, pad: u32) -> bool {
        self.pad == pad && (self.w, self.h) == region_size(w, h, pad)
    }

    /// A fingerprint of the backdrop as the glass will see it: one coarse level of the pyramid (the first at most 160 px wide), only the
    /// part that belongs to this glass and its padding. `glass` is the glass's rectangle in the window (device px, see
    /// [`Geometry::glass_rect`]): for a shape inside a larger window only what the SHAPE can see counts, so a change elsewhere in the
    /// window's margin does not keep the glass drawing. Blocks until the GPU has finished the pyramid. The same bytes give the mean
    /// brightness of the backdrop under the glass itself (see `luma.rs`), so knowing it costs nothing on the GPU. The hash and the
    /// brightness are both about `glass`: one definition of "the texels under the glass" (`fingerprint_texels`, `luma::glass_texels`).
    pub(super) unsafe fn read_back(&self, g: &Gpu, glass: [f32; 4]) -> R<Readback> {
        let l = self.guard_level;
        g.ctx.CopySubresourceRegion(&self.staging, 0, 0, 0, 0, &self.tex, l, None);
        let mut m = D3D11_MAPPED_SUBRESOURCE::default();
        g.ctx.Map(&self.staging, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
        let (lw, lh) = ((self.w >> l).max(1), (self.h >> l).max(1));
        let (x0, x1, y0, y1) = fingerprint_texels(glass, self.pad, l, (lw, lh));
        let mut h: u64 = 0xcbf2_9ce4_8422_2325;
        for y in y0..y1 {
            let row = std::slice::from_raw_parts((m.pData as *const u8).add((y * m.RowPitch) as usize + (x0 * 4) as usize), ((x1 - x0) * 4) as usize);
            let (words, _) = row.as_chunks::<4>();
            for px in words {
                h = (h ^ u32::from_le_bytes(*px) as u64).wrapping_mul(0x0100_0000_01b3);
            }
        }
        // the glass's own texels, from the rows already in the cache: the block ends where the last row we need ends
        let rect = luma::glass_texels(l, self.pad, glass, lw, lh);
        let pitch = m.RowPitch as usize;
        let luma = if rect.2 > rect.0 && rect.3 > rect.1 {
            let len = pitch * (rect.3 as usize - 1) + rect.2 as usize * 4;
            luma::mean_luma(std::slice::from_raw_parts(m.pData as *const u8, len), pitch, rect)
        } else {
            None
        };
        g.ctx.Unmap(&self.staging, 0);
        Ok(Readback { hash: h, luma })
    }

    /// The fingerprint alone (what the loop guard compares).
    #[cfg(test)]
    pub(super) unsafe fn fingerprint(&self, g: &Gpu, glass: [f32; 4]) -> R<u64> {
        Ok(self.read_back(g, glass)?.hash)
    }
}

/// What one read back of the backdrop gives.
#[derive(Clone, Copy, Debug)]
pub(super) struct Readback {
    /// The fingerprint of the glass and its padding.
    pub hash: u64,
    /// The mean brightness (0 to 1) of the backdrop under the glass; `None` when the glass has no texel to read.
    pub luma: Option<f32>,
}

/// The texels of pyramid level `level` (of `size` texels) the loop guard hashes for a glass at `glass` (x, y, w, h in window px, the
/// region's origin being `pad` px up and left of the window): the glass and its padding, rounded out to whole texels, as `x0..x1`,
/// `y0..y1`. For a glass that is the whole window this starts at 0 and is the rectangle the guard always hashed.
pub(super) fn fingerprint_texels(glass: [f32; 4], pad: u32, level: u32, size: (u32, u32)) -> (u32, u32, u32, u32) {
    let step = (1u32 << level) as f32;
    // window px x is region px x + pad; the glass's padded area starts at x - pad, which is region px x
    let span = |start: f32, len: f32, full: u32| {
        let lo = ((start.max(0.0) / step).floor() as u32).min(full);
        let hi = (((start.max(0.0) + len + 2.0 * pad as f32) / step).ceil() as u32).min(full);
        (lo, hi.max(lo))
    };
    let (x0, x1) = span(glass[0], glass[2], size.0);
    let (y0, y1) = span(glass[1], glass[3], size.1);
    (x0, x1, y0, y1)
}

fn fail() -> windows::core::Error {
    windows::Win32::Foundation::E_FAIL.into()
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Passes
// ---------------------------------------------------------------------------------------------------------------------------------

/// A draw prepared by `prep`: the constant buffer that the glass pass needs too.
#[derive(Clone)]
pub(super) struct Prepared {
    cb: Cb,
}

impl Prepared {
    /// Puts the lenses into the constant buffer of the glass pass (the prep passes do not use them).
    pub(super) fn set_lenses(&mut self, look: &Look, lenses: &LensList) {
        let (l, cb) = (&look.lens, &mut self.cb);
        cb.lens_a = [lenses.n as f32, l.frost, l.zoom, l.depth];
        cb.lens_b = [l.rim_max, l.rim_frac, l.bright, l.highlight];
        cb.lens_c = [l.dark_line, l.shadow, l.shadow_dy, l.shadow_blur];
        cb.lens_t = l.tint;
        cb.lens = Default::default();
        for (i, d) in lenses.l[..lenses.n].iter().enumerate() {
            let [x, y, w, h] = d.rect;
            let [cx, cy, cw, ch] = d.clip;
            cb.lens[i] = [x + w * 0.5, y + h * 0.5, w * 0.5, h * 0.5];
            cb.lens[MAX_LENSES + i] = [cx, cy, cx + cw, cy + ch];
            cb.lens[2 * MAX_LENSES + i] = [d.radius, d.opacity, 0.0, 0.0];
        }
    }
}

/// A draw for a backdrop that is still the one `prep` last put into the region (only the lenses moved): the constant buffer, without
/// the copy and the pyramid passes.
pub(super) fn reuse(region: &Region, src: &Source, geo: &Geometry, look: &Look) -> Prepared {
    Prepared { cb: make_cb(geo, look, (src.w, src.h), region, false) }
}

/// Passes 1 and 2: copy the glass rectangle plus padding out of the source, then build the blur pyramid.
pub(super) unsafe fn prep(r: &Renderer, region: &Region, src: &Source, geo: &Geometry, look: &Look, check: bool) -> Prepared {
    prep_with(r, region, src, &[], geo, look, check)
}

/// Where the region takes its pixels from ANOTHER monitor's picture: the crop origin in that picture (`uReg.xy`) and the part of the
/// region (x0, y0, x1, y1, region px) that lies on that monitor. `origin` is the window in its own monitor's px, `pad` the region's
/// padding, `delta` the other monitor's top left minus this one's (desktop px, the same unit on every monitor), `src` the other
/// picture's size. `None` when the region does not reach that monitor.
pub(super) fn other_monitor_crop(origin: (i32, i32), pad: u32, region: (u32, u32), delta: (i32, i32), src: (u32, u32)) -> Option<([f32; 2], [u32; 4])> {
    // region px (0, 0) is this monitor's px (origin - pad); in the other monitor's px that is (origin - pad - delta)
    let (ox, oy) = (origin.0 - pad as i32 - delta.0, origin.1 - pad as i32 - delta.1);
    let x0 = (-ox).clamp(0, region.0 as i32);
    let y0 = (-oy).clamp(0, region.1 as i32);
    let x1 = (src.0 as i32 - ox).clamp(0, region.0 as i32);
    let y1 = (src.1 as i32 - oy).clamp(0, region.1 as i32);
    (x1 > x0 && y1 > y0).then_some(([ox as f32, oy as f32], [x0 as u32, y0 as u32, x1 as u32, y1 as u32]))
}

/// [`prep`], with the part of the region that lies on other monitors copied out of THEIR pictures (issue 383: a window across two
/// monitors had glass on one half only, and the backdrop jumped to the other monitor's when the window's middle crossed over). `extra`
/// are those pictures with their top left minus this monitor's, desktop px.
pub(super) unsafe fn prep_with(r: &Renderer, region: &Region, src: &Source, extra: &[(&Source, (i32, i32))], geo: &Geometry, look: &Look, check: bool) -> Prepared {
    let mut cb = make_cb(geo, look, (src.w, src.h), region, check);
    r.pass(&r.ps_crop, &region.rtv[0], region.w, region.h, &src.srv, &cb);
    if !extra.is_empty() {
        let c = &r.g.ctx;
        for (other, delta) in extra {
            let Some((reg, [x0, y0, x1, y1])) = other_monitor_crop(geo.origin, region.pad, (region.w, region.h), *delta, (other.w, other.h)) else { continue };
            let mut ocb = cb;
            ocb.reg = [reg[0], reg[1], other.w as f32, other.h as f32];
            c.RSSetState(&r.scissor);
            c.RSSetScissorRects(Some(&[RECT { left: x0 as i32, top: y0 as i32, right: x1 as i32, bottom: y1 as i32 }]));
            r.pass(&r.ps_crop, &region.rtv[0], region.w, region.h, &other.srv, &ocb);
        }
        c.RSSetState(None);
    }
    for m in 1..region.levels as usize {
        let (sw, sh) = ((region.w >> (m - 1)).max(1), (region.h >> (m - 1)).max(1));
        let (dw, dh) = ((region.w >> m).max(1), (region.h >> m).max(1));
        cb.pass = [1.0 / sw as f32, 1.0 / sh as f32, dw as f32, dh as f32];
        r.pass(&r.ps_down, &region.rtv[m], dw, dh, &region.srv[m - 1], &cb);
    }
    Prepared { cb }
}

/// Pass 3: the glass into `rtv`, which is `geo.w` x `geo.h`.
pub(super) unsafe fn glass_pass(r: &Renderer, region: &Region, p: &Prepared, geo: &Geometry, rtv: &ID3D11RenderTargetView) {
    r.pass(&r.ps_glass, rtv, geo.w, geo.h, &region.full_srv, &p.cb);
    r.unbind();
}

// ---------------------------------------------------------------------------------------------------------------------------------
// Offscreen
// ---------------------------------------------------------------------------------------------------------------------------------

/// Copy a whole texture into a staging texture and return the bytes, `bpp` bytes per pixel, tightly packed.
unsafe fn readback(g: &Gpu, tex: &ID3D11Texture2D, w: u32, h: u32, bpp: u32) -> R<Vec<u8>> {
    let mut d = D3D11_TEXTURE2D_DESC::default();
    tex.GetDesc(&mut d);
    d.Usage = D3D11_USAGE_STAGING;
    d.BindFlags = 0;
    d.CPUAccessFlags = D3D11_CPU_ACCESS_READ.0 as u32;
    d.MiscFlags = 0;
    let mut st = None;
    g.dev.CreateTexture2D(&d, None, Some(&mut st))?;
    let st = st.ok_or_else(fail)?;
    g.ctx.CopyResource(&st, tex);
    let mut m = D3D11_MAPPED_SUBRESOURCE::default();
    g.ctx.Map(&st, 0, D3D11_MAP_READ, 0, Some(&mut m))?;
    let mut out = Vec::with_capacity((w * h * bpp) as usize);
    for y in 0..h {
        out.extend_from_slice(std::slice::from_raw_parts((m.pData as *const u8).add((y * m.RowPitch) as usize), (w * bpp) as usize));
    }
    g.ctx.Unmap(&st, 0);
    Ok(out)
}

/// The largest picture or rectangle the offscreen path accepts, per side.
const OFFSCREEN_MAX: u32 = 16384;

/// What only the tests change about an offscreen picture.
pub(super) struct Opts {
    pub look: Look,
    /// Skip the hardware try and use WARP (what a CI runner ends up with).
    pub force_warp: bool,
}

/// Draw the glass over a picture into a private texture. `src_bgra` is tightly packed BGRA8, `rect` the glass in picture px. Returns the
/// glass's pixels, premultiplied BGRA, `rect` sized. `opts` is for the tests; the public function passes the shipped look and lets the
/// hardware go first.
pub(super) fn render(src_bgra: &[u8], src_w: u32, src_h: u32, rect: (i32, i32, u32, u32), radius_px: f32, scale: f32, opts: &Opts) -> Result<Vec<u8>, String> {
    let mut v = render_frames(src_bgra, (src_w, src_h), &free_standing(rect, radius_px, scale), opts, &[LensList::default()])?;
    v.pop().ok_or_else(|| "no picture".to_string())
}

/// The geometry of a glass that cuts its own corners (the offscreen pictures; a window leaves that to the system).
pub(super) fn free_standing(rect: (i32, i32, u32, u32), radius_px: f32, scale: f32) -> Geometry {
    Geometry { w: rect.2, h: rect.3, origin: (rect.0, rect.1), scale, radius_px, cut_corners: true, shape: None, shadow: None }
}

/// The same for several pictures of one glass that differ in their lenses only: the backdrop is prepared once and one device is made.
pub(super) fn render_frames(src_bgra: &[u8], src: (u32, u32), geo: &Geometry, opts: &Opts, frames: &[LensList]) -> Result<Vec<Vec<u8>>, String> {
    let (look, force_warp) = (&opts.look, opts.force_warp);
    let ((src_w, src_h), (w, h)) = (src, (geo.w, geo.h));
    if src_w == 0 || src_h == 0 || w == 0 || h == 0 || src_w > OFFSCREEN_MAX || src_h > OFFSCREEN_MAX || w > OFFSCREEN_MAX || h > OFFSCREEN_MAX {
        return Err(format!("picture {src_w}x{src_h} or rectangle {w}x{h} is empty or too large"));
    }
    if src_bgra.len() as u64 != src_w as u64 * src_h as u64 * 4 {
        return Err(format!("the picture has {} bytes, {src_w}x{src_h} BGRA needs {}", src_bgra.len(), src_w as u64 * src_h as u64 * 4));
    }
    if !(geo.scale.is_finite() && geo.scale > 0.0 && geo.radius_px.is_finite() && geo.radius_px >= 0.0) {
        return Err("scale must be positive and the radius not negative".into());
    }
    unsafe {
        let r = offscreen_renderer(force_warp)?;
        render_on_frames(&r, src_bgra, src_w, src_h, geo, look, frames)
    }
}

/// A device and the compiled shaders for offscreen pictures: hardware if there is any (unless `force_warp`), else WARP.
pub(super) unsafe fn offscreen_renderer(force_warp: bool) -> Result<Renderer, String> {
    let gpu = Gpu::offscreen(force_warp).map_err(|e| format!("no D3D11 device, not even WARP: {e}"))?;
    Renderer::new(gpu, true)
}

/// The drawing of `render` on a renderer the caller holds (arguments already checked), without lenses.
#[cfg(test)]
pub(super) unsafe fn render_on(r: &Renderer, src_bgra: &[u8], src_w: u32, src_h: u32, geo: &Geometry, look: &Look) -> Result<Vec<u8>, String> {
    render_on_lenses(r, src_bgra, src_w, src_h, geo, look, &LensList::default())
}

/// The same with lenses.
#[cfg(test)]
pub(super) unsafe fn render_on_lenses(r: &Renderer, src_bgra: &[u8], src_w: u32, src_h: u32, geo: &Geometry, look: &Look, lenses: &LensList) -> Result<Vec<u8>, String> {
    let mut v = render_on_frames(r, src_bgra, src_w, src_h, geo, look, std::slice::from_ref(lenses))?;
    v.pop().ok_or_else(|| "no picture".to_string())
}

/// One picture per entry of `frames`; the backdrop is copied and blurred once.
pub(super) unsafe fn render_on_frames(r: &Renderer, src_bgra: &[u8], src_w: u32, src_h: u32, geo: &Geometry, look: &Look, frames: &[LensList]) -> Result<Vec<Vec<u8>>, String> {
    let (w, h, scale) = (geo.w, geo.h, geo.scale);
    {
        let e = |what: &'static str| move |er: windows::core::Error| format!("{what}: {er}");
        let src = Source::new(&r.g, src_w, src_h, Some(src_bgra)).map_err(e("source texture"))?;
        let region = Region::new(&r.g, w, h, region_pad(scale)).map_err(e("region texture"))?;
        let prepared = prep(r, &region, &src, geo, look, true);
        let off = tex2d(&r.g, w, h, 1, DXGI_FORMAT_B8G8R8A8_UNORM, (D3D11_BIND_RENDER_TARGET.0 | D3D11_BIND_SHADER_RESOURCE.0) as u32)
            .map_err(e("target texture"))?;
        let rtv = rtv_mip(&r.g, &off, DXGI_FORMAT_B8G8R8A8_UNORM, 0).map_err(e("target view"))?;
        let mut pictures = Vec::with_capacity(frames.len());
        for lenses in frames {
            let mut p = prepared.clone();
            p.set_lenses(look, lenses);
            r.g.ctx.ClearRenderTargetView(&rtv, &[0.0; 4]);
            glass_pass(r, &region, &p, geo, &rtv);
            pictures.push(readback(&r.g, &off, w, h, 4).map_err(e("read back"))?);
            if let Err(er) = r.g.dev.GetDeviceRemovedReason() {
                return Err(format!("the device was removed while drawing: {er}"));
            }
        }
        Ok(pictures)
    }
}
