//! Background, cancellable offline separation and content-addressed generated audio.
use serde::{Deserialize, Serialize};
use std::{
    fs,
    io::{BufReader, BufWriter, Read, Write},
    path::{Path, PathBuf},
    process::{Command, Stdio},
    sync::{
        atomic::{AtomicBool, Ordering},
        mpsc, Arc,
    },
    thread,
    time::{Duration, Instant},
};

const PIPELINE: &str = "demucs-4.0.1-htdemucs-955717e8-f32-44100-v1";
const MAX_FRAMES: u64 = 44100 * 60 * 20;
#[derive(Clone, Debug, PartialEq)]
pub struct Stems {
    pub source: PathBuf,
    pub vocals: PathBuf,
    pub accompaniment: PathBuf,
    pub frames: u64,
}
#[derive(Clone)]
pub struct Config {
    pub python: PathBuf,
    pub model: PathBuf,
    pub cache: PathBuf,
    pub cpu: bool,
}
impl Default for Config {
    fn default() -> Self {
        let base = crate::karaoke_setup::discover();
        Self {
            python: std::env::var_os("WINAMP_KARAOKE_PYTHON")
                .map(PathBuf::from)
                .unwrap_or_else(|| base.join("karaoke-runtime/Scripts/python.exe")),
            model: std::env::var_os("WINAMP_KARAOKE_MODEL")
                .map(PathBuf::from)
                .unwrap_or_else(|| base.join("karaoke-models/955717e8.th")),
            cache: std::env::var_os("WINAMP_KARAOKE_CACHE").map(PathBuf::from).unwrap_or_else(|| std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or_else(crate::app_dir)
                .join("Winamp Craft/karaoke-cache")),
            cpu: true,
        }
    }
}
type Stamp = Option<(u64, std::time::SystemTime)>;
fn stamp(path: &Path) -> Stamp {
    fs::metadata(path)
        .ok()
        .and_then(|m| m.modified().ok().map(|time| (m.len(), time)))
}
pub enum Event {
    Progress(f32, String),
    Backend(String, Option<String>),
    ResultOrigin(ResultOrigin),
    Ready(Stems, String),
    Error(String),
    Missing,

}
#[derive(Clone, Debug, Default)]
pub struct ResultOrigin {
    pub backend: String,
    pub device: String,
    pub seconds: Option<f32>,
    pub cached: bool,
}
impl ResultOrigin {
    pub fn label(&self) -> &str { match self.backend.as_str() { "cpu" => "CPU", "cuda" => "NVIDIA GPU", _ => "Unknown processor" } }
    pub fn status(&self) -> String {
        if self.cached { format!("Karaoke ready · Using saved result from {}", self.label()) }
        else {
            let device=if self.backend=="cuda" && !self.device.is_empty() { &self.device } else { self.label() };
            match self.seconds { Some(s)=>format!("Karaoke ready · Processed on {device} in {s:.1} s"),None=>format!("Karaoke ready · Processed on {device}") }
        }
    }
}
pub fn device_label(cpu: bool) -> &'static str { if cpu { "CPU" } else { "NVIDIA GPU" } }
#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Mode { #[default] Original, Reduced, Instrumental }
impl Mode {
    pub fn label(self) -> &'static str { match self { Self::Original=>"Original", Self::Reduced=>"Reduced Vocals", Self::Instrumental=>"Instrumental" } }
}
struct Job {
    origin: (Option<PathBuf>, PathBuf, Stamp, Stamp),
    cancel: Arc<AtomicBool>,
    rx: mpsc::Receiver<Event>,
}
pub struct Karaoke {
    pub config: Config,
    pub ready: Option<Stems>,
    pub message: String,
    pub progress: f32,
    pub result_origin: Option<ResultOrigin>,
    pub running_backend: Option<String>,
    pub details: String,
    pub fallback: bool,
    stamp: Option<(Stamp, Stamp)>,
    pub level: f32,
    pub mode: Mode,
    pub notification: Option<String>,
    pub target: Option<PathBuf>,
    job: Option<Job>,
}
impl Default for Karaoke {
    fn default() -> Self {
        Self {
            stamp: None,
            config: Config::default(),
            ready: None,
            message: "Prepare a local song to adjust its vocals.".into(),
            progress: 0.,
            result_origin: None,
            running_backend: None,
            details: String::new(),
            fallback: false,
            level: 0.5,
            mode: Mode::Original,
            notification: None,
            target: None,
            job: None,
        }
    }
}
impl Drop for Karaoke {
    fn drop(&mut self) {
        self.cancel();
    }
}
impl Karaoke {
    pub fn status(&self) -> String {
        if self.busy() {
            if self.fallback { return "GPU processing couldn’t continue. Retrying on CPU.".into(); }
            if let Some(backend)=&self.running_backend { return format!("Separating vocals on {}", if backend=="cuda" {"NVIDIA GPU"} else if backend=="cpu" {"CPU"} else {"Unknown processor"}); }
            return self.message.clone();
        }
        if self.message.starts_with("Karaoke ready") { if let Some(origin)=&self.result_origin { return origin.status(); } }
        if self.message.starts_with("Prepare") { return format!("Prepare this track using {}",device_label(self.config.cpu)); }
        if self.message.contains("Original playback is available.") { return "Preparation couldn’t finish. Open Details to retry.".into(); }
        self.message.clone()
    }
    /// Preference changes affect the next job only: no cancellation, lookup or audio command.
    pub fn select_device(&mut self, cpu:bool) {
        self.config.cpu=cpu;
        let base=crate::karaoke_setup::installed(!cpu).or_else(||cpu.then(crate::karaoke_setup::discover));
        if let Some(base)=base { self.config.python=base.join("karaoke-runtime/Scripts/python.exe"); }
    }

    pub fn busy(&self) -> bool {
        self.job.is_some()
    }
    pub fn cancel(&mut self) {
        if let Some(job) = self.job.take() {
            job.cancel.store(true, Ordering::Relaxed);
            self.message =
                "Preparation canceled. Original playback is available; Retry when ready.".into();
        }
    }
    pub fn track(&mut self, path: Option<PathBuf>) {
        if self.target != path {
            self.cancel();
            self.target = path;
            self.ready = None;
            self.result_origin = None;
            self.details.clear();
            self.stamp = None;
            self.progress = 0.;
            self.message = "Prepare track".into();
            self.lookup();
        }
    }
    pub fn prepare(&mut self) { self.start(false); }
    pub fn reprocess(&mut self) { self.start(true); }
    pub fn lookup(&mut self) {
        if self.busy() { return; }
        let Some(path) = self.target.clone() else { return; };
        let config = self.config.clone();
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        self.progress = 0.;
        self.running_backend=None; self.fallback=false;
        self.message = "Checking Karaoke cache…".into();
        self.job = Some(Job { origin: (self.target.clone(), self.config.model.clone(), self.target.as_deref().and_then(stamp), stamp(&self.config.model)), cancel, rx });
        thread::spawn(move || {
            let found = (|| {
                let before = (stamp(&path), stamp(&config.model));
                let key = key(&path, &config.model, &stop).ok()?;
                let result = cached(&config.cache.join(&key), &key, &path, &stop)?;
                if before != (stamp(&path), stamp(&config.model)) || stop.load(Ordering::Relaxed) { return None; }
                Some(result)
            })();
            if let Some((s,m))=found {
                send_origin(&tx, s.vocals.parent().unwrap(), true);
                let _=tx.send(Event::Ready(s,format!("Karaoke ready · {m}")));
            } else { let _=tx.send(Event::Missing); }
        });
    }
    fn start(&mut self, force: bool) {
        self.cancel();
        self.progress = 0.;
        let Some(path) = self.target.clone() else {
            self.message = "Open and play a local music file first.".into();
            return;
        };
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let config = self.config.clone();
        self.running_backend=None; self.fallback=false; self.details.clear();
        self.message = "Reading track".into();
        self.job = Some(Job { origin: (self.target.clone(), self.config.model.clone(), self.target.as_deref().and_then(stamp), stamp(&self.config.model)), cancel, rx });
        thread::spawn(move || {
            if let Err(e) = prepare_with_worker_mode(&path, &config, &stop, &tx, include_str!("karaoke_worker.py"), force) {
                if !stop.load(Ordering::Relaxed) {
                    let _ = tx.send(Event::Error(e));
                }
            }
        });
    }
    pub fn poll(&mut self) {
        if self.job.as_ref().is_some_and(|job| job.origin != (self.target.clone(), self.config.model.clone(), self.target.as_deref().and_then(stamp), stamp(&self.config.model))) {
            self.cancel(); self.ready=None; self.stamp=None;
            self.message="The source or model changed. Prepare track again.".into();
        }
        if self
            .ready
            .as_ref()
            .is_some_and(|s| self.stamp != Some((stamp(&s.source), stamp(&self.config.model))))
        {
            self.ready = None;
            self.stamp = None;
            self.message =
                "The source song or model changed. Prepare again to refresh Karaoke.".into();
        }
        let events: Vec<_> = self
            .job
            .as_ref()
            .map(|j| j.rx.try_iter().collect())
            .unwrap_or_default();
        for event in events {
            match event {
                Event::Progress(p, m) => {
                    self.progress = p;
                    self.message = m;
                }
                Event::Backend(backend, reason) => { self.running_backend=Some(backend); if let Some(reason)=reason {self.fallback=true;self.details=reason;} }
                Event::ResultOrigin(origin) => { self.result_origin=Some(origin); }
                Event::Ready(stems, m) => {
                    if self.target.as_ref() != Some(&stems.source) { continue; }
                    self.notification = Some(format!("Karaoke ready: {}", stems.source.file_name().unwrap_or_default().to_string_lossy()));
                    self.stamp = Some((stamp(&stems.source), stamp(&self.config.model)));
                    self.ready = Some(stems);
                    self.message = m;
                    self.progress = 1.;
                    self.job = None;
                }
                Event::Missing => { self.ready = None; self.message = "Prepare track — no valid cached separation.".into(); self.job = None; }
                Event::Error(e) => {
                    self.details=e.clone();
                    self.message = format!("{e} Original playback is available.");
                    self.job = None;
                }
            }
        }
    }
    /// Detach first: a canceled worker can only write into its old directory.
    pub fn clear(&mut self) -> Result<(), String> {
        self.cancel();
        self.ready = None;
        self.result_origin = None;
        self.mode = Mode::Original;
        let root = &self.config.cache;
        if root.exists() {
            let resolved=fs::canonicalize(root).map_err(io)?;
            if self.target.as_ref().and_then(|p|fs::canonicalize(p).ok()).is_some_and(|p|p.starts_with(&resolved)) {
                return Err("This cache location contains the original track. Nothing was deleted.".into());
            }
            for entry in fs::read_dir(&resolved).map_err(io)? {
                let entry=entry.map_err(io)?;
                let name=entry.file_name().to_string_lossy().into_owned();
                if !entry.file_type().map_err(io)?.is_dir() || ![PIPELINE,"work-","verify-","replaced-"].iter().any(|prefix|name.starts_with(prefix)) {
                    return Err("This cache location contains unrelated files. Nothing was deleted.".into());
                }
            }
            let old = root.with_file_name(format!(
                "karaoke-discard-{}-{}",
                std::process::id(),
                unique()
            ));
            fs::rename(root, &old).map_err(|e| format!("Cannot clear karaoke cache: {e}"))?;
            thread::spawn(move || {
                for _ in 0..50 {
                    if fs::remove_dir_all(&old).is_ok() {
                        break;
                    }
                    thread::sleep(Duration::from_millis(100));
                }
            });
        }
        self.message = "Generated karaoke files cleared. Your original songs are unchanged.".into();
        Ok(())
    }
}
fn unique() -> u128 {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default()
        .as_nanos()
}
fn check(cancel: &AtomicBool) -> Result<(), String> {
    if cancel.load(Ordering::Relaxed) {
        Err("Canceled".into())
    } else {
        Ok(())
    }
}
fn io(e: impl std::fmt::Display) -> String {
    e.to_string()
}
fn fingerprint(path: &Path, cancel: &AtomicBool) -> Result<String, String> {
    let mut file =
        fs::File::open(path).map_err(|e| format!("Cannot read {}: {e}", path.display()))?;
    let size = file.metadata().map_err(io)?.len();
    let mut hash = 14695981039346656037u64;
    let mut buffer = [0u8; 65536];
    loop {
        check(cancel)?;
        let n = file.read(&mut buffer).map_err(io)?;
        if n == 0 {
            break;
        }
        for b in &buffer[..n] {
            hash = (hash ^ *b as u64).wrapping_mul(1099511628211);
        }
    }
    Ok(format!("{size:x}-{hash:016x}"))
}
fn key(source: &Path, model: &Path, cancel: &AtomicBool) -> Result<String, String> {
    // Reporting-only worker edits retain the previous audio adapter identity.
    // Bump PIPELINE for changes to inference, model or audio format.
    let adapter = 0x9a68cb6cd9af5489u64;
    Ok(format!(
        "{PIPELINE}-{adapter:x}-{}-{}",
        fingerprint(source, cancel)?,
        fingerprint(model, cancel)?
    ))
}
#[derive(Serialize, Deserialize)]
struct Manifest {
    key: String,
    frames: u64,
    backend: String,
    device: String,
    #[serde(default)]
    seconds: Option<f32>,
    vocals: String,
    accompaniment: String,
}
fn send_origin(tx:&mpsc::Sender<Event>,root:&Path,cached:bool) {
    if let Some(m)=fs::read(root.join("manifest.json")).ok().and_then(|b|serde_json::from_slice::<Manifest>(&b).ok()) {
        let _=tx.send(Event::ResultOrigin(ResultOrigin { backend:m.backend,device:m.device,seconds:m.seconds,cached }));
    }
}
fn worker_progress(line:&str,tx:&mpsc::Sender<Event>,detail:&mut String) {
    if let Ok(v)=serde_json::from_str::<serde_json::Value>(line) {
        if let Some(error)=v["error"].as_str(){*detail=error.into();}
        if let Some(backend)=v["backend"].as_str(){let _=tx.send(Event::Backend(backend.into(),v["fallback_reason"].as_str().map(str::to_owned)));}
        if let Some(message)=v["message"].as_str(){let _=tx.send(Event::Progress(v["progress"].as_f64().unwrap_or(0.2) as f32,message.into()));}
    }
}
fn cached(root: &Path, key: &str, source: &Path, cancel: &AtomicBool) -> Option<(Stems, String)> {
    let m: Manifest = serde_json::from_slice(&fs::read(root.join("manifest.json")).ok()?).ok()?;
    if m.key != key || m.frames == 0 || m.frames > MAX_FRAMES {
        return None;
    }
    for (name, hash) in [
        ("vocals.f32", &m.vocals),
        ("accompaniment.f32", &m.accompaniment),
    ] {
        let path = root.join(name);
        if fs::metadata(&path).ok()?.len() != m.frames * 8
            || fingerprint(&path, cancel).ok()?.as_str() != hash
        {
            return None;
        }
    }
    Some((
        Stems {
            source: source.into(),
            vocals: root.join("vocals.f32"),
            accompaniment: root.join("accompaniment.f32"),
            frames: m.frames,
        },
        format!("Cached separation: {} ({})", m.backend, m.device),
    ))
}
struct Scratch(PathBuf);
impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}
fn decode(
    source: &Path,
    output: &Path,
    cancel: &AtomicBool,
    tx: &mpsc::Sender<Event>,
) -> Result<u64, String> {
    use windows::Win32::{Media::MediaFoundation::*, System::Com::*};
    unsafe {
        CoInitializeEx(None, COINIT_MULTITHREADED)
            .ok()
            .map_err(io)?;
    }
    struct Com;
    impl Drop for Com {
        fn drop(&mut self) {
            unsafe {
                CoUninitialize();
            }
        }
    }
    let _com = Com;
    unsafe {
        MFStartup(MF_VERSION, MFSTARTUP_FULL).map_err(io)?;
    }
    struct Mf;
    impl Drop for Mf {
        fn drop(&mut self) {
            unsafe {
                let _ = MFShutdown();
            }
        }
    }
    let _mf = Mf;
    let mut decoder = crate::stream::Decoder::open(&source.to_owned(), 0.)?;
    if decoder.duration > 1200. {
        return Err("Karaoke currently supports local tracks up to 20 minutes.".into());
    }
    let mut out = BufWriter::new(fs::File::create(output).map_err(io)?);
    let mut frames = 0u64;
    let mut last = Instant::now();
    while !decoder.eof {
        check(cancel)?;
        let samples = decoder.packet()?;
        frames += samples.len() as u64 / 2;
        if frames > MAX_FRAMES {
            return Err("Karaoke currently supports local tracks up to 20 minutes.".into());
        }
        let bytes: Vec<_> = samples.iter().flat_map(|s| s.to_le_bytes()).collect();
        out.write_all(&bytes).map_err(io)?;
        if last.elapsed() > Duration::from_millis(100) {
            let p = if decoder.duration > 0. {
                frames as f32 / 44100. / decoder.duration
            } else {
                0.
            };
            let _ = tx.send(Event::Progress(
                0.05 + p * 0.1,
                "Reading track".into(),
            ));
            last = Instant::now();
        }
    }
    out.flush().map_err(io)?;
    if frames == 0 {
        return Err("This track has no playable audio.".into());
    }
    Ok(frames)
}
#[cfg(test)]
fn prepare(
    source: &Path,
    config: &Config,
    cancel: &AtomicBool,
    tx: &mpsc::Sender<Event>,
) -> Result<(), String> {
    prepare_with_worker(
        source,
        config,
        cancel,
        tx,
        include_str!("karaoke_worker.py"),
    )
}
#[cfg(test)]
fn prepare_with_worker(
    source: &Path,
    config: &Config,
    cancel: &AtomicBool,
    tx: &mpsc::Sender<Event>,
    worker: &str,
) -> Result<(), String> {
    prepare_with_worker_mode(source, config, cancel, tx, worker, false)
}
fn prepare_with_worker_mode(source: &Path, config: &Config, cancel: &AtomicBool, tx: &mpsc::Sender<Event>, worker: &str, force: bool) -> Result<(), String> {
    let start = Instant::now();
    if !source.is_file() || !crate::library::is_audio(source) {
        return Err(
            "Choose a supported local music file; radio and demo tracks cannot be separated."
                .into(),
        );
    }
    if !config.model.is_file() {
        return Err("Missing local htdemucs model. Open Model setup below, install the checkpoint, then Retry.".into());
    }
    let key = key(source, &config.model, cancel)?;
    check(cancel)?;
    let root = config.cache.join(&key);
    if let Some((stems, message)) = (!force).then(|| cached(&root, &key, source, cancel)).flatten() {
        check(cancel)?;
        send_origin(tx,&root,true);
        let _ = tx.send(Event::Ready(
            stems,
            format!("{message}; ready in {:.2}s", start.elapsed().as_secs_f32()),
        ));
        return Ok(());
    }
    if !config.python.is_file() {
        return Err("Missing Karaoke Python runtime. Open Model setup below, then choose its python.exe and Retry.".into());
    }
    fs::create_dir_all(&config.cache).map_err(io)?;
    let scratch = Scratch(
        config
            .cache
            .join(format!("work-{}-{}", std::process::id(), unique())),
    );
    fs::create_dir(&scratch.0).map_err(io)?;
    let _ = tx.send(Event::Progress(0.05, "Reading track".into()));
    let frames = decode(source, &scratch.0.join("input.f32"), cancel, tx)?;
    check(cancel)?;
    fs::write(scratch.0.join("worker.py"), worker).map_err(io)?;
    let log = fs::File::create(scratch.0.join("error.txt")).map_err(io)?;
    let mut command = Command::new(&config.python);
    command
        .arg("-I")
        .arg("-u")
        .arg(scratch.0.join("worker.py"))
        .arg("--input")
        .arg(scratch.0.join("input.f32"))
        .arg("--model")
        .arg(&config.model)
        .arg("--output")
        .arg(&scratch.0)
        .arg("--device")
        .arg(if config.cpu { "cpu" } else { "auto" })
        .stdout(Stdio::piped())
        .stderr(log)
        .stdin(Stdio::null());
    #[cfg(windows)]
    {
        use std::os::windows::process::CommandExt;
        command.creation_flags(0x08000000);
    }
    let mut child = command
        .spawn()
        .map_err(|e| format!("Cannot start Karaoke runtime: {e}. Check Model setup."))?;
    let stdout = child.stdout.take().unwrap();
    let (progress_tx, progress_rx) = mpsc::channel();
    let reader = thread::spawn(move || {
        use std::io::BufRead;
        for line in BufReader::new(stdout).lines().map_while(Result::ok) {
            if progress_tx.send(line).is_err() {
                break;
            }
        }
    });
    let mut detail = String::new();
    let _ = tx.send(Event::Progress(
        0.18,
        "Loading local separation model...".into(),
    ));
    let status = loop {
        if cancel.load(Ordering::Relaxed) {
            let _ = child.kill();
            let _ = child.wait();
            return Err("Canceled".into());
        }
        for line in progress_rx.try_iter() {
            worker_progress(&line,tx,&mut detail);
        }
        match child.try_wait() {
            Ok(Some(status)) => break status,
            Ok(None) => {}
            Err(e) => {
                let _ = child.kill();
                let _ = child.wait();
                return Err(io(e));
            }
        }
        thread::sleep(Duration::from_millis(50));
    };
    let _ = reader.join();
    for line in progress_rx.try_iter() {
        worker_progress(&line,tx,&mut detail);
    }
    if !status.success() {
        if detail.is_empty() {
            detail = fs::read_to_string(scratch.0.join("error.txt"))
                .unwrap_or_default()
                .chars()
                .take(1200)
                .collect();
        }
        return Err(format!(
            "Separation failed: {detail}. Check Model setup and Retry."
        ));
    }
    check(cancel)?;
    let _ = tx.send(Event::Progress(0.94, "Saving result".into()));
    let result: serde_json::Value =
        serde_json::from_slice(&fs::read(scratch.0.join("result.json")).map_err(io)?)
            .map_err(io)?;
    if result["frames"].as_u64() != Some(frames) {
        return Err("Separation returned unsynchronized stems. Retry.".into());
    }
    let manifest = Manifest {
        key: key.clone(),
        frames,
        backend: result["backend"].as_str().unwrap_or("unknown").into(),
        device: result["device"].as_str().unwrap_or("unknown").into(),
        seconds: Some(start.elapsed().as_secs_f32()),
        vocals: fingerprint(&scratch.0.join("vocals.f32"), cancel)?,
        accompaniment: fingerprint(&scratch.0.join("accompaniment.f32"), cancel)?,
    };
    for name in ["vocals.f32", "accompaniment.f32"] {
        if fs::metadata(scratch.0.join(name)).map_err(io)?.len() != frames * 8 {
            return Err("Invalid stem length. Retry.".into());
        }
    }
    if key != self::key(source, &config.model, cancel)? {
        return Err("The song or model changed during preparation. Retry.".into());
    }
    for name in ["input.f32", "worker.py", "error.txt", "result.json"] {
        let _ = fs::remove_file(scratch.0.join(name));
    }
    fs::write(
        scratch.0.join("manifest.json"),
        serde_json::to_vec(&manifest).map_err(io)?,
    )
    .map_err(io)?;
    check(cancel)?;
    if root.exists() {
        let old = root.with_file_name(format!("replaced-{}", unique()));
        fs::rename(&root, &old).map_err(io)?;
        thread::spawn(move || { let _ = fs::remove_dir_all(old); });
    }
    fs::rename(&scratch.0, &root).map_err(io)?;
    if let Some((stems, message)) = cached(&root, &key, source, cancel) {
        send_origin(tx,&root,false);
        let _ = tx.send(Event::Ready(
            stems,
            format!(
                "Karaoke ready · Prepared in {:.2}s; {}",
                start.elapsed().as_secs_f32(),
                message.trim_start_matches("Cached separation: ")
            ),
        ));
        Ok(())
    } else {
        Err("Generated cache validation failed. Retry.".into())
    }
}
#[cfg(test)]
#[path = "karaoke_tests.rs"]
mod tests;
