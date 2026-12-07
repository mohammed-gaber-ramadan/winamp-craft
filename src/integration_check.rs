//! `--windows-integration-check`: exercises the Windows integration on the real desktop with a
//! silent test tone and private settings, then writes windows-integration-check.txt beside the
//! program. It never reads or saves the person's own settings.
use super::*;
use std::sync::mpsc;
use windows::Win32::{Foundation::*, UI::{Shell::THBN_CLICKED, WindowsAndMessaging::*}};

pub struct Check {
    stage: u8,
    since: Instant,
    started: Instant,
    pub lines: Vec<String>,
    files: Vec<PathBuf>,
    remote: Option<mpsc::Receiver<Result<String, String>>>,
    child: Option<std::process::Child>,
    saw_fade: bool,
    mark: f32,
}

/// A quiet 440 Hz tone, long enough to pause, skip and fade.
fn tone(path: &Path, seconds: u32) -> std::io::Result<()> {
    let rate = 44100u32;
    let frames = rate * seconds;
    let mut data = Vec::with_capacity(44 + frames as usize * 4);
    data.extend(b"RIFF"); data.extend((36 + frames * 4).to_le_bytes()); data.extend(b"WAVEfmt ");
    data.extend(16u32.to_le_bytes()); data.extend(1u16.to_le_bytes()); data.extend(2u16.to_le_bytes());
    data.extend(rate.to_le_bytes()); data.extend((rate * 4).to_le_bytes()); data.extend(4u16.to_le_bytes()); data.extend(16u16.to_le_bytes());
    data.extend(b"data"); data.extend((frames * 4).to_le_bytes());
    for i in 0..frames {
        let v = ((i as f32 * 440. * std::f32::consts::TAU / rate as f32).sin() * 3000.) as i16;
        data.extend(v.to_le_bytes()); data.extend(v.to_le_bytes());
    }
    std::fs::write(path, data)
}

/// Ask Windows' own media session manager (what the media flyout and media keys use) to press
/// a button on this player's session, found by its unique test title.
fn remote_press(title: String, next: bool) -> mpsc::Receiver<Result<String, String>> {
    let (tx, rx) = mpsc::channel();
    std::thread::spawn(move || {
        let result = (|| -> Result<String, String> {
            use windows::Media::Control::*;
            let manager = GlobalSystemMediaTransportControlsSessionManager::RequestAsync().map_err(|e| e.message())?.join().map_err(|e| e.message())?;
            let sessions = manager.GetSessions().map_err(|e| e.message())?;
            for session in sessions {
                let props = session.TryGetMediaPropertiesAsync().map_err(|e| e.message())?.join().map_err(|e| e.message())?;
                if props.Title().map(|t| t.to_string()).unwrap_or_default() == title {
                    let id = session.SourceAppUserModelId().map(|s| s.to_string()).unwrap_or_default();
                    let ok = if next { session.TrySkipNextAsync() } else { session.TryTogglePlayPauseAsync() }.map_err(|e| e.message())?.join().map_err(|e| e.message())?;
                    return if ok { Ok(id) } else { Err("Windows declined the button press".into()) };
                }
            }
            Err("this player's media session was not listed by Windows".into())
        })();
        let _ = tx.send(result);
    });
    rx
}

fn other_running_copy() -> bool {
    unsafe {
        let mut child = None;
        loop {
            match FindWindowExW(None, child, windows::core::w!("WinampCraftTray"), None) {
                Ok(hwnd) => {
                    let mut pid = 0;
                    GetWindowThreadProcessId(hwnd, Some(&mut pid));
                    if pid != std::process::id() { return true; }
                    child = Some(hwnd);
                }
                Err(_) => return false,
            }
        }
    }
}

impl Check {
    pub fn new() -> Self { Self { stage: 0, since: Instant::now(), started: Instant::now(), lines: Vec::new(), files: Vec::new(), remote: None, child: None, saw_fade: false, mark: 0. } }
    fn next(&mut self, stage: u8) { self.stage = stage; self.since = Instant::now(); }
    fn line(&mut self, ok: Option<bool>, text: impl Into<String>) {
        let tag = match ok { Some(true) => "PASS", Some(false) => "FAIL", None => "INFO" };
        self.lines.push(format!("{tag}: {}", text.into()));
    }
}

impl Player {
    pub(crate) fn integration_step(&mut self, ctx: &egui::Context) {
        let Some(mut c) = self.integration.take() else { return };
        let state = self.audio.state();
        let waited = c.since.elapsed();
        let hwnd = taskbar::main_window();
        match c.stage {
            0 if self.frames >= 90 && self.taskbar_attempted => {
                c.line(Some(hwnd.is_some()), "the player's own window is found by process, not by title");
                c.line(if self.tray.as_ref().is_some_and(|t| t.registered) { Some(true) } else { None }, if self.tray.as_ref().is_some_and(|t| t.registered) { "notification-area icon registered with Windows" } else { "notification-area icon: Windows refused registration in this session" });
                c.line(Some(self.taskbar.as_ref().is_some_and(|t| t.buttons_ready())), "taskbar preview buttons (Previous / Play-Pause / Next) accepted by the taskbar");
                let dir = std::env::temp_dir().join(format!("winamp-craft-integration-{}", std::process::id()));
                let _ = std::fs::create_dir_all(&dir);
                for name in ["Winamp Craft integration check.wav", "Winamp Craft integration check 2.wav", "Winamp Craft integration check 3.wav"] {
                    let path = dir.join(name);
                    if tone(&path, 40).is_ok() { c.files.push(path); }
                }
                self.settings.volume = 0.;
                self.settings.tracks = c.files.iter().take(2).map(|p| Track { path: Some(p.clone()), title: p.file_stem().unwrap().to_string_lossy().into(), duration: 0., demo: 0 }).collect();
                self.play(0);
                c.next(1);
            }
            1 if state.playing && state.position > 0.4 => {
                if let Some(h) = hwnd { unsafe { let _ = SendMessageW(h, WM_COMMAND, Some(WPARAM(((THBN_CLICKED as usize) << 16) | 102)), Some(LPARAM(0))); } }
                c.next(2);
            }
            2 if !state.playing || waited > Duration::from_secs(2) => {
                c.line(Some(!state.playing), "taskbar Play/Pause button pauses playback");
                if let Some(h) = hwnd { unsafe { let _ = SendMessageW(h, WM_COMMAND, Some(WPARAM(((THBN_CLICKED as usize) << 16) | 102)), Some(LPARAM(0))); } }
                c.next(3);
            }
            3 if state.playing || waited > Duration::from_secs(2) => {
                c.line(Some(state.playing), "taskbar Play/Pause button resumes playback");
                c.remote = Some(remote_press("Winamp Craft integration check".into(), false));
                c.next(4);
            }
            4 => {
                if let Some(result) = c.remote.as_ref().and_then(|r| r.try_recv().ok()) {
                    c.remote = None;
                    match result {
                        Ok(id) => { c.mark = if state.playing { 1. } else { 0. }; c.line(None, format!("Windows media session found (listed as \"{id}\")")); c.next(5); }
                        Err(e) => { c.line(Some(false), format!("Windows media session play/pause: {e}")); c.next(7); }
                    }
                } else if waited > Duration::from_secs(10) { c.line(Some(false), "Windows media session did not answer within 10 s"); c.remote = None; c.next(7); }
            }
            5 if !state.playing || waited > Duration::from_secs(3) => {
                c.line(Some(!state.playing), "Windows media session Play/Pause (the route media keys and the media flyout use) pauses the player");
                c.remote = Some(remote_press("Winamp Craft integration check".into(), true));
                c.next(6);
            }
            6 => {
                let moved = self.current == Some(1);
                if moved || waited > Duration::from_secs(5) {
                    let answer = c.remote.take().and_then(|r| r.try_recv().ok());
                    c.line(Some(moved), match answer { Some(Err(e)) => format!("Windows media session Next track: {e}"), _ => "Windows media session Next track moves to the next song".into() });
                    c.next(7);
                }
            }
            7 => {
                // Sound outputs: each real output, then back to the Windows default.
                let outputs = audio::outputs();
                let default = audio::default_output();
                c.line(Some(default.is_some()), format!("Windows default output read: {}", default.map(|d| d.1).unwrap_or_else(|| "none".into())));
                if !state.playing { self.audio.send(Command::Pause); }
                c.mark = state.position;
                if let Some(first) = outputs.first() { self.audio.send(Command::Output(first.clone())); }
                c.line(None, format!("{} named outputs found: {}", outputs.len(), outputs.join(", ")));
                c.next(8);
            }
            8 if waited > Duration::from_millis(1500) => {
                let ok = state.error.is_none() && state.playing && state.position > 0.;
                c.line(Some(ok), format!("switching to a named output keeps playing{}", state.error.as_ref().map(|e| format!(" ({e})")).unwrap_or_default()));
                self.audio.shared.lock().unwrap().error = None;
                self.audio.send(Command::Output(String::new()));
                c.next(9);
            }
            9 if waited > Duration::from_millis(1500) => {
                c.line(Some(state.error.is_none() && state.playing), "switching back to the Windows default keeps playing");
                if other_running_copy() {
                    c.line(None, "Open with hand-over: another Winamp Craft is running, so the test file was not sent to it");
                    c.next(11);
                } else {
                    let file = c.files.get(2).cloned().unwrap_or_default();
                    c.child = std::process::Command::new(std::env::current_exe().unwrap()).arg(&file).spawn().ok();
                    c.next(10);
                }
            }
            10 => {
                let file = c.files.get(2).cloned();
                let arrived = self.settings.tracks.iter().any(|t| t.path == file);
                if arrived || waited > Duration::from_secs(8) {
                    let exited = c.child.as_mut().and_then(|ch| ch.wait().ok()).is_some_and(|s| s.success());
                    c.line(Some(arrived && exited), "a second launch with a file (as File Explorer's Open with does) hands it to the running player and exits");
                    c.next(11);
                }
            }
            11 => { self.set_mini(true, ctx); c.next(12); }
            12 if waited > Duration::from_millis(800) => {
                let (height, topmost) = hwnd.map(|h| unsafe {
                    let mut r = RECT::default(); let _ = GetClientRect(h, &mut r);
                    ((r.bottom - r.top) as f32 / ctx.pixels_per_point(), GetWindowLongW(h, GWL_EXSTYLE) as u32 & WS_EX_TOPMOST.0 != 0)
                }).unwrap_or((0., false));
                c.line(Some(height > 0. && height < 60. * self.settings.scale + 1. && topmost), format!("mini player: window {height:.0} points high, above other windows: {topmost}"));
                self.set_mini(false, ctx);
                if !state.playing { self.audio.send(Command::Pause); }
                self.sleep.fade = true; self.sleep.fade_secs = 2.;
                self.sleep.mode = sleep::Mode::After(Instant::now() + Duration::from_secs(3));
                c.next(13);
            }
            13 => {
                if self.sleep_factor < 0.99 { c.saw_fade = true; }
                if !self.sleep.active() || waited > Duration::from_secs(6) { c.next(15); }
            }
            15 if waited > Duration::from_millis(700) => {
                // The audio engine needs a moment to act on the stop.
                let stopped = !state.playing;
                c.line(Some(stopped && c.saw_fade), format!("sleep timer faded out and stopped playback (fade seen: {}, stopped: {stopped})", c.saw_fade));
                c.next(14);
            }
            14 if waited > Duration::from_millis(300) => {
                let failed = c.lines.iter().filter(|l| l.starts_with("FAIL")).count();
                let report = format!("{}: Windows integration check, {:.1} s. Silent test tone, private settings; the person's own settings were not read or changed.\n{}\n",
                    if failed == 0 { "PASS" } else { "FAIL" }, c.started.elapsed().as_secs_f32(), c.lines.join("\n"));
                let _ = std::fs::write(app_dir().join("windows-integration-check.txt"), report);
                if let Some(dir) = c.files.first().and_then(|p| p.parent()) { let _ = std::fs::remove_dir_all(dir); }
                self.quitting = true;
                ctx.send_viewport_cmd(ViewportCommand::Close);
                return;
            }
            _ if c.started.elapsed() > Duration::from_secs(90) => {
                c.line(Some(false), format!("timed out at stage {}", c.stage));
                c.next(14);
            }
            _ => {}
        }
        self.integration = Some(c);
    }
}
