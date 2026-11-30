//! Resim görüntüleyici: önce kabuk küçük resmi, sonra tam görüntü (arka planda çözülür);
//! tekerlekle %10 yakınlaştırma (sığdır ve %100'de yapışır), sürükle-kaydır, çift tık sığdır,
//! düzey göstergesi, saydamlıkta damalı zemin, animasyon, EXIF katmanı, kopyala, PNG kaydet,
//! renkleri ters çevir, koyu/açık zemin.

use std::cell::Cell;
use std::fs;
use std::path::{Path, PathBuf};
use std::rc::Rc;
use std::sync::Arc;
use std::time::{Duration, Instant};

use gpui_kit::component::{h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use rf_win::look::decode::DecodedSource;
use rf_win::thumbs::Bgra;

use super::zoom;
use crate::look::viewer::{MoreItem, Prepared, Probe, ThemeChoice, Viewer};
use crate::look::config::LookSettings;
use crate::settings::LookImageTheme;
use crate::t;

/// QuickLook'un resim görüntüleyicisinin tanıdığı uzantılar.
pub const EXTENSIONS: &[&str] = &[
    "jpg", "jpeg", "jfif", "jpe", "png", "apng", "gif", "bmp", "dib", "ico", "cur", "webp", "avif", "heic", "heif", "tif", "tiff", "svg",
    "svgz", "tga", "psd", "dds", "exr", "hdr", "jxl", "qoi", "pbm", "pgm", "ppm", "pnm", "wdp", "jxr", "arw", "cr2", "cr3", "crw", "dng",
    "erf", "kdc", "mef", "mos", "mrw", "nef", "nrw", "orf", "pef", "raf", "raw", "rw2", "rwl", "sr2", "srf", "srw", "x3f",
];

/// Tam görüntünün en uzun kenarı (GPU doku sınırının altında).
const MAX_SIDE: u32 = 8192;
const RAW_PREVIEW_SIDE: u32 = 2560;

#[derive(Default)]
pub struct ImageViewer {
    view: Option<Entity<ImageView>>,
    active: Option<Rc<Cell<bool>>>,
}

impl Viewer for ImageViewer {
    fn name(&self) -> &'static str {
        "image"
    }
    fn priority(&self) -> i32 {
        0
    }
    fn can_handle(&self, f: &Probe) -> bool {
        // design files (CorelDRAW, EPS, Krita…): the picture saved inside them
        f.is_file() && (EXTENSIONS.contains(&f.ext.as_str()) || rf_win::design::sniff(&f.ext, &f.head))
    }
    fn prepare(&mut self, f: &Probe, cx: &mut App) -> Prepared {
        let name = super::file_name(&f.path);
        let raw = rf_win::look::decode::is_raw(&f.ext);
        let dims = if raw { None } else { rf_win::look::decode::dimensions(&f.path) };
        let path = f.path.clone();
        self.cleanup();
        let active = Rc::new(Cell::new(true));
        self.active = Some(active.clone());
        self.view = Some(cx.new(|cx| ImageView::new(path, dims, raw, active, cx)));
        let (w, h) = dims.map_or((800.0, 600.0), |(w, h)| (w as f32, h as f32));
        let title = match dims {
            // (a design file's picture is its preview, not the design's size)
            _ if rf_win::design::is_design_ext(&f.ext) => name,
            Some((w, h)) => format!("{w}×{h}: {name}"),
            None => name,
        };
        let mut p = Prepared::new((w.max(240.0), h.max(160.0)), title);
        p.overlay_titlebar = true;
        p.drag_by_body = false;
        p.theme = Some(match cx.global::<LookSettings>().look_image_theme {
            LookImageTheme::Dark => ThemeChoice::Dark,
            LookImageTheme::Light => ThemeChoice::Light,
        });
        p
    }
    fn render(&mut self, _window: &mut Window, _cx: &mut App) -> AnyElement {
        self.view.as_ref().map_or_else(|| div().into_any_element(), |v| v.clone().into_any_element())
    }
    fn more_menu(&self) -> Vec<MoreItem> {
        let Some(v) = self.view.clone() else { return vec![] };
        let item = |label: &'static str, f: fn(&mut ImageView, &mut Window, &mut Context<ImageView>)| {
            let v = v.clone();
            MoreItem { label: label.into(), action: Rc::new(move |window: &mut Window, cx: &mut App| v.update(cx, |iv, cx| f(iv, window, cx))) }
        };
        vec![
            item(t!("Panoya kopyala"), |v, _, cx| v.copy(cx)),
            item(t!("PNG olarak kaydet…"), |v, _, cx| v.save_png(cx)),
            item(t!("Renkleri ters çevir"), |v, _, cx| v.toggle_invert(cx)),
            item(t!("EXIF bilgisi"), |v, _, cx| {
                v.show_exif = !v.show_exif;
                cx.notify();
            }),
            item(t!("Zemin: koyu/açık"), |_, _, cx| {
                crate::look::config::update(cx, |s| {
                    s.look_image_theme = match s.look_image_theme {
                        LookImageTheme::Dark => LookImageTheme::Light,
                        LookImageTheme::Light => LookImageTheme::Dark,
                    }
                });
                cx.notify();
            }),
        ]
    }
    fn cleanup(&mut self) {
        if let Some(active) = self.active.take() {
            active.set(false);
        }
        self.view = None;
    }
}

impl Drop for ImageViewer {
    fn drop(&mut self) {
        self.cleanup();
    }
}

enum State {
    Loading,
    Ready,
    Failed(String),
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
enum ImageAction {
    Copy,
    SavePng,
}

#[derive(Default)]
struct PendingActions(Vec<ImageAction>);

impl PendingActions {
    fn push(&mut self, action: ImageAction) {
        if !self.0.contains(&action) {
            self.0.push(action);
        }
    }

    fn take(&mut self) -> Vec<ImageAction> {
        std::mem::take(&mut self.0)
    }
}

fn detail_improves(current: (u32, u32), candidate: (u32, u32)) -> bool {
    let (w, h) = current;
    let (nw, nh) = candidate;
    if candidate == current || nw < w || nh < h || w == 0 || h == 0 {
        return false;
    }
    // Small JPEG previews round to whole pixels. Allow that without swapping to a different crop.
    let a = u64::from(nw) * u64::from(h);
    let b = u64::from(w) * u64::from(nh);
    a.abs_diff(b) <= a.max(b) / 100
}

#[derive(Clone, Copy, Debug, PartialEq, Eq)]
struct FileStamp {
    len: u64,
    modified: Option<std::time::SystemTime>,
    created: Option<std::time::SystemTime>,
}

impl FileStamp {
    fn read(path: &Path) -> Option<Self> {
        let metadata = fs::metadata(path).ok()?;
        Some(Self { len: metadata.len(), modified: metadata.modified().ok(), created: metadata.created().ok() })
    }
}

struct RawPreview {
    orientation: u8,
    stamp: Option<FileStamp>,
}

pub struct ImageView {
    path: PathBuf,
    active: Rc<Cell<bool>>,
    /// Asıl boyut (döndürülmüş); yakınlaştırma buna göre.
    dims: Option<(f32, f32)>,
    thumb: Option<Arc<RenderImage>>,
    /// Each frame's delay (ms); the pixels live once, in `frames`.
    delays: Vec<u32>,
    frames: Vec<Arc<RenderImage>>,
    frame: usize,
    has_alpha: bool,
    exif: Vec<(String, String)>,
    state: State,
    /// None = sığdır.
    zoom: Option<f32>,
    offset: (f32, f32),
    drag: Option<((f32, f32), (f32, f32))>,
    label_until: Option<Instant>,
    label_task: Option<Task<()>>,
    inverted: bool,
    frames_inverted: bool,
    invert_task: Option<Task<()>>,
    invert_generation: u64,
    show_exif: bool,
    raw_preview: Option<RawPreview>,
    raw_detail: Option<Task<()>>,
    pending_actions: PendingActions,
    _tasks: Vec<Task<()>>,
}

fn render_image(b: &Bgra) -> Option<Arc<RenderImage>> {
    render_image_owned(Bgra { width: b.width, height: b.height, data: b.data.clone() })
}

/// [`render_image`] taking the pixels over (no copy: a 24 MP photo is a 96 MB buffer).
fn render_image_owned(b: Bgra) -> Option<Arc<RenderImage>> {
    let buf = image::RgbaImage::from_raw(b.width, b.height, b.data)?;
    Some(Arc::new(RenderImage::new(vec![image::Frame::new(buf)])))
}

/// A frame's pixels back out of the picture the GPU draws.
fn pixels_of(img: &RenderImage) -> Option<Bgra> {
    let s = img.size(0);
    Some(Bgra { width: s.width.0 as u32, height: s.height.0 as u32, data: img.as_bytes(0)?.to_vec() })
}

/// The decoded image as the view keeps it, made off the UI thread.
struct Ready {
    source: DecodedSource,
    width: u32,
    height: u32,
    exif: Vec<(String, String)>,
    has_alpha: bool,
    delays: Vec<u32>,
    frames: Vec<Arc<RenderImage>>,
}

fn ready(d: rf_win::look::decode::Decoded) -> Ready {
    let has_alpha = d.frames.first().is_some_and(|(b, _)| b.data.chunks_exact(4).any(|p| p[3] < 255));
    let delays = d.frames.iter().map(|(_, ms)| *ms).collect();
    let frames = d.frames.into_iter().filter_map(|(b, _)| render_image_owned(b)).collect();
    Ready { source: d.source, width: d.width, height: d.height, exif: d.exif, has_alpha, delays, frames }
}

fn invert_pixels(data: &mut [u8]) {
    for px in data.chunks_exact_mut(4) {
        px[0] = 255 - px[0];
        px[1] = 255 - px[1];
        px[2] = 255 - px[2];
    }
}

fn encode_png(b: Bgra, invert: bool) -> Option<Vec<u8>> {
    let mut rgba = b.data;
    if invert {
        invert_pixels(&mut rgba);
    }
    for px in rgba.chunks_exact_mut(4) {
        px.swap(0, 2);
    }
    let img = image::RgbaImage::from_raw(b.width, b.height, rgba)?;
    let mut out = std::io::Cursor::new(Vec::new());
    img.write_to(&mut out, image::ImageFormat::Png).ok()?;
    Some(out.into_inner())
}

/// Damalı zemin dokusu (bir kez üretilir; pencere iş parçacığında).
fn checker(dark: bool) -> Arc<RenderImage> {
    thread_local! {
        static C: std::cell::RefCell<[Option<Arc<RenderImage>>; 2]> = const { std::cell::RefCell::new([None, None]) };
    }
    C.with(|c| {
        let mut c = c.borrow_mut();
        let slot = &mut c[dark as usize];
        slot.get_or_insert_with(|| {
            let (n, cell) = (1024u32, 8u32);
            let (a, b) = if dark { (0x2a, 0x36) } else { (0xff, 0xe6) };
            let mut data = Vec::with_capacity((n * n * 4) as usize);
            for y in 0..n {
                for x in 0..n {
                    let v = if ((x / cell) + (y / cell)) % 2 == 0 { a } else { b };
                    data.extend_from_slice(&[v, v, v, 255]);
                }
            }
            render_image(&Bgra { width: n, height: n, data }).expect("checker")
        })
        .clone()
    })
}

impl ImageView {
    fn new(path: PathBuf, dims: Option<(u32, u32)>, raw: bool, active: Rc<Cell<bool>>, cx: &mut Context<Self>) -> Self {
        let mut v = Self {
            path: path.clone(),
            active,
            dims: dims.map(|(w, h)| (w as f32, h as f32)),
            thumb: None,
            delays: Vec::new(),
            frames: Vec::new(),
            frame: 0,
            has_alpha: false,
            exif: Vec::new(),
            state: State::Loading,
            zoom: None,
            offset: (0.0, 0.0),
            drag: None,
            label_until: None,
            label_task: None,
            inverted: false,
            frames_inverted: false,
            invert_task: None,
            invert_generation: 0,
            show_exif: false,
            raw_preview: None,
            raw_detail: None,
            pending_actions: PendingActions::default(),
            _tasks: Vec::new(),
        };
        // pencere kapanınca ya da başka dosyaya geçilince GPU dokuları bırakılır
        cx.on_release(|v: &mut Self, cx| {
            for img in v.frames.drain(..).chain(v.thumb.take()) {
                cx.drop_image(img, None);
            }
        })
        .detach();
        if raw {
            let load = cx.background_spawn(async move {
                let stamp = FileStamp::read(&path);
                let preview = rf_win::look::decode::decode_raw_preview(&path, RAW_PREVIEW_SIDE)?;
                if stamp != FileStamp::read(&path) {
                    return None;
                }
                let raw_preview = RawPreview { orientation: preview.orientation, stamp };
                Some((ready(preview), raw_preview))
            });
            v._tasks.push(cx.spawn(async move |this, cx| {
                let preview = load.await;
                let _ = this.update(cx, |v, cx| {
                    if !v.active.get() {
                        return;
                    }
                    match preview {
                        Some((image, preview)) => {
                            v.raw_preview = Some(preview);
                            v.loaded(Ok(image), cx);
                        }
                        None => v.load_with_thumbnail(true, cx),
                    }
                });
            }));
        } else {
            v.load_with_thumbnail(false, cx);
        }
        v
    }

    fn load_with_thumbnail(&mut self, raw: bool, cx: &mut Context<Self>) {
        use rf_win::look::decode::{decode_full, decode_picture};
        use rf_win::thumbs::Kind;

        // önce kabuk küçük resmi (çoğunlukla önbellekte, anında)
        let p = self.path.clone();
        let kind = if raw { Kind::ThumbnailOnly } else { Kind::Thumbnail };
        let thumb = cx.background_spawn(async move { rf_win::thumbs::get_image(&p, 256, kind).ok() });
        self._tasks.push(cx.spawn(async move |this, cx| {
            if let Some(t) = thumb.await {
                let _ = this.update(cx, |v, cx| {
                    if v.active.get() && v.frames.is_empty() {
                        v.dims.get_or_insert((t.width as f32, t.height as f32));
                        v.thumb = render_image(&t);
                        cx.notify();
                    }
                });
            }
        }));
        let path = self.path.clone();
        let decode = if raw { decode_picture } else { decode_full };
        let full = cx.background_spawn(async move { decode(&path, MAX_SIDE).map(ready) });
        self._tasks.push(cx.spawn(async move |this, cx| {
            let r = full.await;
            let _ = this.update(cx, |v, cx| v.loaded(r, cx));
        }));
    }

    fn loaded(&mut self, r: anyhow::Result<Ready>, cx: &mut Context<Self>) {
        if !self.active.get() {
            return;
        }
        match r {
            Ok(d) => {
                log::debug!("look image {} ready via {:?}", self.path.display(), d.source);
                match d.source {
                    DecodedSource::WindowsCodec => crate::look::trace::mark("windows codec image"),
                    DecodedSource::EmbeddedJpeg => crate::look::trace::mark("embedded JPEG image"),
                    DecodedSource::ShellThumbnail => crate::look::trace::mark("shell photo thumbnail"),
                    _ => {}
                }
                crate::look::trace::mark(if self.raw_preview.is_some() { "raw embedded preview" } else { "tam resim" });
                self.dims = Some((d.width as f32, d.height as f32));
                self.exif = d.exif;
                self.has_alpha = d.has_alpha;
                self.delays = d.delays;
                for img in std::mem::replace(&mut self.frames, d.frames) {
                    cx.drop_image(img, None);
                }
                self.frames_inverted = false;
                self.refresh_inversion(cx);
                if let Some(t) = self.thumb.take() {
                    cx.drop_image(t, None);
                }
                self.state = State::Ready;
                if self.frames.len() > 1 {
                    self.animate(cx);
                }
            }
            Err(e) => {
                log::warn!("look image {}: {e:#}", self.path.display());
                self.state = State::Failed(e.to_string());
            }
        }
        if self.raw_detail.is_none() {
            self.run_pending_actions(cx);
        }
        cx.notify();
    }

    fn load_raw_detail(&mut self, cx: &mut Context<Self>) {
        let Some(preview) = self.raw_preview.take() else {
            return;
        };
        let path = self.path.clone();
        let load = cx.background_spawn(async move {
            let before = FileStamp::read(&path);
            if preview.stamp.is_some() && preview.stamp != before {
                anyhow::bail!("RAW file changed after the preview was loaded");
            }
            let decoded = rf_win::look::decode::decode_raw_detail(&path, MAX_SIDE, preview.orientation)?;
            if before != FileStamp::read(&path) {
                anyhow::bail!("RAW file changed while loading detail");
            }
            Ok(ready(decoded))
        });
        self.raw_detail = Some(cx.spawn(async move |this, cx| {
            let result = load.await;
            let _ = this.update(cx, |v, cx| {
                if !v.active.get() {
                    return;
                }
                match result {
                    Ok(mut detail) => {
                        let frame_size = |f: &Arc<RenderImage>| {
                            let size = f.size(0);
                            (size.width.0 as u32, size.height.0 as u32)
                        };
                        if v.frames.first().zip(detail.frames.first()).is_some_and(|(preview, image)| {
                            detail_improves(frame_size(preview), frame_size(image))
                        }) {
                            if let (Some(zoom), Some((width, _))) = (v.zoom, v.dims) {
                                v.zoom = Some(zoom * width / detail.width as f32);
                            }
                            if detail.exif.is_empty() {
                                detail.exif = std::mem::take(&mut v.exif);
                            }
                            v.loaded(Ok(detail), cx);
                        }
                    }
                    Err(e) => log::warn!("look RAW detail {}: {e:#}", v.path.display()),
                }
                v.raw_detail = None;
                v.run_pending_actions(cx);
            });
        }));
    }

    fn run_pending_actions(&mut self, cx: &mut Context<Self>) {
        for action in self.pending_actions.take() {
            match action {
                ImageAction::Copy => self.copy(cx),
                ImageAction::SavePng => self.save_png(cx),
            }
        }
    }

    fn wait_for_image(&mut self, action: ImageAction, cx: &mut Context<Self>) -> bool {
        if !self.active.get() {
            return true;
        }
        if matches!(self.state, State::Loading) {
            self.pending_actions.push(action);
            return true;
        }
        if self.raw_preview.is_none() && self.raw_detail.is_none() {
            return false;
        }
        self.pending_actions.push(action);
        self.load_raw_detail(cx);
        true
    }

    fn animate(&mut self, cx: &mut Context<Self>) {
        let delays: Vec<u32> = self.delays.clone();
        self._tasks.push(cx.spawn(async move |this, cx| {
            let mut i = 0usize;
            loop {
                cx.background_executor().timer(Duration::from_millis(delays[i % delays.len()].max(20) as u64)).await;
                i += 1;
                if this
                    .update(cx, |v, cx| {
                        v.frame = i % v.frames.len().max(1);
                        cx.notify();
                    })
                    .is_err()
                {
                    break;
                }
            }
        }));
    }

    fn toggle_invert(&mut self, cx: &mut Context<Self>) {
        self.inverted = !self.inverted;
        self.refresh_inversion(cx);
        cx.notify();
    }

    fn refresh_inversion(&mut self, cx: &mut Context<Self>) {
        self.invert_generation = self.invert_generation.wrapping_add(1);
        self.invert_task = None;
        if self.inverted == self.frames_inverted || self.frames.is_empty() {
            return;
        }
        let frames = self.frames.clone();
        let generation = self.invert_generation;
        let inverted = self.inverted;
        let work = cx.background_spawn(async move {
            frames.iter().map(|f| {
                let mut b = pixels_of(f)?;
                invert_pixels(&mut b.data);
                render_image_owned(b)
            }).collect::<Option<Vec<_>>>()
        });
        self.invert_task = Some(cx.spawn(async move |this, cx| {
            let turned = work.await;
            let _ = this.update(cx, |v, cx| {
                if v.active.get() && v.invert_generation == generation {
                    v.invert_task = None;
                    if let Some(turned) = turned {
                        for img in std::mem::replace(&mut v.frames, turned) {
                            cx.drop_image(img, None);
                        }
                        v.frames_inverted = inverted;
                        cx.notify();
                    }
                }
            });
        }));
    }

    fn png_bytes(&self) -> Option<Vec<u8>> {
        let f = self.frames.get(self.frame.min(self.frames.len().saturating_sub(1)))?;
        encode_png(pixels_of(f)?, self.inverted != self.frames_inverted)
    }

    fn copy(&mut self, cx: &mut Context<Self>) {
        if self.wait_for_image(ImageAction::Copy, cx) {
            return;
        }
        if let Some(png) = self.png_bytes() {
            cx.write_to_clipboard(ClipboardItem::new_image(&Image::from_bytes(ImageFormat::Png, png)));
        }
    }

    fn save_png(&mut self, cx: &mut Context<Self>) {
        if self.wait_for_image(ImageAction::SavePng, cx) {
            return;
        }
        let Some(png) = self.png_bytes() else { return };
        let dir = self.path.parent().map(Path::to_path_buf).unwrap_or_default();
        let stem = self.path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "resim".into());
        let rx = cx.prompt_for_new_path(&dir, Some(&format!("{stem}.png")));
        cx.spawn(async move |_, _| {
            if let Ok(Ok(Some(target))) = rx.await {
                if let Err(e) = std::fs::write(&target, png) {
                    log::warn!("look save png: {e}");
                }
            }
        })
        .detach();
    }

    fn show_label(&mut self, cx: &mut Context<Self>) {
        self.label_until = Some(Instant::now() + Duration::from_millis(900));
        self.label_task = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(950)).await;
            let _ = this.update(cx, |_, cx| cx.notify());
        }));
    }

    /// Şu anki ölçek, sığdırma ölçeği ve gösterilen boyut.
    fn layout(&self, area: (f32, f32)) -> Option<(f32, f32, (f32, f32))> {
        let dims = self.dims?;
        let fit = zoom::fit_zoom(dims, area);
        let z = self.zoom.unwrap_or(fit);
        Some((z, fit, (dims.0 * z, dims.1 * z)))
    }
}

fn area_of(window: &Window) -> (f32, f32) {
    let s = window.viewport_size();
    (f32::from(s.width), f32::from(s.height))
}

impl Render for ImageView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let light = cx.global::<LookSettings>().look_image_theme == LookImageTheme::Light;
        let (bg, fg) = if light { (rgb(0xf3f3f3), rgb(0x1a1a1a)) } else { (rgb(0x1c1c1c), rgb(0xf0f0f0)) };
        let area = area_of(window);
        let layout = self.layout(area);
        if let Some((_, _, shown)) = layout {
            self.offset = zoom::clamp_offset(self.offset, shown, area);
        }
        let (ox, oy) = self.offset;
        let image = self.frames.get(self.frame).cloned().or_else(|| self.thumb.clone());
        let label = self.label_until.filter(|t| Instant::now() < *t).and(layout).map(|(z, ..)| format!("{:.0}%", z * 100.0));

        let mut root = div()
            .id("look-image")
            .relative()
            .size_full()
            .overflow_hidden()
            .bg(bg)
            .on_scroll(cx.listener(|v, ev: &ScrollEvent, window, cx| {
                // çentik: Windows'ta 3 satır (yumuşak kaydırma bunu parçalara bölerek gönderir);
                // dokunmatik yüzeyin piksel kaydırmasında ~100 piksel
                let dy = match ev.delta {
                    ScrollDelta::Pixels(p) => f32::from(p.y) / 100.0,
                    ScrollDelta::Lines(l) => l.y / 3.0,
                };
                if dy == 0.0 {
                    return;
                }
                let area = area_of(window);
                let Some((z, fit, _)) = v.layout(area) else { return };
                let nz = zoom::step(z, fit, dy);
                let cursor = (f32::from(ev.position.x), f32::from(ev.position.y));
                v.offset = zoom::zoom_offset(v.offset, cursor, z, nz);
                v.zoom = if (nz - fit).abs() < 1e-6 { None } else { Some(nz) };
                if v.raw_preview.is_some() && nz > z {
                    if let (Some((w, h)), Some(frame)) = (v.dims, v.frames.first()) {
                        let size = frame.size(0);
                        let scale = nz * window.scale_factor();
                        if w * scale > size.width.0 as f32 || h * scale > size.height.0 as f32 {
                            v.load_raw_detail(cx);
                        }
                    }
                }
                v.show_label(cx);
                cx.notify();
            }))
            .on_mouse_down(MouseButton::Left, cx.listener(|v, ev: &MouseDownEvent, _, cx| {
                if ev.click_count == 2 {
                    v.zoom = None;
                    v.show_label(cx);
                    cx.notify();
                    return;
                }
                v.drag = Some(((f32::from(ev.position.x), f32::from(ev.position.y)), v.offset));
            }))
            .on_mouse_up(MouseButton::Left, cx.listener(|v, _: &MouseUpEvent, _, _| v.drag = None))
            .on_mouse_move(cx.listener(|v, ev: &MouseMoveEvent, _, cx| {
                if let Some((start, from)) = v.drag {
                    if ev.pressed_button != Some(MouseButton::Left) {
                        v.drag = None;
                        return;
                    }
                    v.offset = (from.0 + f32::from(ev.position.x) - start.0, from.1 + f32::from(ev.position.y) - start.1);
                    cx.notify();
                }
            }));

        if let (Some(img_src), Some((_, _, shown))) = (image, layout) {
            if self.has_alpha && !self.inverted {
                root = root.child(
                    div()
                        .absolute()
                        .left(px(ox))
                        .top(px(oy))
                        .w(px(shown.0))
                        .h(px(shown.1))
                        .overflow_hidden()
                        .child(gpui_kit::img(checker(!light)).w(px(1024.)).h(px(1024.))),
                );
            }
            root = root.child(gpui_kit::img(img_src).absolute().left(px(ox)).top(px(oy)).w(px(shown.0)).h(px(shown.1)).object_fit(ObjectFit::Fill));
        } else if let State::Failed(e) = &self.state {
            root = root.child(
                v_flex()
                    .size_full()
                    .items_center()
                    .justify_center()
                    .gap_2()
                    .text_color(fg)
                    .child(t!("Bu resim açılamadı"))
                    .child(div().text_xs().opacity(0.7).child(e.clone())),
            );
        }
        if let Some(l) = label {
            root = root.child(
                div().absolute().inset_0().flex().items_center().justify_center().child(
                    div().px_4().py_2().rounded(px(8.)).bg(hsla(0., 0., 0., 0.6)).text_color(white()).text_lg().child(l),
                ),
            );
        }
        if self.show_exif && !self.exif.is_empty() {
            root = root.child(
                v_flex()
                    .id("look-exif")
                    .absolute()
                    .left(px(12.))
                    .bottom(px(12.))
                    .max_h(px((area.1 - 80.0).max(100.0)))
                    .overflow_y_scroll()
                    .p_3()
                    .gap_0p5()
                    .rounded(px(8.))
                    .bg(hsla(0., 0., 0., 0.65))
                    .text_color(white())
                    .text_xs()
                    .children(self.exif.iter().map(|(k, v)| h_flex().gap_2().child(div().opacity(0.7).child(k.clone())).child(v.clone()))),
            );
        }
        root.when(matches!(self.state, State::Loading) && self.thumb.is_none(), |d| {
            d.child(div().absolute().inset_0().flex().items_center().justify_center().text_color(fg).opacity(0.6).child(t!("Yükleniyor…")))
        })
    }
}

#[cfg(test)]
mod tests {
    use std::fs;

    use rf_win::thumbs::Bgra;

    use super::{FileStamp, ImageAction, PendingActions, detail_improves, encode_png, invert_pixels};

    #[test]
    fn detail_must_add_pixels_without_changing_the_crop() {
        let preview = (1616, 1080);
        assert!(detail_improves(preview, (4608, 3072)));
        assert!(!detail_improves(preview, preview));
        assert!(!detail_improves(preview, (1024, 768)));
        assert!(!detail_improves(preview, (4000, 3000)));
        assert!(!detail_improves(preview, (1080, 1616)));
        assert!(!detail_improves(preview, (4000, 960)));
    }

    #[test]
    fn repeated_actions_during_decode_are_queued_once_in_order() {
        let mut pending = PendingActions::default();
        pending.push(ImageAction::SavePng);
        pending.push(ImageAction::Copy);
        pending.push(ImageAction::SavePng);
        pending.push(ImageAction::Copy);
        assert_eq!(pending.take(), vec![ImageAction::SavePng, ImageAction::Copy]);
        assert!(pending.take().is_empty());
        pending.push(ImageAction::Copy);
        assert_eq!(pending.take(), vec![ImageAction::Copy]);
    }

    #[test]
    fn inversion_preserves_alpha_and_is_reversible() {
        let original = [0, 64, 255, 118, 255, 1, 42, 254];
        let mut pixels = original;
        invert_pixels(&mut pixels);
        assert_eq!(pixels, [255, 191, 0, 118, 0, 254, 213, 254]);
        invert_pixels(&mut pixels);
        assert_eq!(pixels, original);
    }

    #[test]
    fn png_export_applies_an_inversion_that_has_not_been_rendered_yet() {
        let exported = encode_png(Bgra { width: 1, height: 1, data: vec![11, 37, 199, 127] }, true).unwrap();
        let pixels = image::load_from_memory_with_format(&exported, image::ImageFormat::Png).unwrap().into_rgba8();
        assert_eq!(pixels.as_raw(), &[56, 218, 244, 127]);
    }

    #[test]
    fn file_stamp_detects_a_raw_replaced_at_the_same_path() {
        let path = std::env::temp_dir().join(format!("rf-look-file-stamp-{}.arw", std::process::id()));
        fs::write(&path, b"initial").unwrap();
        let initial = FileStamp::read(&path);
        fs::write(&path, b"replacement").unwrap();
        let replacement = FileStamp::read(&path);
        fs::remove_file(&path).unwrap();
        assert!(initial.is_some() && replacement.is_some());
        assert_ne!(initial, replacement);
        assert!(FileStamp::read(&path).is_none());
    }
}
