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
        let base = crate::app_dir();
        Self {
            python: std::env::var_os("WINAMP_KARAOKE_PYTHON")
                .map(PathBuf::from)
                .unwrap_or_else(|| base.join("karaoke-runtime/Scripts/python.exe")),
            model: std::env::var_os("WINAMP_KARAOKE_MODEL")
                .map(PathBuf::from)
                .unwrap_or_else(|| base.join("karaoke-models/955717e8.th")),
            cache: std::env::var_os("LOCALAPPDATA")
                .map(PathBuf::from)
                .unwrap_or(base)
                .join("Winamp Craft/karaoke-cache"),
            cpu: false,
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
    Ready(Stems, String),
    Error(String),
}
struct Job {
    cancel: Arc<AtomicBool>,
    rx: mpsc::Receiver<Event>,
}
pub struct Karaoke {
    pub config: Config,
    pub ready: Option<Stems>,
    pub message: String,
    pub progress: f32,
    stamp: Option<(Stamp, Stamp)>,
    pub level: f32,
    pub original: bool,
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
            level: 0.5,
            original: true,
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
            self.stamp = None;
            self.original = true;
            self.progress = 0.;
            self.message = "Prepare a local song to adjust its vocals.".into();
        }
    }
    pub fn prepare(&mut self) {
        self.cancel();
        self.ready = None;
        self.stamp = None;
        self.progress = 0.;
        let Some(path) = self.target.clone() else {
            self.message = "Open and play a local music file first.".into();
            return;
        };
        let (tx, rx) = mpsc::channel();
        let cancel = Arc::new(AtomicBool::new(false));
        let stop = cancel.clone();
        let config = self.config.clone();
        self.message = "Checking source and model...".into();
        self.job = Some(Job { cancel, rx });
        thread::spawn(move || {
            if let Err(e) = prepare(&path, &config, &stop, &tx) {
                if !stop.load(Ordering::Relaxed) {
                    let _ = tx.send(Event::Error(e));
                }
            }
        });
    }
    pub fn poll(&mut self) {
        if self
            .ready
            .as_ref()
            .is_some_and(|s| self.stamp != Some((stamp(&s.source), stamp(&self.config.model))))
        {
            self.ready = None;
            self.stamp = None;
            self.original = true;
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
                Event::Ready(stems, m) => {
                    self.stamp = Some((stamp(&stems.source), stamp(&self.config.model)));
                    self.ready = Some(stems);
                    self.message = m;
                    self.progress = 1.;
                    self.job = None;
                }
                Event::Error(e) => {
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
        self.original = true;
        let root = &self.config.cache;
        if root.exists() {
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
    let mut adapter = 14695981039346656037u64;
    for b in include_bytes!("karaoke_worker.py") {
        adapter = (adapter ^ *b as u64).wrapping_mul(1099511628211);
    }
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
    vocals: String,
    accompaniment: String,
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
                "Decoding local audio...".into(),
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
fn prepare_with_worker(
    source: &Path,
    config: &Config,
    cancel: &AtomicBool,
    tx: &mpsc::Sender<Event>,
    worker: &str,
) -> Result<(), String> {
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
    if let Some((stems, message)) = cached(&root, &key, source, cancel) {
        check(cancel)?;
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
            if let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) {
                if let Some(error) = v["error"].as_str() {
                    detail = error.to_owned();
                }
                if let Some(message) = v["message"].as_str() {
                    let _ = tx.send(Event::Progress(
                        v["progress"].as_f64().unwrap_or(0.2) as f32,
                        format!("{message} ({})", v["backend"].as_str().unwrap_or("loading")),
                    ));
                }
            }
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
        if let Ok(v) = serde_json::from_str::<serde_json::Value>(&line) {
            if let Some(error) = v["error"].as_str() {
                detail = error.to_owned();
            }
        }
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
        fs::remove_dir_all(&root).map_err(io)?;
    }
    fs::rename(&scratch.0, &root).map_err(io)?;
    if let Some((stems, message)) = cached(&root, &key, source, cancel) {
        let _ = tx.send(Event::Ready(
            stems,
            format!(
                "Prepared in {:.2}s; {}",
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
