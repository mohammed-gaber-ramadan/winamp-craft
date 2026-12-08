//! Display-only shaping: keep stored titles, paths and searches as original Unicode.
use eframe::egui::{self, Align2, Color32, FontId, Pos2, Rect, Response, Sense, Vec2};
use std::collections::VecDeque;
use windows::{core::w, Win32::{Foundation::{COLORREF, RECT}, Graphics::Gdi::*}};

/// Focus a newly opened field once, so Tab and pointer focus can leave it.
pub fn focus_once(response:&Response,pending:&mut bool){if *pending{response.request_focus();*pending=false;}}
pub fn needs_shaping(text: &str) -> bool {
    // Only logical-order Hebrew/Arabic needs the Windows shaper. Presentation forms come from
    // the interface translator, already joined and in visual order, and draw as they are.
    text.chars().any(|c| matches!(c as u32, 0x590..=0x8ff))
}
pub fn right_to_left(text: &str) -> bool {
    text.chars().find(|c| c.is_alphabetic()).is_some_and(|c| needs_shaping(&c.to_string()))
}
pub fn install_fonts(ctx: &egui::Context) {
    // Read Windows' font in place, without redistributing it.
    let dir = std::path::PathBuf::from(std::env::var_os("WINDIR").unwrap_or_else(|| "C:\\Windows".into())).join("Fonts");
    let mut fonts = egui::FontDefinitions::default();
    // Segoe UI covers most scripts; Tahoma adds the joined Arabic letter forms the translated
    // interface draws with.
    for (name, file) in [("windows-unicode", "segoeui.ttf"), ("windows-arabic", "tahoma.ttf")] {
        if let Ok(bytes) = std::fs::read(dir.join(file)) {
            fonts.font_data.insert(name.into(), egui::FontData::from_owned(bytes).into());
            for family in [egui::FontFamily::Proportional, egui::FontFamily::Monospace] {
                fonts.families.entry(family).or_default().push(name.into());
            }
        }
    }
    ctx.set_fonts(fonts);
}
struct Canvas { dc: HDC, font: HFONT, old_font: HGDIOBJ, bitmap: HBITMAP, old_bitmap: HGDIOBJ }
impl Drop for Canvas {
    fn drop(&mut self) { unsafe {
        if !self.old_bitmap.0.is_null() { SelectObject(self.dc, self.old_bitmap); }
        if !self.bitmap.0.is_null() { let _ = DeleteObject(self.bitmap.into()); }
        if !self.old_font.0.is_null() { SelectObject(self.dc, self.old_font); }
        if !self.font.0.is_null() { let _ = DeleteObject(self.font.into()); }
        let _ = DeleteDC(self.dc);
    }}
}
fn rasterize(text: &str, pixels: u32) -> Option<egui::ColorImage> { unsafe {
    let dc = CreateCompatibleDC(None);
    if dc.0.is_null() { return None; }
    let mut canvas = Canvas { dc, font: HFONT::default(), old_font: HGDIOBJ::default(), bitmap: HBITMAP::default(), old_bitmap: HGDIOBJ::default() };
    canvas.font = CreateFontW(-(pixels as i32), 0, 0, 0, 400, 0, 0, 0, DEFAULT_CHARSET,
        OUT_DEFAULT_PRECIS, CLIP_DEFAULT_PRECIS, ANTIALIASED_QUALITY, 0, w!("Segoe UI"));
    if canvas.font.0.is_null() { return None; }
    canvas.old_font = SelectObject(dc, canvas.font.into());
    let mut utf16: Vec<u16> = text.chars().take(2048).collect::<String>().encode_utf16().collect();
    let flags = DT_SINGLELINE | DT_NOPREFIX | if right_to_left(text) { DT_RTLREADING } else { DRAW_TEXT_FORMAT(0) };
    let mut bounds = RECT::default();
    if DrawTextW(dc, &mut utf16, &mut bounds, flags | DT_CALCRECT) == 0 { return None; }
    let width = (bounds.right + 4).clamp(1, 8192);
    let height = (bounds.bottom + 2).clamp(1, 256);
    let info = BITMAPINFO { bmiHeader: BITMAPINFOHEADER {
        biSize: std::mem::size_of::<BITMAPINFOHEADER>() as u32, biWidth: width, biHeight: -height,
        biPlanes: 1, biBitCount: 32, biCompression: BI_RGB.0, ..Default::default()
    }, ..Default::default() };
    let mut bits = std::ptr::null_mut();
    canvas.bitmap = CreateDIBSection(Some(dc), &info, DIB_RGB_COLORS, &mut bits, None, 0).ok()?;
    if bits.is_null() { return None; }
    canvas.old_bitmap = SelectObject(dc, canvas.bitmap.into());
    let len = width as usize * height as usize * 4;
    std::ptr::write_bytes(bits, 0, len);
    SetBkColor(dc, COLORREF(0)); SetTextColor(dc, COLORREF(0xffffff));
    let mut rect = RECT { left: 2, top: 0, right: width - 2, bottom: height };
    DrawTextW(dc, &mut utf16, &mut rect, flags);
    let _ = GdiFlush();
    let bgra = std::slice::from_raw_parts(bits as *const u8, len);
    let mut rgba = Vec::with_capacity(len);
    for pixel in bgra.chunks_exact(4) { rgba.extend_from_slice(&[255, 255, 255, pixel[0]]); }
    Some(egui::ColorImage::from_rgba_unmultiplied([width as usize, height as usize], &rgba))
}}
#[derive(Clone, Default)]
struct Cache { entries: VecDeque<(String, u32, egui::TextureHandle)>, pixels: usize }
fn texture(ctx: &egui::Context, text: &str, size: f32) -> Option<(egui::TextureHandle, Vec2)> {
    let density = ctx.pixels_per_point();
    let pixels = (size * density).round().clamp(8., 192.) as u32;
    let id = egui::Id::new("native-shaped-text");
    let cached = ctx.data_mut(|d| d.get_temp_mut_or_default::<Cache>(id).entries.iter()
        .find(|(s, p, _)| s == text && *p == pixels).map(|(_, _, t)| t.clone()));
    let handle = if let Some(handle) = cached { handle } else {
        let image = rasterize(text, pixels)?;
        let count = image.size[0] * image.size[1];
        let handle = ctx.load_texture("shaped-song-label", image, egui::TextureOptions::LINEAR);
        ctx.data_mut(|d| {
            let cache = d.get_temp_mut_or_default::<Cache>(id);
            while cache.entries.len() >= 128 || cache.pixels + count > 4 * 1024 * 1024 {
                if let Some((_, _, old)) = cache.entries.pop_front() { cache.pixels -= old.size()[0] * old.size()[1]; } else { break; }
            }
            cache.pixels += count;
            cache.entries.push_back((text.to_owned(), pixels, handle.clone()));
        });
        handle
    };
    let size = handle.size_vec2() / density;
    Some((handle, size))
}
pub fn size(p: &egui::Painter, text: &str, font: FontId) -> Vec2 {
    if needs_shaping(text) { if let Some((_, size)) = texture(p.ctx(), text, font.size) { return size; } }
    p.layout_no_wrap(text.to_owned(), font, Color32::WHITE).size()
}
pub fn paint(p: &egui::Painter, pos: Pos2, anchor: Align2, text: &str, font: FontId, color: Color32) -> Rect {
    if needs_shaping(text) {
        if let Some((texture, size)) = texture(p.ctx(), text, font.size) {
            let rect = anchor.anchor_size(pos, size);
            p.image(texture.id(), rect, Rect::from_min_max(Pos2::ZERO, egui::pos2(1., 1.)), color);
            return rect;
        }
    }
    p.text(pos, anchor, text, font, color)
}
pub fn selectable_label(ui: &mut egui::Ui, selected: bool, text: impl AsRef<str>) -> Response {
    control(ui, text.as_ref(), Some(selected), false, false)
}
pub fn button(ui: &mut egui::Ui, text: impl AsRef<str>) -> Response { control(ui, text.as_ref(), None, true, false) }
pub fn label(ui: &mut egui::Ui, text: impl AsRef<str>) -> Response { control(ui, text.as_ref(), None, false, false) }
pub fn selectable_row(ui: &mut egui::Ui, selected: bool, text: &str) -> Response { control(ui, text, Some(selected), false, true) }
fn control(ui: &mut egui::Ui, text: &str, selected: Option<bool>, button: bool, full_width: bool) -> Response {
    if !needs_shaping(text) && !full_width {
        return if let Some(selected) = selected { ui.selectable_label(selected, text) } else if button { ui.button(text) } else { ui.label(text) };
    }
    let font = egui::TextStyle::Body.resolve(ui.style());
    let size = size(ui.painter(), text, font.clone());
    let padding = if selected.is_some() || button { ui.spacing().button_padding } else { Vec2::ZERO };
    let desired = if full_width { Vec2::new(ui.available_width(), size.y + 2. * padding.y) } else { size + 2. * padding };
    let (rect, response) = ui.allocate_exact_size(Vec2::new(desired.x.min(ui.available_width()).max(1.), desired.y.max(ui.spacing().interact_size.y)), if selected.is_some() || button { Sense::click() } else { Sense::hover() });
    response.widget_info(|| egui::WidgetInfo::labeled(if button { egui::WidgetType::Button } else if selected.is_some() { egui::WidgetType::SelectableLabel } else { egui::WidgetType::Label }, ui.is_enabled(), text));
    let visuals = ui.style().interact_selectable(&response, selected.unwrap_or(false));
    if button || selected == Some(true) || response.hovered() && selected.is_some() {
        ui.painter().rect(rect, visuals.corner_radius, visuals.weak_bg_fill, visuals.bg_stroke, egui::StrokeKind::Inside);
    }
    let rtl = right_to_left(text);
    let pos = egui::pos2(if rtl { rect.right() - padding.x } else { rect.left() + padding.x }, rect.center().y);
    paint(&ui.painter().with_clip_rect(rect.intersect(ui.clip_rect())), pos,
        if rtl { Align2::RIGHT_CENTER } else { Align2::LEFT_CENTER }, text, font, visuals.text_color());
    response
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn dialog_initial_focus_does_not_trap_tab_navigation() {
        let ctx=egui::Context::default();let mut query=String::new();let mut pending=true;
        let edit=egui::Id::new("focus-regression");let next=egui::Id::new("next-control");
        for frame in 0..3 {
            let _=ctx.run(egui::RawInput::default(),|ctx|{
                egui::CentralPanel::default().show(ctx,|ui|{
                    let r=ui.add(egui::TextEdit::singleline(&mut query).id(edit));
                    focus_once(&r,&mut pending);
                    let r=ui.interact(egui::Rect::from_min_size(egui::pos2(20.,100.),egui::vec2(100.,30.)),next,egui::Sense::click());
                    if frame==1 { r.request_focus(); }
                });
            });
        }
        assert_eq!(ctx.memory(|m|m.focused()),Some(next));
    }
    #[test]
    fn unicode_direction_and_native_shaping() {
        assert!(!needs_shaping("Amr Diab Mix 2025"));
        assert!(right_to_left("1. عمرو دياب - تملي معاك 2025"));
        assert!(!right_to_left("Amr Diab Mix 2025 - عمرو دياب"));
        for text in ["عمرو دياب", "تَمَلِّي مَعَاك", "Amr Diab Mix 2025 - عمرو دياب", "١٢٣ - نور العين (Live 2025)", "أغنية & أغنية"] {
            let image = rasterize(text, 24).expect("Windows text rasterizer");
            assert!(image.size[0] > 10 && image.size[1] >= 24);
            assert!(image.pixels.iter().any(|p| p.a() > 0), "blank Arabic label: {text}");
            assert!(image.pixels.iter().any(|p| p.a() == 0));
        }
        assert!(rasterize("سلام", 24).unwrap().size[0] < rasterize("س ل ا م", 24).unwrap().size[0], "Arabic must join");
        let ctx = egui::Context::default();
        let first = texture(&ctx, "عمرو دياب", 18.).unwrap().0;
        assert_eq!(first.id(), texture(&ctx, "عمرو دياب", 18.).unwrap().0.id());
    }
}
