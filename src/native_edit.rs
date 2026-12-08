//! Native Unicode editing for Arabic and mixed-script fields in secondary views.
//! Windows handles shaping, bidi carets, selection, clipboard and input methods.
//! Apply changes only the draft; this module never writes tags or settings.
use eframe::egui::{self, Id, Response};
use std::{cell::RefCell, collections::HashMap, sync::mpsc};
use windows::{core::{w, PCWSTR, BOOL}, Win32::{Foundation::*, Graphics::Gdi::*, UI::WindowsAndMessaging::*}};
type EditResult = Result<Option<String>, String>;
thread_local! { static JOBS: RefCell<HashMap<Id, mpsc::Receiver<EditResult>>> = RefCell::new(HashMap::new()); }

pub fn singleline(ui: &mut egui::Ui, key: impl std::hash::Hash, label: &str, value: &mut String, width: f32) -> Response {
    let id = ui.make_persistent_id(key);
    let mut changed = false;
    let mut finished = false;
    let mut error = None;
    let pending = JOBS.with(|jobs| {
        let mut jobs = jobs.borrow_mut();
        if let Some(result) = jobs.get(&id).and_then(|rx| rx.try_recv().ok()) {
            jobs.remove(&id);
            finished = true;
            match result { Ok(Some(text)) => { changed = *value != text; *value = text; }, Ok(None) => {}, Err(e) => error = Some(e) }
        }
        jobs.contains_key(&id)
    });
    let native = crate::i18n::arabic() || crate::text::needs_shaping(value);
    let background=ui.painter().add(egui::Shape::Noop);
    let mut response = if native {
        let text = if value.is_empty() { crate::i18n::t("Edit text…") } else { value.clone() };
        ui.push_id(id, |ui| {
            ui.allocate_ui_with_layout(egui::vec2(width, 24.), egui::Layout::left_to_right(egui::Align::Center), |ui| {
                crate::text::selectable_row(ui, false, &text)
            }).inner
        }).inner.on_hover_text(crate::i18n::t("Edit text…"))
    } else {
        ui.add(egui::TextEdit::singleline(value).id(id).desired_width(width))
    };
    if native {
        ui.painter().set(background,egui::Shape::rect_filled(response.rect,2.,ui.visuals().extreme_bg_color));
        let color=if response.has_focus(){ui.visuals().selection.stroke.color}else{ui.visuals().widgets.inactive.bg_stroke.color};
        ui.painter().rect_stroke(response.rect,2.,egui::Stroke::new(if response.has_focus(){2_f32}else{1_f32},color),egui::StrokeKind::Inside);
    }
    let typed_arabic = !native && response.changed() && crate::text::needs_shaping(value);
    if !pending && ui.is_enabled() && (native && response.clicked() || typed_arabic) {
        response.surrender_focus();
        let (tx, rx) = mpsc::channel();
        JOBS.with(|jobs| { jobs.borrow_mut().insert(id, rx); });
        let original = value.clone();
        let caption = crate::i18n::plain(label);
        let apply = crate::i18n::plain("Apply");
        let cancel = crate::i18n::plain("Cancel");
        let owner = crate::taskbar::main_window().map(|h| h.0 as usize);
        let ctx = ui.ctx().clone();
        std::thread::spawn(move || {
            let result = unsafe { dialog(owner, &caption, &original, &apply, &cancel, None) };
            let _ = tx.send(result);
            ctx.request_repaint();
        });
    }
    response.widget_info(|| egui::WidgetInfo::labeled(egui::WidgetType::TextEdit, ui.is_enabled(), crate::i18n::plain(label)));
    if finished { response.request_focus(); }
    if changed { response.mark_changed(); }
    if let Some(error) = error { crate::text::label(ui, error); }
    response
}
fn wide(s: &str) -> Vec<u16> { s.encode_utf16().chain(Some(0)).collect() }
unsafe fn contents(edit: HWND) -> String {
    let mut text = vec![0; GetWindowTextLengthW(edit) as usize + 1];
    let count = GetWindowTextW(edit, &mut text);
    String::from_utf16_lossy(&text[..count as usize])
}
struct State { edit: HWND, result: Option<String> }
unsafe extern "system" fn procedure(hwnd: HWND, msg: u32, wp: WPARAM, lp: LPARAM) -> LRESULT {
    match msg {
        WM_COMMAND if wp.0 & 0xffff == 1 || wp.0 & 0xffff == 2 => {
            let state = GetWindowLongPtrW(hwnd, GWLP_USERDATA) as *mut State;
            if !state.is_null() && wp.0 & 0xffff == 1 { (*state).result = Some(contents((*state).edit)); }
            let _ = DestroyWindow(hwnd); LRESULT(0)
        }
        WM_DESTROY => { PostQuitMessage(0); LRESULT(0) }
        _ => DefWindowProcW(hwnd, msg, wp, lp),
    }
}
unsafe fn dialog(owner: Option<usize>, label: &str, original: &str, apply: &str, cancel: &str, probe: Option<(&std::path::Path, bool)>) -> EditResult {
    let class = w!("WinampCraftUnicodeEditor");
    let wc = WNDCLASSW { lpfnWndProc: Some(procedure), lpszClassName: class,
        hbrBackground: HBRUSH((COLOR_BTNFACE.0 + 1) as usize as *mut _), ..Default::default() };
    RegisterClassW(&wc);
    let owner = owner.map(|h| HWND(h as *mut _));
    #[link(name="user32")]unsafe extern "system"{fn GetDpiForWindow(hwnd:HWND)->u32;fn GetDpiForSystem()->u32;}
    let density=owner.map(|h|GetDpiForWindow(h)).unwrap_or_else(||GetDpiForSystem()).max(96)as f32/96.;
    let px=|v:i32|(v as f32*density).round()as i32;
    let title = wide(&format!("Winamp Craft — {label}"));
    let mut bounds = RECT { left: 100, top: 100, right: 740, bottom: 280 };
    if let Some(owner) = owner { let _ = GetWindowRect(owner, &mut bounds); }
    let hwnd = CreateWindowExW(WS_EX_DLGMODALFRAME, class, PCWSTR(title.as_ptr()),
        WS_CAPTION | WS_SYSMENU, bounds.left + px(24), bounds.top + px(60), px(640), px(180), owner, None, None, None).map_err(|e|e.to_string())?;
    struct Guard(HWND, Option<HWND>, HFONT);
    impl Drop for Guard { fn drop(&mut self) { unsafe {
        if IsWindow(Some(self.0)).as_bool() { let _ = DestroyWindow(self.0); }
        if let Some(owner) = self.1 { enable(owner, true); let _ = SetForegroundWindow(owner); }
        if !self.2.0.is_null(){let _=DeleteObject(self.2.into());}
    } } }
    let font=CreateFontW(-px(16),0,0,0,400,0,0,0,DEFAULT_CHARSET,OUT_DEFAULT_PRECIS,CLIP_DEFAULT_PRECIS,ANTIALIASED_QUALITY,0,w!("Segoe UI"));
    let _guard = Guard(hwnd, owner, font);
    let caption = wide(label);
    let label_hwnd = CreateWindowExW(WINDOW_EX_STYLE(0), w!("STATIC"), PCWSTR(caption.as_ptr()), WS_CHILD | WS_VISIBLE,
        px(16), px(12), px(600), px(24), Some(hwnd), Some(HMENU(10usize as _)), None, None).map_err(|e|e.to_string())?;
    let initial = wide(original);
    let edit = CreateWindowExW(WS_EX_CLIENTEDGE, w!("EDIT"), PCWSTR(initial.as_ptr()),
        WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(ES_AUTOHSCROLL as u32),
        px(16), px(40), px(600), px(30), Some(hwnd), Some(HMENU(11usize as _)), None, None).map_err(|e|e.to_string())?;
    let mut controls = vec![label_hwnd, edit];
    for (id, caption, x) in [(1, apply, 400), (2, cancel, 512)] {
        let caption = wide(caption);
        controls.push(CreateWindowExW(WINDOW_EX_STYLE(0), w!("BUTTON"), PCWSTR(caption.as_ptr()), WS_CHILD | WS_VISIBLE | WS_TABSTOP | WINDOW_STYLE(if id == 1 { 1 } else { 0 }),
            px(x), px(90), px(104), px(30), Some(hwnd), Some(HMENU(id as usize as _)), None, None).map_err(|e|e.to_string())?);
    }
    let font = if font.0.is_null(){GetStockObject(DEFAULT_GUI_FONT)}else{font.into()};
    for control in controls { SendMessageW(control, WM_SETFONT, Some(WPARAM(font.0 as usize)), Some(LPARAM(1))); }
    SendMessageW(edit, 0x00c5, Some(WPARAM(32767)), None); // EM_SETLIMITTEXT
    let mut state = Box::new(State { edit, result: None });
    SetWindowLongPtrW(hwnd, GWLP_USERDATA, &mut *state as *mut State as isize);
    if let Some(owner) = owner { enable(owner, false); }
    if probe.is_none() {
        let _ = ShowWindow(hwnd, SW_SHOW);
        let _ = SetForegroundWindow(hwnd);
        focus_raw(edit);
    } else {
        let _ = ShowWindow(hwnd, SW_SHOWNOACTIVATE);
        let _ = SetWindowPos(hwnd, Some(HWND_BOTTOM), 0, 0, 0, 0, SWP_NOMOVE | SWP_NOSIZE | SWP_NOACTIVATE);
    }
    SendMessageW(edit, 0x00b1, Some(WPARAM(0)), Some(LPARAM(-1))); // EM_SETSEL
    if let Some((path, apply)) = probe {
        SendMessageW(edit, 0x00b1, Some(WPARAM(0)), Some(LPARAM(4)));
        let replacement = wide("سلام");
        SendMessageW(edit, 0x00c2, Some(WPARAM(1)), Some(LPARAM(replacement.as_ptr() as isize)));
        assert_eq!(contents(edit), "سلام معاك — Live 2026 ١٢٣");
        capture(hwnd, path)?;
        SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(if apply {1}else{2})), None);
    }
    let mut msg = MSG::default();
    loop {
        let result = GetMessageW(&mut msg, None, 0, 0).0;
        if result == -1 { return Err("Windows text editor stopped unexpectedly.".into()); }
        if result == 0 { break; }
        if msg.message == WM_KEYDOWN && (msg.wParam.0 == 13 || msg.wParam.0 == 27) {
            let cancel = GetDlgItem(Some(hwnd), 2).unwrap_or_default();
            let id = if msg.wParam.0 == 27 || msg.hwnd == cancel { 2 } else { 1 };
            SendMessageW(hwnd, WM_COMMAND, Some(WPARAM(id)), None);
        } else if !IsDialogMessageW(hwnd, &msg).as_bool() {
            let _ = TranslateMessage(&msg); DispatchMessageW(&msg);
        }
    }
    Ok(state.result.take())
}
#[link(name = "user32")]
unsafe extern "system" {
    #[link_name = "EnableWindow"] fn enable_raw(hwnd: HWND, enabled: BOOL) -> BOOL;
    #[link_name = "SetFocus"] fn focus_raw(hwnd: HWND) -> HWND;
}
unsafe fn enable(hwnd: HWND, enabled: bool) { let _ = enable_raw(hwnd, BOOL(enabled as i32)); }

/// Repeatable native-dialog check. Never reads settings, saves tags, or takes focus.
pub fn check(path:&std::path::Path) {
    let original="تملي معاك — Live 2026 ١٢٣";
    let result=unsafe{dialog(None,"Search library / بحث المكتبة",original,"Apply / تطبيق","Cancel / إلغاء",Some((path,true)))}.unwrap();
    assert_eq!(result.as_deref(),Some("سلام معاك — Live 2026 ١٢٣"));
    let cancel=path.with_file_name("native-cancel.png");
    let result=unsafe{dialog(None,"Title / العنوان",original,"Apply / تطبيق","Cancel / إلغاء",Some((&cancel,false)))}.unwrap();
    assert_eq!(result,None);
    std::fs::write(path.with_extension("txt"),"PASS: native Unicode selection/replacement, Apply and Cancel; mixed logical Unicode preserved. PNG captured without focus. Physical keyboard, paste, IME and Narrator remain manual.").unwrap();
}
unsafe fn capture(hwnd:HWND,path:&std::path::Path)->Result<(),String>{
    let mut r=RECT::default();GetWindowRect(hwnd,&mut r).map_err(|e|e.to_string())?;
    let (width,height)=(r.right-r.left,r.bottom-r.top);
    let dc=CreateCompatibleDC(None);
    struct Surface(HDC,HBITMAP,HGDIOBJ);
    impl Drop for Surface{fn drop(&mut self){unsafe{SelectObject(self.0,self.2);let _=DeleteObject(self.1.into());let _=DeleteDC(self.0);}}}
    let info=BITMAPINFO{bmiHeader:BITMAPINFOHEADER{biSize:std::mem::size_of::<BITMAPINFOHEADER>()as u32,biWidth:width,biHeight:-height,biPlanes:1,biBitCount:32,biCompression:BI_RGB.0,..Default::default()},..Default::default()};
    let mut bits=std::ptr::null_mut();
    let bitmap=CreateDIBSection(Some(dc),&info,DIB_RGB_COLORS,&mut bits,None,0).map_err(|e|e.to_string())?;
    let _surface=Surface(dc,bitmap,SelectObject(dc,bitmap.into()));
    #[link(name="user32")]unsafe extern "system"{fn PrintWindow(hwnd:HWND,dc:HDC,flags:u32)->BOOL;}
    if !PrintWindow(hwnd,dc,0).as_bool(){return Err("Native text screenshot unavailable".into());}
    let _=GdiFlush();
    let bytes=std::slice::from_raw_parts(bits as *const u8,width as usize*height as usize*4);
    let mut rgba=Vec::with_capacity(bytes.len());for p in bytes.chunks_exact(4){rgba.extend([p[2],p[1],p[0],255]);}
    if let Some(parent)=path.parent(){std::fs::create_dir_all(parent).map_err(|e|e.to_string())?;}
    image::save_buffer(path,&rgba,width as u32,height as u32,image::ColorType::Rgba8).map_err(|e|e.to_string())
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn native_edit_preserves_logical_unicode_and_selection() { unsafe {
        let initial = "تملي معاك — Live 2026 ١٢٣";
        let value = wide(initial);
        let edit = CreateWindowExW(WINDOW_EX_STYLE(0), w!("EDIT"), PCWSTR(value.as_ptr()), WINDOW_STYLE(ES_AUTOHSCROLL as u32),
            0, 0, 600, 30, None, None, None, None).unwrap();
        assert_eq!(contents(edit), initial);
        SendMessageW(edit, 0x00b1, Some(WPARAM(0)), Some(LPARAM(4)));
        let replacement = wide("سلام");
        SendMessageW(edit, 0x00c2, Some(WPARAM(1)), Some(LPARAM(replacement.as_ptr() as isize)));
        assert_eq!(contents(edit), "سلام معاك — Live 2026 ١٢٣");
        SendMessageW(edit, 0x00b1, Some(WPARAM(0)), Some(LPARAM(5)));
        let empty = wide("");
        SendMessageW(edit, 0x00c2, Some(WPARAM(1)), Some(LPARAM(empty.as_ptr() as isize)));
        assert_eq!(contents(edit), "معاك — Live 2026 ١٢٣");
        let _ = DestroyWindow(edit);
    } }
}
