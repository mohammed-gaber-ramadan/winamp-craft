//! Taskbar integration: Previous / Play-Pause / Next buttons under the taskbar preview, and a
//! preview card with the cover and the current track instead of a shrunken player.
use eframe::egui;
use std::{cell::RefCell, sync::mpsc};
use windows::{core::*, Win32::{Foundation::*, Graphics::{Dwm::*, Gdi::*}, System::Com::*, UI::{Shell::*, WindowsAndMessaging::*}}};

pub const TITLE: &str = "Winamp Craft";

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Action { Previous, PlayPause, Next }

/// The player's own top-level window (by process, so a folder or another program named
/// "Winamp Craft" is never picked by mistake).
pub fn main_window() -> Option<HWND> {
    unsafe extern "system" fn each(hwnd: HWND, found: LPARAM) -> BOOL { std::panic::catch_unwind(|| unsafe { check(hwnd, found) }).unwrap_or(FALSE) }
    unsafe fn check(hwnd: HWND, found: LPARAM) -> BOOL { unsafe {
        let mut pid = 0;
        GetWindowThreadProcessId(hwnd, Some(&mut pid));
        if pid == std::process::id() {
            let mut buf = [0u16; 64];
            // InternalGetWindowText never sends a message to the window. GetWindowTextW would, and
            // from the tray thread that can deadlock with the main thread while the player closes.
            let n = InternalGetWindowText(hwnd, &mut buf).max(0) as usize;
            if String::from_utf16_lossy(&buf[..n]) == TITLE { *(found.0 as *mut HWND) = hwnd; return FALSE; }
        }
        TRUE
    }}
    let mut found = HWND::default();
    unsafe { let _ = EnumWindows(Some(each), LPARAM(&mut found as *mut HWND as isize)); }
    (!found.0.is_null()).then_some(found)
}

#[derive(Clone, Default, PartialEq)]
pub struct Info { pub playing: bool, pub title: String, pub artist: String, pub art: Option<std::path::PathBuf> }

struct Inner {
    hwnd: HWND, list: ITaskbarList3, icons: [HICON; 4], added: bool, info: Info,
    art: Option<(u32, u32, Vec<u8>)>, created_msg: u32, tx: mpsc::Sender<Action>, ctx: egui::Context,
}
thread_local! { static INNER: RefCell<Option<Inner>> = const { RefCell::new(None) }; }

pub struct Taskbar { pub events: mpsc::Receiver<Action> }

const IDS: [u32; 3] = [101, 102, 103];

/// White transport glyphs, anti-aliased, drawn at the system small-icon size.
fn glyph(size: u32, kind: usize) -> Vec<u8> {
    let shapes: Vec<Vec<(f32, f32)>> = match kind {
        0 => vec![vec![(0.18, 0.2), (0.3, 0.2), (0.3, 0.8), (0.18, 0.8)], vec![(0.82, 0.2), (0.82, 0.8), (0.34, 0.5)]],
        1 => vec![vec![(0.28, 0.16), (0.28, 0.84), (0.84, 0.5)]],
        2 => vec![vec![(0.24, 0.18), (0.42, 0.18), (0.42, 0.82), (0.24, 0.82)], vec![(0.58, 0.18), (0.76, 0.18), (0.76, 0.82), (0.58, 0.82)]],
        _ => vec![vec![(0.18, 0.2), (0.18, 0.8), (0.66, 0.5)], vec![(0.7, 0.2), (0.82, 0.2), (0.82, 0.8), (0.7, 0.8)]],
    };
    let mut out = Vec::with_capacity((size * size * 4) as usize);
    for y in 0..size { for x in 0..size {
        let mut hits = 0;
        for sy in 0..4 { for sx in 0..4 {
            let (px, py) = ((x as f32 + (sx as f32 + 0.5) / 4.) / size as f32, (y as f32 + (sy as f32 + 0.5) / 4.) / size as f32);
            if shapes.iter().any(|poly| { let mut inside = false; let mut j = poly.len() - 1; for i in 0..poly.len() { let (ax, ay) = poly[i]; let (bx, by) = poly[j]; if (ay > py) != (by > py) && px < (bx - ax) * (py - ay) / (by - ay) + ax { inside = !inside; } j = i; } inside }) { hits += 1; }
        }}
        out.extend([255, 255, 255, (hits * 255 / 16) as u8]);
    }}
    out
}
unsafe fn icon(size: u32, rgba: &[u8]) -> Result<HICON> { unsafe {
    let mut bgra = Vec::with_capacity(rgba.len());
    for p in rgba.chunks_exact(4) { bgra.extend_from_slice(&[p[2], p[1], p[0], p[3]]); }
    let mask = vec![0u8; (size * size / 8) as usize];
    CreateIcon(None, size as i32, size as i32, 1, 32, mask.as_ptr(), bgra.as_ptr())
}}
fn button(id: u32, icon: HICON, tip: &str) -> THUMBBUTTON {
    let mut b = THUMBBUTTON { dwMask: THB_ICON | THB_TOOLTIP | THB_FLAGS, iId: id, hIcon: icon, dwFlags: THBF_ENABLED, ..Default::default() };
    for (i, u) in tip.encode_utf16().take(259).enumerate() { b.szTip[i] = u; }
    b
}
fn buttons(info: &Info, icons: &[HICON; 4]) -> [THUMBBUTTON; 3] {
    [button(IDS[0], icons[0], &crate::i18n::plain("Previous track")),
     if info.playing { button(IDS[1], icons[2], &crate::i18n::plain("Pause")) } else { button(IDS[1], icons[1], &crate::i18n::plain("Play")) },
     button(IDS[2], icons[3], &crate::i18n::plain("Next track"))]
}
/// Use the shared state briefly. Never call Windows while holding it: taskbar and DWM calls can
/// send messages straight back into `subclass`, which would find it still borrowed.
fn with<R>(f: impl FnOnce(&mut Inner) -> R) -> Option<R> {
    INNER.with(|slot| slot.try_borrow_mut().ok().and_then(|mut slot| slot.as_mut().map(f)))
}
/// Everything needed to talk to the taskbar, copied out of the shared state.
struct Call { list: ITaskbarList3, hwnd: HWND, buttons: [THUMBBUTTON; 3], tip: Vec<u16>, added: bool }
fn call(inner: &Inner) -> Call {
    Call { list: inner.list.clone(), hwnd: inner.hwnd, buttons: buttons(&inner.info, &inner.icons), tip: tooltip(&inner.info).encode_utf16().chain(Some(0)).collect(), added: inner.added }
}
/// Add (or refresh) the preview buttons and tooltip; returns whether the buttons are in place.
fn push(c: &Call, add: bool) -> bool {
    unsafe {
        let ok = if add { c.list.ThumbBarAddButtons(c.hwnd, &c.buttons).is_ok() } else { c.list.ThumbBarUpdateButtons(c.hwnd, &c.buttons).is_ok() };
        let _ = c.list.SetThumbnailTooltip(c.hwnd, PCWSTR(c.tip.as_ptr()));
        ok
    }
}
fn tooltip(info: &Info) -> String {
    if info.title.is_empty() { TITLE.into() } else if info.artist.is_empty() { info.title.clone() } else { format!("{} — {}", info.title, info.artist) }
}

/// Compose the taskbar preview: cover on the left, title and artist on the right (BGRA, top-down).
fn card(width: i32, height: i32, info: &Info, art: Option<&(u32, u32, Vec<u8>)>) -> Option<HBITMAP> { unsafe {
    let (w, h) = (width.max(16), height.max(16));
    let header = BITMAPINFO { bmiHeader: BITMAPINFOHEADER { biSize: size_of::<BITMAPINFOHEADER>() as u32, biWidth: w, biHeight: -h, biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default() }, ..Default::default() };
    let dc = CreateCompatibleDC(None);
    let mut bits = std::ptr::null_mut();
    let bitmap = CreateDIBSection(Some(dc), &header, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
    let old = SelectObject(dc, bitmap.into());
    let pixels = std::slice::from_raw_parts_mut(bits as *mut u8, (w * h * 4) as usize);
    for p in pixels.chunks_exact_mut(4) { p.copy_from_slice(&[56, 37, 37, 255]); }
    let pad = (h / 12).max(4);
    let side = (h - 2 * pad).min(w / 2);
    match art {
        Some((aw, ah, rgba)) => for y in 0..side { for x in 0..side {
            let sx = (x as u32 * aw / side as u32).min(aw - 1); let sy = (y as u32 * ah / side as u32).min(ah - 1);
            let s = ((sy * aw + sx) * 4) as usize; let d = (((y + pad) * w + x + pad) * 4) as usize;
            pixels[d..d + 4].copy_from_slice(&[rgba[s + 2], rgba[s + 1], rgba[s], 255]);
        }},
        None => {
            // Placeholder: the app's lightning mark on a dark tile.
            let mark = crate::tray::icon_data(side.max(1) as u32);
            for y in 0..side { for x in 0..side {
                let s = ((y * side + x) * 4) as usize; let d = (((y + pad) * w + x + pad) * 4) as usize;
                pixels[d..d + 4].copy_from_slice(&[mark.rgba[s + 2], mark.rgba[s + 1], mark.rgba[s], 255]);
            }}
        }
    }
    let text_left = side + 2 * pad;
    let rtl = crate::text::right_to_left(&info.title);
    let draw = |text: &str, top: i32, bottom: i32, px: i32, weight: i32, color: u32| {
        let font = CreateFontW(-px, 0, 0, 0, weight, 0, 0, 0, DEFAULT_CHARSET, OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, CLEARTYPE_QUALITY, 0, w!("Segoe UI"));
        let previous = SelectObject(dc, font.into());
        SetBkMode(dc, TRANSPARENT); SetTextColor(dc, COLORREF(color));
        let mut rect = RECT { left: text_left, top, right: w - pad, bottom };
        let mut wide: Vec<u16> = text.encode_utf16().collect();
        let flags = DT_WORDBREAK | DT_END_ELLIPSIS | DT_NOPREFIX | DT_EDITCONTROL | if rtl { DT_RTLREADING | DT_RIGHT } else { DRAW_TEXT_FORMAT(0) };
        DrawTextW(dc, &mut wide, &mut rect, flags);
        SelectObject(dc, previous); let _ = DeleteObject(font.into());
    };
    let title = if info.title.is_empty() { TITLE.to_owned() } else { info.title.clone() };
    let size = (h / 7).clamp(11, 28);
    draw(&title, pad, h * 2 / 3, size, 600, 0x00ffffff);
    let status = crate::i18n::plain(if info.playing { "Playing" } else { "Paused" });
    let second = if info.artist.is_empty() { status } else { format!("{} · {}", info.artist, status) };
    draw(&second, h * 2 / 3, h - pad, (size * 4 / 5).max(10), 400, 0x007bbfcd);
    let _ = GdiFlush();
    // GDI text leaves alpha at zero; the preview must be opaque.
    for p in pixels.chunks_exact_mut(4) { p[3] = 255; }
    SelectObject(dc, old);
    let _ = DeleteDC(dc);
    Some(bitmap)
}}

unsafe extern "system" fn subclass(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM, _id: usize, _data: usize) -> LRESULT {
    // A panic must never cross into Windows (Rust would stop the whole program).
    match std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| handle(hwnd, msg, wp, lp))) {
        Ok(Some(result)) => result,
        _ => unsafe { DefSubclassProc(hwnd, msg, wp, lp) },
    }
}
fn handle(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> Option<LRESULT> {
    const WM_DWMSENDICONICTHUMBNAIL: u32 = 0x0323;
    const WM_DWMSENDICONICLIVEPREVIEWBITMAP: u32 = 0x0326;
    if msg == WM_COMMAND && (wp.0 >> 16) as u32 == THBN_CLICKED {
        let action = match (wp.0 & 0xffff) as u32 { 101 => Action::Previous, 102 => Action::PlayPause, 103 => Action::Next, _ => return None };
        with(|i| { let _ = i.tx.send(action); i.ctx.request_repaint(); });
        return Some(LRESULT(0));
    }
    if msg == WM_DWMSENDICONICTHUMBNAIL || msg == WM_DWMSENDICONICLIVEPREVIEWBITMAP {
        let (info, art) = with(|i| (i.info.clone(), i.art.clone()))?;
        unsafe {
            if msg == WM_DWMSENDICONICTHUMBNAIL {
                let (mw, mh) = (((lp.0 >> 16) & 0xffff) as i32, (lp.0 & 0xffff) as i32);
                if let Some(bitmap) = card(mw, mh.min(mw * 9 / 20).max(16), &info, art.as_ref()) { let _ = DwmSetIconicThumbnail(hwnd, bitmap, 0); let _ = DeleteObject(bitmap.into()); }
            } else {
                let mut rect = RECT::default();
                let _ = GetClientRect(hwnd, &mut rect);
                let w = rect.right - rect.left;
                if let Some(bitmap) = card(w, (rect.bottom - rect.top).min(w * 9 / 20), &info, art.as_ref()) { let _ = DwmSetIconicLivePreviewBitmap(hwnd, bitmap, None, 0); let _ = DeleteObject(bitmap.into()); }
            }
        }
        return Some(LRESULT(0));
    }
    if msg != 0 && with(|i| i.created_msg) == Some(msg) {
        // The taskbar button was (re)created, for example after the player came back from the tray.
        if let Some(c) = with(|i| call(i)) { let ok = push(&c, true); with(|i| i.added = ok); }
    }
    None
}

impl Taskbar {
    /// Attach to the player's window. Call on the UI thread once the window exists.
    pub fn attach(ctx: egui::Context) -> std::result::Result<Self, String> {
        let hwnd = main_window().ok_or("player window not found")?;
        unsafe {
            let list: ITaskbarList3 = CoCreateInstance(&TaskbarList, None, CLSCTX_INPROC_SERVER).map_err(|e| e.message())?;
            list.HrInit().map_err(|e| e.message())?;
            let size = GetSystemMetrics(SM_CXSMICON).clamp(16, 64) as u32;
            let mut icons = [HICON::default(); 4];
            for (i, slot) in icons.iter_mut().enumerate() { *slot = icon(size, &glyph(size, i)).map_err(|e| e.message())?; }
            let (tx, events) = mpsc::channel();
            let created_msg = RegisterWindowMessageW(w!("TaskbarButtonCreated"));
            let on: BOOL = TRUE;
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_FORCE_ICONIC_REPRESENTATION, &on as *const _ as _, size_of::<BOOL>() as u32);
            let _ = DwmSetWindowAttribute(hwnd, DWMWA_HAS_ICONIC_BITMAP, &on as *const _ as _, size_of::<BOOL>() as u32);
            let mut inner = Inner { hwnd, list, icons, added: false, info: Info::default(), art: None, created_msg, tx, ctx };
            inner.added = push(&call(&inner), true);
            INNER.with(|slot| *slot.borrow_mut() = Some(inner));
            if !SetWindowSubclass(hwnd, Some(subclass), 0x5743, 0).as_bool() { return Err("could not watch taskbar clicks".into()); }
            Ok(Self { events })
        }
    }
    /// Whether the preview buttons were accepted by the taskbar.
    pub fn buttons_ready(&self) -> bool { INNER.with(|i| i.borrow().as_ref().is_some_and(|i| i.added)) }
    pub fn update(&mut self, info: Info) {
        let Some((same, new_art)) = with(|i| (i.info == info, i.info.art != info.art)) else { return };
        if same { return; }
        let art = if new_art { Some(info.art.as_ref().and_then(|p| image::open(p).ok()).map(|img| { let img = img.thumbnail(256, 256).to_rgba8(); (img.width(), img.height(), img.into_raw()) })) } else { None };
        let Some(c) = with(|i| { if let Some(art) = art { i.art = art; } i.info = info; call(i) }) else { return };
        let ok = push(&c, !c.added);
        if !c.added { with(|i| i.added = ok); }
        unsafe { let _ = DwmInvalidateIconicBitmaps(c.hwnd); }
    }
    /// The preview card as RGBA pixels, for checks without a taskbar.
    #[cfg_attr(not(test), allow(dead_code))]
    pub fn render_card(width: i32, height: i32, info: &Info) -> Option<Vec<u8>> {
        let art = info.art.as_ref().and_then(|p| image::open(p).ok()).map(|img| { let img = img.to_rgba8(); (img.width(), img.height(), img.into_raw()) });
        unsafe {
            let bitmap = card(width, height, info, art.as_ref())?;
            let mut dib = DIBSECTION::default();
            GetObjectW(bitmap.into(), size_of::<DIBSECTION>() as i32, Some(&mut dib as *mut _ as _));
            let bytes = std::slice::from_raw_parts(dib.dsBm.bmBits as *const u8, (width * height * 4) as usize);
            let rgba = bytes.chunks_exact(4).flat_map(|p| [p[2], p[1], p[0], p[3]]).collect();
            let _ = DeleteObject(bitmap.into());
            Some(rgba)
        }
    }
}
impl Drop for Taskbar {
    fn drop(&mut self) {
        INNER.with(|slot| if let Some(inner) = slot.borrow_mut().take() { unsafe {
            let _ = RemoveWindowSubclass(inner.hwnd, Some(subclass), 0x5743);
            for icon in inner.icons { let _ = DestroyIcon(icon); }
        }});
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn transport_glyphs_and_preview_card_draw() {
        for kind in 0..4 { let g = glyph(16, kind); assert!(g.chunks(4).any(|p| p[3] == 255) && g.chunks(4).any(|p| p[3] == 0)); }
        let info = Info { playing: true, title: "عمرو دياب - تملي معاك".into(), artist: "Artist".into(), art: None };
        let rgba = Taskbar::render_card(240, 108, &info).expect("card");
        assert_eq!(rgba.len(), 240 * 108 * 4);
        assert!(rgba.chunks(4).all(|p| p[3] == 255));
        let bright = rgba.chunks(4).filter(|p| p[0] > 200 && p[1] > 200 && p[2] > 200).count();
        assert!(bright > 50, "title text drawn: {bright}");
    }
}
