//! Mini player, sleep timer, lyrics window, tag editor, backup/restore, the player menu and the
//! Windows glue (files opened from File Explorer, taskbar and media-flyout details).
use super::*;
use crate::i18n::{self, t, tf};
use std::sync::mpsc;

pub const MINI_HEIGHT: f32 = 44.;

pub struct TagEditor {
    pub path: PathBuf,
    loading: Option<mpsc::Receiver<Result<tags::Current, String>>>,
    original: Option<tags::Current>,
    fields: tags::Fields,
    track_text: String,
    cover: tags::CoverEdit,
    current_texture: Option<egui::TextureHandle>,
    new_texture: Option<egui::TextureHandle>,
    previewed: Option<(tags::Fields, tags::CoverEdit)>,
    saving: Option<mpsc::Receiver<Result<(), String>>>,
    resume: Option<(f32, bool)>,
    message: String,
}

/// Pending restore: the backup, what it holds, and the person's two choices.
pub struct Restore { pub backup: serde_json::Value, pub summary: backup::Summary, pub replace: bool, pub preferences: bool }

fn texture(ctx: &egui::Context, name: &str, data: &[u8]) -> Option<egui::TextureHandle> {
    tags::preview(data, 192).map(|(size, rgba)| ctx.load_texture(name, egui::ColorImage::from_rgba_unmultiplied(size, &rgba), egui::TextureOptions::LINEAR))
}
fn menu_item(ui: &mut egui::Ui, label: &str, shortcut: &str) -> bool {
    let text = if shortcut.is_empty() { t(label) } else { i18n::visual(&format!("{}    {shortcut}", i18n::plain(label))) };
    ui.add(egui::Button::new(text).frame(false)).clicked()
}

/// Where earlier copies of the settings are kept.
pub fn settings_backups() -> PathBuf { settings_path().parent().map(Path::to_path_buf).unwrap_or_default().join("backups") }

/// Keep a dated copy of the saved settings each time the player starts (the newest 10).
pub fn keep_settings_copy() {
    let source = settings_path();
    let Ok(mut bytes) = std::fs::read(&source) else { return };
    // Snapshot the separate index so Restore earlier settings can restore the whole collection.
    if let Ok(mut value)=serde_json::from_slice::<serde_json::Value>(&bytes){
        if value.get("library").is_none(){
            if let Ok(entries)=crate::collection::load(&crate::collection::index_path(&source)){
                value["library"]=serde_json::to_value(entries).unwrap_or_default();
                if let Ok(snapshot)=serde_json::to_vec_pretty(&value){bytes=snapshot;}
            }
        }
    }
    let dir = settings_backups();
    if std::fs::create_dir_all(&dir).is_err() { return; }
    let now = unsafe { windows::Win32::System::SystemInformation::GetLocalTime() };
    let name = format!("settings {:04}-{:02}-{:02} {:02}.{:02}.{:02}.json", now.wYear, now.wMonth, now.wDay, now.wHour, now.wMinute, now.wSecond);
    let newest = std::fs::read_dir(&dir).ok().into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.extension().is_some_and(|e| e == "json")).max();
    // Nothing new to keep when the last copy is identical.
    if newest.as_ref().and_then(|p| std::fs::read(p).ok()).as_deref() == Some(&bytes[..]) { return; }
    let _ = std::fs::write(dir.join(name), &bytes);
    let mut copies: Vec<PathBuf> = std::fs::read_dir(&dir).ok().into_iter().flatten().flatten().map(|e| e.path()).filter(|p| p.file_name().is_some_and(|n| n.to_string_lossy().starts_with("settings "))).collect();
    copies.sort();
    while copies.len() > 10 { let _ = std::fs::remove_file(copies.remove(0)); }
}

impl Player {
    /// Go back to an earlier copy of the settings kept at start-up.
    pub(crate) fn restore_earlier_settings(&mut self, ctx: &egui::Context) {
        let dir = settings_backups();
        let _ = std::fs::create_dir_all(&dir);
        if self.scan.is_some(){self.tell("Wait for the library scan to finish before restoring settings.");return;}
        let Some(path) = rfd::FileDialog::new().set_title(t("Restore earlier settings")).set_directory(&dir).add_filter(t("Winamp Craft settings"), &["json"]).pick_file() else { return };
        match std::fs::read(&path).ok().and_then(|b| serde_json::from_slice::<Settings>(&b).ok()) {
            Some(settings) => {
                keep_settings_copy();
                self.audio.send(Command::Unload); self.loaded = false; self.current = None; self.selected = Some(0); self.scroll = 0;
                self.settings = settings;
                self.reset_collection();
                self.apply_settings(ctx);
                self.save_settings();
                self.tell("EARLIER SETTINGS RESTORED");
            }
            None => self.tell("This file isn't a Winamp Craft settings file. Nothing was changed."),
        }
    }
    // --------------------------------------------------------------------------------------------
    // Windows integration

    /// Files handed over by File Explorer ("Open with Winamp Craft"). Several files opened at once
    /// arrive one by one: the first replaces the playlist, the rest within a few seconds join it.
    pub(crate) fn open_forwarded(&mut self, paths: Vec<PathBuf>, ctx: &egui::Context) {
        let append = self.opened_at.is_some_and(|at| at.elapsed() < Duration::from_secs(3));
        self.opened_at = Some(Instant::now());
        self.import_files(paths, !append);
        self.restore(ctx);
    }
    /// Title, artist and cover of what is playing, for Windows' media flyout and the taskbar.
    pub(crate) fn now_playing(&self) -> (String, String, Option<PathBuf>) {
        let Some(track) = self.current.and_then(|i| self.settings.tracks.get(i)) else { return ("Winamp Craft".into(), String::new(), None) };
        let entry = track.path.as_ref().and_then(|p| self.settings.library.iter().find(|e| &e.path == p));
        let title = entry.map(|e| e.title.clone()).filter(|t| !t.is_empty()).unwrap_or_else(|| track.title.clone());
        (title, entry.map(|e| e.artist.clone()).unwrap_or_default(), entry.and_then(|e| e.artwork.clone()))
    }
    pub(crate) fn window_level(&self, ctx: &egui::Context) {
        let top = self.on_top || (self.settings.mini && self.settings.mini_on_top);
        ctx.send_viewport_cmd(ViewportCommand::WindowLevel(if top { WindowLevel::AlwaysOnTop } else if self.screenshot.is_some() { WindowLevel::AlwaysOnBottom } else { WindowLevel::Normal }));
    }
    pub(crate) fn set_mini(&mut self, mini: bool, ctx: &egui::Context) {
        self.settings.mini = mini;
        self.window_level(ctx);
        self.tell(if mini { "MINI PLAYER - CTRL+M FOR THE FULL PLAYER" } else { "FULL PLAYER" });
    }

    // --------------------------------------------------------------------------------------------
    // Mini player

    pub(crate) fn mini_panel(&mut self, ui: &mut egui::Ui, s: &Skin, state: &State, ctx: &egui::Context) {
        s.frame(0., MINI_HEIGHT);
        s.logo(4., 3., 9.);
        s.bevel(15., 2., 222., 12., true);
        s.fill(16., 3., 220., 10., INK);
        let title = if state.loading && !state.status.is_empty() { state.status.clone() } else { self.now_playing().0 };
        let clip = Skin { p: s.p.with_clip_rect(s.rect(17., 3., 218., 10.)), origin: s.origin, scale: s.scale, theme: s.theme };
        let font = egui::FontId::monospace(8.5 * s.scale);
        let excess = (text::size(&s.p, &title, font.clone()).x / s.scale - 214.).max(0.);
        let offset = if excess > 0. { let t = ctx.input(|i| i.time) as f32; (t * 12. % (excess + 80.) - 35.).clamp(0., excess) } else { 0. };
        let rtl = text::right_to_left(&title);
        text::paint(&clip.p, s.pos(if rtl { 235. + offset } else { 18. - offset }, 8.), if rtl { egui::Align2::RIGHT_CENTER } else { egui::Align2::LEFT_CENTER }, &title, font, s.theme.accent);
        let drag = ui.interact(s.rect(15., 2., 222., 12.), Id::new("mini-drag"), Sense::click_and_drag()).on_hover_text(t("Drag to move · double-click for the full player"));
        if drag.drag_started() { ctx.send_viewport_cmd(ViewportCommand::StartDrag); }
        if drag.double_clicked() { self.set_mini(false, ctx); }
        if s.window_button(ui, "mini-full", 243., 3., Icon::Full, &t("Full player · Ctrl+M")).clicked() { self.set_mini(false, ctx); }
        if s.window_button(ui, "mini-minimize", 253., 3., Icon::Minimize, &t("Minimize")).clicked() { ctx.send_viewport_cmd(ViewportCommand::Minimized(true)); }
        if s.window_button(ui, "mini-close", 263., 3., Icon::Close, &t("Close to notification area (tray)")).clicked() { self.request_close(ctx); }

        let duration = if state.duration > 0. { state.duration } else { self.current.and_then(|i| self.settings.tracks.get(i)).map(|t| t.duration).unwrap_or(0.) };
        let mut seek = state.position;
        s.hslider(ui, "mini-seek", 4., 17., 192., &mut seek, 0., duration.max(0.01), Color32::from_rgb(82, 83, 93), &t("Seek through the current track · Left / Right"));
        if self.loaded && (seek - state.position).abs() > 0.005 { self.audio.send(Command::Seek(seek)); }
        s.fill(199., 16., 72., 12., INK);
        s.text(201., 18., &format!("{}/{}", time(state.position), if duration > 0. { time(duration) } else { "--:--".into() }), GREEN, 0.75);
        if self.sleep.active() { s.text(262., 18., "z", GOLD, 0.75); }

        let tips = ["Previous track · Z", "Play · X", "Pause / resume · C or Space", "Stop · V", "Next track · B"];
        for (j, kind) in [Icon::Previous, Icon::Play, Icon::Pause, Icon::Stop, Icon::Next].into_iter().enumerate() {
            if s.compact_transport(ui, &format!("mini-transport{j}"), 4. + j as f32 * 16., 29., kind, &t(tips[j])).clicked() {
                match j { 0 => self.next(-1, false), 1 => self.play_selected(), 2 => if self.loaded { self.audio.send(Command::Pause); } else { self.play_selected(); }, 3 => self.audio.send(Command::Stop), _ => self.next(1, false) }
            }
        }
        let mut volume = self.settings.volume;
        let tip = tf("Volume: {}% · mouse wheel / Up / Down", &[&((volume * 100.) as i32)]);
        s.hslider(ui, "mini-volume", 87., 30., 64., &mut volume, 0., 1., Color32::from_rgb(39, 177, 48), &tip);
        if (volume - self.settings.volume).abs() > 0.0001 { self.settings.volume = volume; }
        if s.button(ui, "mini-top", 155., 30., 26., 11., "TOP", self.settings.mini_on_top, &t("Keep the mini player above other windows")).clicked() { self.settings.mini_on_top = !self.settings.mini_on_top; self.window_level(ctx); }
        if s.button(ui, "mini-lyrics", 184., 30., 26., 11., "LYR", self.lyrics_open, &t("Lyrics")).clicked() { self.lyrics_open = !self.lyrics_open; }
        if s.button(ui, "mini-sleep", 213., 30., 26., 11., "SLP", self.sleep.active(), &t("Sleep timer")).clicked() { self.sleep_open = !self.sleep_open; }
        if s.button(ui, "mini-menu", 242., 30., 27., 11., "MENU", self.menu, &t("Player menu · right-click anywhere")).clicked() { self.menu = !self.menu; }
    }

    // --------------------------------------------------------------------------------------------
    // Sleep timer

    pub(crate) fn sleep_step(&mut self, state: &State) -> bool {
        let duration = if state.duration > 0. { state.duration } else { 0. };
        match self.sleep.tick(Instant::now(), state.position, duration, state.finished && self.loaded) {
            sleep::Step::Idle => { self.sleep_factor = 1.; false }
            sleep::Step::Volume(v) => { self.sleep_factor = v; false }
            sleep::Step::Stop => {
                self.audio.send(Command::Stop);
                self.sleep_factor = 1.;
                self.tell("SLEEP TIMER: PLAYBACK STOPPED");
                true
            }
        }
    }
    pub(crate) fn sleep_dialog(&mut self, ctx: &egui::Context) {
        if !self.sleep_open { return; }
        let mut open = true;
        let state = self.audio.state();
        egui::Window::new(t("Sleep timer")).id(Id::new("sleep-timer")).open(&mut open).resizable(false).default_width(330.).show(ctx, |ui| i18n::body(ui, |ui| {
            let duration = if state.duration > 0. { state.duration } else { 0. };
            match self.sleep.mode {
                sleep::Mode::Off => { ui.label(t("The sleep timer is off.")); }
                sleep::Mode::After(_) => { ui.strong(tf("Playback stops in {}", &[&time(self.sleep.remaining(Instant::now(), 0., 0.).unwrap_or(0.))])); }
                sleep::Mode::EndOfTrack => { ui.strong(match self.sleep.remaining(Instant::now(), state.position, duration) { Some(left) => tf("Playback stops when this track ends ({} left)", &[&time(left)]), None => t("Playback stops when this track ends") }); }
            }
            if self.sleep.active() && ui.button(t("Cancel the timer")).clicked() { self.sleep.cancel(); self.sleep_factor = 1.; self.tell("SLEEP TIMER OFF"); }
            ui.separator();
            ui.label(t("Stop after"));
            i18n::row(ui, |ui| { for m in [15., 30., 45., 60., 90.] { if ui.selectable_label(self.sleep.minutes == m, tf("{} min", &[&m])).clicked() { self.sleep.minutes = m; } } });
            ui.add(egui::Slider::new(&mut self.sleep.minutes, 1. ..=180.).step_by(1.).text(t("minutes")));
            if ui.button(tf("Start: stop in {} minutes", &[&(self.sleep.minutes as u32)])).clicked() {
                self.sleep.start_minutes(Instant::now());
                self.tell(tf("SLEEP TIMER: {} MIN", &[&(self.sleep.minutes as u32)]));
            }
            if ui.add_enabled(self.loaded, egui::Button::new(t("Stop when the current track ends"))).clicked() { self.sleep.start_end_of_track(); self.tell("SLEEP TIMER: END OF TRACK"); }
            ui.separator();
            ui.checkbox(&mut self.sleep.fade, t("Fade out gently before stopping"));
            ui.add_enabled(self.sleep.fade, egui::Slider::new(&mut self.sleep.fade_secs, 5. ..=60.).step_by(1.).text(t("fade-out seconds")));
            ui.small(t("Your volume setting comes back for the next song."));
        }));
        self.sleep_open = open;
    }

    // --------------------------------------------------------------------------------------------
    // Lyrics

    pub(crate) fn lyrics_dialog(&mut self, ctx: &egui::Context) {
        if !self.lyrics_open { return; }
        let mut open = true;
        let position = self.audio.state().position;
        egui::Window::new(t("Lyrics")).id(Id::new("lyrics-window")).open(&mut open).default_width(380.).default_height(430.).show(ctx, |ui| i18n::body(ui, |ui| {
            let title = self.now_playing().0;
            text::label(ui, &title);
            if !self.lyrics.source.is_empty() { ui.small(t(self.lyrics.source)); }
            ui.small(i18n::message(if self.lyrics.message.is_empty() { "Open a local track for timed lyrics." } else { &self.lyrics.message }));
            i18n::row(ui, |ui| {
                if ui.add_enabled(self.karaoke.target.is_some(), egui::Button::new(t("Choose .lrc file…"))).clicked() {
                    if let Some(path) = rfd::FileDialog::new().add_filter(t("Timed lyrics"), &["lrc"]).pick_file() { self.lyrics.load(path); }
                }
                if ui.add_enabled(self.karaoke.target.is_some(), egui::Button::new(t("Reload"))).clicked() { self.lyrics.reload(); }
            });
            ui.separator();
            let current = self.lyrics.current(position);
            let scroll = current != self.lyrics.scrolled;
            egui::ScrollArea::vertical().id_salt("lyrics-lines").auto_shrink([false, false]).show(ui, |ui| {
                ui.set_min_width(ui.available_width());
                for (i, line) in self.lyrics.lines.iter().enumerate() {
                    let words = if line.text.trim().is_empty() { " " } else { line.text.as_str() };
                    let response = text::selectable_row(ui, current == Some(i), words);
                    if scroll && current == Some(i) { response.scroll_to_me(Some(egui::Align::Center)); }
                    if self.lyrics.synced && response.clicked() { self.audio.send(Command::Seek(line.time)); }
                }
            });
            self.lyrics.scrolled = current;
        }));
        self.lyrics_open = open;
    }

    // --------------------------------------------------------------------------------------------
    // Tag editor

    pub(crate) fn open_tag_editor(&mut self, path: PathBuf) {
        if path.to_string_lossy().contains("://") || tags::Kind::of(&path) == tags::Kind::Unsupported {
            self.tell("Editing tags in this file type isn't supported. Use MP3, FLAC, M4A or WMA.");
            return;
        }
        let (tx, rx) = mpsc::channel();
        let p = path.clone();
        std::thread::spawn(move || { let _ = tx.send(tags::read(&p)); });
        self.tag_editor = Some(TagEditor { path, loading: Some(rx), original: None, fields: Default::default(), track_text: String::new(), cover: tags::CoverEdit::Keep, current_texture: None, new_texture: None, previewed: None, saving: None, resume: None, message: String::new() });
    }
    fn edited(ed: &TagEditor) -> Option<(tags::Fields, tags::CoverEdit)> {
        let track = if ed.track_text.trim().is_empty() { 0 } else { ed.track_text.trim().parse::<u32>().ok()? };
        Some((tags::Fields { title: ed.fields.title.trim().to_owned(), artist: ed.fields.artist.trim().to_owned(), album: ed.fields.album.trim().to_owned(), track }, ed.cover.clone()))
    }
    pub(crate) fn tag_editor_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut ed) = self.tag_editor.take() else { return };
        if let Some(result) = ed.loading.as_ref().and_then(|rx| rx.try_recv().ok()) {
            ed.loading = None;
            match result {
                Ok(current) => {
                    ed.fields = current.fields.clone();
                    ed.track_text = if current.fields.track > 0 { current.fields.track.to_string() } else { String::new() };
                    ed.current_texture = current.cover.as_ref().and_then(|c| texture(ctx, "tag-cover-now", &c.data));
                    ed.original = Some(current);
                }
                Err(e) => ed.message = e,
            }
        }
        if let Some(result) = ed.saving.as_ref().and_then(|rx| rx.try_recv().ok()) {
            ed.saving = None;
            if let Some((position, playing)) = ed.resume.take() {
                self.audio.send(Command::Restore(Some(ed.path.clone()), 0, position, playing));
                self.loaded = true;
            }
            match result {
                Ok(()) => {
                    if let (Some(original), Some((fields, cover))) = (ed.original.as_mut(), ed.previewed.take()) {
                        original.fields = fields;
                        match cover { tags::CoverEdit::Replace(c) => { original.cover = Some(c); ed.current_texture = ed.new_texture.take(); } tags::CoverEdit::Remove => { original.cover = None; ed.current_texture = None; } tags::CoverEdit::Keep => {} }
                    }
                    ed.cover = tags::CoverEdit::Keep;
                    ed.message = "Saved. The library will show the new tags in a moment.".into();
                    self.pending_metadata.push(ed.path.clone());
                    for track in self.settings.tracks.iter_mut().filter(|t| t.path.as_ref() == Some(&ed.path)) { if !ed.fields.title.trim().is_empty() { track.title = ed.fields.title.trim().to_owned(); } }
                    self.tell("TAGS SAVED");
                }
                Err(e) => ed.message = e,
            }
        }
        let mut open = true;
        let mut save = false;
        egui::Window::new(t("Edit tags")).id(Id::new("tag-editor")).open(&mut open).default_width(440.).vscroll(true).max_height(600.).show(ctx, |ui| i18n::body(ui, |ui| {
            text::label(ui, ed.path.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default());
            if ed.loading.is_some() { i18n::row(ui, |ui| { ui.spinner(); ui.label(t("Reading tags…")); }); return; }
            let Some(original) = ed.original.clone() else { ui.label(i18n::message(&ed.message)); return; };
            let busy = ed.saving.is_some();
            ui.add_enabled_ui(!busy, |ui| {
                // Label then box; in Arabic the row runs right to left, label on the right.
                for (label, value, width) in [("Title", &mut ed.fields.title, 280.), ("Artist", &mut ed.fields.artist, 280.), ("Album", &mut ed.fields.album, 280.), ("Track number", &mut ed.track_text, 60.)] {
                    i18n::row(ui, |ui| { ui.add_sized([96., 20.], egui::Label::new(t(label))); native_edit::singleline(ui, label, label, value, width); });
                    // The native editor joins letters while editing; this line also previews the draft.
                    if text::needs_shaping(value) { i18n::row(ui, |ui| { ui.add_space(104.); text::label(ui, value.as_str()); }); }
                }
                ui.separator();
                ui.strong(t("Cover art"));
                if original.kind.cover_supported() {
                    i18n::tall_row(ui, 100., |ui| {
                        let shown = match &ed.cover { tags::CoverEdit::Replace(_) => ed.new_texture.as_ref(), tags::CoverEdit::Remove => None, tags::CoverEdit::Keep => ed.current_texture.as_ref() };
                        match shown { Some(tex) => { ui.image((tex.id(), Vec2::splat(96.))); } None => { ui.label(t("No cover")); } }
                        i18n::column(ui, |ui| {
                            if ui.button(t("Choose picture…")).clicked() {
                                if let Some(path) = rfd::FileDialog::new().add_filter(t("Pictures"), &["png", "jpg", "jpeg"]).pick_file() {
                                    match std::fs::read(&path) {
                                        Ok(data) if data.len() <= tags::MAX_COVER && tags::picture_mime(&data).is_some() => {
                                            ed.new_texture = texture(ctx, "tag-cover-new", &data);
                                            ed.cover = tags::CoverEdit::Replace(tags::Cover { mime: tags::picture_mime(&data).unwrap().into(), data });
                                        }
                                        Ok(_) => ed.message = "Choose a PNG or JPEG picture up to 10 MB.".into(),
                                        Err(e) => ed.message = format!("Cannot read the picture: {e}"),
                                    }
                                }
                            }
                            if ui.add_enabled(original.cover.is_some() || matches!(ed.cover, tags::CoverEdit::Replace(_)), egui::Button::new(t("Remove cover"))).clicked() { ed.cover = tags::CoverEdit::Remove; }
                            if ui.add_enabled(ed.cover != tags::CoverEdit::Keep, egui::Button::new(t("Keep the current cover"))).clicked() { ed.cover = tags::CoverEdit::Keep; }
                        });
                    });
                } else { ui.small(t("Windows can't save cover art in this file type. Only the text fields can be changed.")); }
            });
            ui.separator();
            let edited = Self::edited(&ed);
            if ui.add_enabled(!busy, egui::Button::new(t("Preview changes"))).clicked() {
                match &edited { Some(e) => { ed.previewed = Some(e.clone()); ed.message.clear(); } None => ed.message = "Track number must be a whole number.".into() }
            }
            if let Some((fields, cover)) = &ed.previewed {
                let mut changes = 0;
                // "Now → After saving", one changed field per row (arrows point the reading way).
                let arrow = if i18n::arabic() { "←" } else { "→" };
                let change = |ui: &mut egui::Ui, label: &str, before: &str, after: &str| {
                    i18n::row(ui, |ui| {
                        ui.add_sized([96., 20.], egui::Label::new(egui::RichText::new(t(label)).strong()));
                        text::label(ui, if before.is_empty() { "—" } else { before });
                        ui.label(arrow);
                        text::label(ui, if after.is_empty() { "—" } else { after });
                    });
                };
                i18n::row(ui, |ui| { ui.add_sized([96., 20.], egui::Label::new("")); ui.strong(t("Now")); ui.label(arrow); ui.strong(t("After saving")); });
                let track = |n: u32| if n > 0 { n.to_string() } else { "—".into() };
                for (label, before, after) in [("Title", original.fields.title.clone(), fields.title.clone()), ("Artist", original.fields.artist.clone(), fields.artist.clone()), ("Album", original.fields.album.clone(), fields.album.clone()), ("Track number", track(original.fields.track), track(fields.track))] {
                    if before != after { changes += 1; change(ui, label, &before, &after); }
                }
                match cover {
                    tags::CoverEdit::Keep => {}
                    tags::CoverEdit::Replace(c) => { changes += 1; change(ui, "Cover art", &if original.cover.is_some() { t("Current picture") } else { t("No cover") }, &tf("New picture ({} KB)", &[&(c.data.len() / 1024)])); }
                    tags::CoverEdit::Remove => { changes += 1; change(ui, "Cover art", &t("Current picture"), &t("Removed")); }
                }
                if changes == 0 { ui.label(t("Nothing has changed yet.")); }
                let ready = changes > 0 && !busy && edited.as_ref() == Some(&(fields.clone(), cover.clone()));
                if edited.as_ref() != Some(&(fields.clone(), cover.clone())) { ui.small(t("You changed something after the preview. Preview again before saving.")); }
                if ui.add_enabled(ready, egui::Button::new(t("Save to file"))).clicked() { save = true; }
            }
            if busy { i18n::row(ui, |ui| { ui.spinner(); ui.label(t("Saving…")); }); }
            if !ed.message.is_empty() { ui.label(i18n::message(&ed.message)); }
            ui.small(t("Only the tags change. The audio is copied unchanged and checked before the original file is replaced."));
        }));
        if save {
            if let Some((fields, cover)) = ed.previewed.clone() {
                let path = ed.path.clone();
                let playing_this = self.loaded && self.current.and_then(|i| self.settings.tracks.get(i)).and_then(|t| t.path.as_ref()) == Some(&path);
                if playing_this {
                    let state = self.audio.state();
                    ed.resume = Some((state.position, state.playing));
                    self.audio.send(Command::Unload);
                    self.loaded = false;
                }
                let (tx, rx) = mpsc::channel();
                std::thread::spawn(move || {
                    if playing_this { std::thread::sleep(Duration::from_millis(250)); }
                    let _ = tx.send(tags::write(&path, &fields, &cover));
                });
                ed.saving = Some(rx);
                ed.message.clear();
            }
        }
        if open || ed.saving.is_some() { self.tag_editor = Some(ed); }
    }

    // --------------------------------------------------------------------------------------------
    // Backup and restore

    pub(crate) fn sync_sleep_preferences(&mut self) {
        self.settings.sleep_fade = self.sleep.fade;
        self.settings.sleep_fade_secs = self.sleep.fade_secs;
        self.settings.sleep_minutes = self.sleep.minutes;
    }
    pub(crate) fn export_backup(&mut self) {
        let Some(path) = rfd::FileDialog::new().set_title(t("Back up settings and playlists")).add_filter(t("Winamp Craft backup"), &[backup::EXTENSION]).set_file_name(format!("Winamp Craft backup.{}", backup::EXTENSION)).save_file() else { return };
        self.sync_sleep_preferences();
        let result = serde_json::to_value(&self.settings).map_err(|e| e.to_string())
            .and_then(|v| serde_json::to_vec_pretty(&backup::export(&v, env!("CARGO_PKG_VERSION"))).map_err(|e| e.to_string()))
            .and_then(|bytes| std::fs::write(&path, bytes).map_err(|e| e.to_string()));
        match result { Ok(()) => self.tell("BACKUP SAVED"), Err(e) => self.tell(format!("Backup failed: {e}")) }
    }
    pub(crate) fn choose_restore(&mut self) {
        let Some(path) = rfd::FileDialog::new().set_title(t("Restore from backup")).add_filter(t("Winamp Craft backup"), &[backup::EXTENSION]).pick_file() else { return };
        match std::fs::read(&path).map_err(|e| format!("Cannot read the backup: {e}")).and_then(|b| backup::inspect(&b)) {
            Ok((backup, summary)) => self.restore = Some(Restore { backup, summary, replace: false, preferences: true }),
            Err(e) => self.tell(e),
        }
    }
    /// Push the saved settings into the audio engine and timers after they were replaced.
    pub(crate) fn apply_settings(&mut self, ctx: &egui::Context) {
        self.settings.theme = self.settings.theme.min(themes::THEMES.len() - 1);
        self.settings.scale = self.settings.scale.clamp(1., 3.);
        {
            let mut s = self.audio.shared.lock().unwrap();
            s.volume = self.settings.volume; s.balance = self.settings.balance; s.bands = self.settings.bands; s.preamp = self.settings.preamp; s.enabled = self.settings.eq_on;
        }
        self.audio.send(Command::Output(self.settings.output.clone()));
        self.sleep.fade = self.settings.sleep_fade;
        self.sleep.fade_secs = self.settings.sleep_fade_secs.clamp(1., 120.);
        self.sleep.minutes = self.settings.sleep_minutes.clamp(1., 600.);
        i18n::set(self.settings.language.unwrap_or_else(i18n::Language::system));
        self.window_level(ctx);
    }
    pub(crate) fn restore_dialog(&mut self, ctx: &egui::Context) {
        let Some(mut restore) = self.restore.take() else { return };
        let mut open = true;
        let mut apply = false;
        let mut cancel = false;
        egui::Window::new(t("Restore from backup")).id(Id::new("restore-backup")).open(&mut open).resizable(false).default_width(360.).show(ctx, |ui| i18n::body(ui, |ui| {
            let s = &restore.summary;
            if !s.app_version.is_empty() { ui.small(tf("Made by Winamp Craft {}", &[&s.app_version])); }
            for (label, n) in [("Saved playlists: {}", s.playlists), ("Songs in the play queue: {}", s.queue), ("Radio favorites: {}", s.favorites), ("Custom EQ presets: {}", s.custom_eq), ("Custom themes: {}", s.themes), ("Music folders: {}", s.folders), ("Preferences: {}", s.preferences)] {
                ui.label(tf(label, &[&n]));
            }
            ui.separator();
            ui.checkbox(&mut restore.replace, t("Replace my playlists, favorites, presets, themes and play queue"));
            ui.small(t(if restore.replace { "Your current collections are swapped for the backup's." } else { "Backup items are added; items with the same name take the backup's version." }));
            ui.checkbox(&mut restore.preferences, t("Also restore preferences (volume, EQ, theme, language…)"));
            ui.small(t("Songs keep their file locations. On a new PC, missing songs can be found again from the music library."));
            i18n::row(ui, |ui| {
                if ui.button(t("Restore")).clicked() { apply = true; }
                if ui.button(t("Cancel")).clicked() { cancel = true; }
            });
        }));
        if apply {
            if self.scan.is_some(){self.tell("Wait for the library scan to finish before restoring settings.");self.restore=Some(restore);return;}
            self.sync_sleep_preferences();
            let result = serde_json::to_value(&self.settings).map_err(|e| e.to_string()).and_then(|mut value| {
                backup::apply(&mut value, &restore.backup, restore.replace, restore.preferences);
                serde_json::from_value::<Settings>(value).map_err(|e| e.to_string())
            });
            match result {
                Ok(settings) => {
                    if restore.replace { self.audio.send(Command::Unload); self.loaded = false; self.current = None; self.selected = Some(0); self.scroll = 0; }
                    let library=std::mem::take(&mut self.settings.library);
                    self.settings = settings;self.settings.library=library;
                    self.reset_collection();
                    self.apply_settings(ctx);
                    self.save_settings();
                    self.tell("BACKUP RESTORED");
                }
                Err(_) => self.tell("The backup holds settings this version can't use. Nothing was changed."),
            }
            return;
        }
        if open && !cancel { self.restore = Some(restore); }
    }

    // --------------------------------------------------------------------------------------------
    // Player menu

    pub(crate) fn menu_window(&mut self, ctx: &egui::Context) {
        if !self.menu { return; }
        let mut open = true;
        let mut close = false;
        egui::Window::new(t("Winamp Craft")).id(Id::new("player-menu")).open(&mut open).vscroll(true).max_height(600.).resizable(false).collapsible(false).default_width(300.).show(ctx, |ui| i18n::body(ui, |ui| {
            if menu_item(ui, "Open music files…", "L") { self.open_files(); close = true; }
            if menu_item(ui, "Add a music folder…", "") { self.open_folder(); close = true; }
            if menu_item(ui, "Save playlist…", "Ctrl+S") { self.save_playlist(); close = true; }
            if menu_item(ui, "Music library…", "") { self.library_open = true; close = true; }
            if menu_item(ui, "Queue and saved playlists…", "") { self.queue_open = true; close = true; }
            ui.separator();
            if menu_item(ui, if self.settings.mini { "Full player" } else { "Mini player" }, "Ctrl+M") { let mini = !self.settings.mini; self.set_mini(mini, ctx); close = true; }
            if menu_item(ui, "Lyrics…", "") { self.lyrics_open = true; close = true; }
            if menu_item(ui, "Sleep timer…", "") { self.sleep_open = true; close = true; }
            let current_path = self.current.and_then(|i| self.settings.tracks.get(i)).and_then(|t| t.path.clone());
            ui.add_enabled_ui(current_path.is_some(), |ui| { if menu_item(ui, "Edit tags of the current song…", "") { if let Some(p) = current_path.clone() { self.open_tag_editor(p); } close = true; } });
            if menu_item(ui, "Karaoke vocal control…", "") { self.karaoke_open = true; close = true; }
            if menu_item(ui, "Visualizer…", "") { self.visualizer_open = true; close = true; }
            if menu_item(ui, "Internet radio…", "") { self.radio_open = true; close = true; }
            ui.separator();
            if menu_item(ui, "Listening quality and custom EQ…", "") { self.listening_open = true; close = true; }
            if menu_item(ui, "Equalizer presets (18)…", "") { self.presets = true; close = true; }
            if menu_item(ui, "Themes (10)…", "") { self.themes_open = true; close = true; }
            if menu_item(ui, "Theme editor…", "") { self.theme_draft = themes::Palette::from_theme(self.active_theme()); self.theme_editor = true; close = true; }
            ui.label(t("Audio output"));
            let previous = self.settings.output.clone();
            let default_name = audio::default_output().map(|d| d.1).filter(|n| !n.is_empty());
            let default_label = match &default_name { Some(name) => tf("Windows default ({})", &[name]), None => t("Windows default") };
            egui::ComboBox::from_id_salt("output").selected_text(if self.settings.output.is_empty() { default_label.clone() } else { self.settings.output.clone() }).show_ui(ui, |ui| {
                ui.selectable_value(&mut self.settings.output, String::new(), default_label);
                for name in audio::outputs() { ui.selectable_value(&mut self.settings.output, name.clone(), name); }
            });
            ui.small(t("Windows default follows your speakers or headphones as you switch them."));
            if previous != self.settings.output { self.audio.send(Command::Output(self.settings.output.clone())); }
            ui.separator();
            ui.label(t("Language"));
            i18n::row(ui, |ui| {
                let current = self.settings.language.unwrap_or_else(i18n::Language::system);
                for language in [i18n::Language::English, i18n::Language::Arabic] {
                    if ui.selectable_label(current == language, i18n::visual(language.label())).clicked() { self.settings.language = Some(language); i18n::set(language); self.save_settings(); }
                }
            });
            ui.checkbox(&mut self.settings.resume_on_launch, t("Start restored track automatically"));
            ui.checkbox(&mut self.settings.close_to_tray, t("Close to notification area (keep playing)"));
            if self.tray.is_none() { ui.small(t("Notification icon unavailable. Close will exit safely.")); }
            ui.checkbox(&mut self.settings.eq_visible, tf("{}  (Alt+G)", &[&i18n::plain("Equalizer")]));
            ui.checkbox(&mut self.settings.pl_visible, tf("{}  (Alt+E)", &[&i18n::plain("Playlist")]));
            ui.checkbox(&mut self.settings.shuffle, t("Shuffle"));
            ui.checkbox(&mut self.settings.repeat, t("Repeat playlist"));
            if ui.checkbox(&mut self.on_top, t("Always on top")).changed() { self.window_level(ctx); }
            if ui.checkbox(&mut self.settings.mini_on_top, t("Mini player stays on top")).changed() { self.window_level(ctx); }
            i18n::row(ui, |ui| { ui.label(t("Player size")); for scale in [1., 1.5, 2., 2.5, 3.] { if ui.selectable_label(self.settings.scale == scale, format!("{scale}×")).clicked() { self.settings.scale = scale; } } });
            ui.separator();
            if menu_item(ui, "Back up settings and playlists…", "") { self.export_backup(); close = true; }
            if menu_item(ui, "Restore from backup…", "") { self.choose_restore(); close = true; }
            if menu_item(ui, "Restore earlier settings…", "") { self.restore_earlier_settings(ctx); close = true; }
            ui.separator();
            if menu_item(ui, "Sort playlist A–Z", "") { self.audio.send(Command::Stop); self.loaded = false; self.current = None; self.settings.tracks.sort_by_key(|t| t.title.to_lowercase()); self.selected = Some(0); self.tell("PLAYLIST SORTED"); close = true; }
            if menu_item(ui, "Move selected track up", "") { self.move_selected(-1); }
            if menu_item(ui, "Move selected track down", "") { self.move_selected(1); }
            if menu_item(ui, "Clear playlist", "") { self.clear_playlist(); close = true; }
            if menu_item(ui, "Restore original demo tunes", "") { for tr in Settings::default().tracks { if !self.settings.tracks.iter().any(|x| x.path.is_none() && x.demo == tr.demo) { self.settings.tracks.push(tr); } } self.tell("ORIGINAL DEMO TUNES ADDED"); close = true; }
            ui.separator();
            if menu_item(ui, "Keyboard shortcuts & about", "") { self.help = true; close = true; }
            if menu_item(ui, "Exit Winamp Craft", "") { self.exit(ctx); }
        }));
        if !open || close { self.menu = false; }
    }
}
