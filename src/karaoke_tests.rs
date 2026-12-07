use super::*;
use crate::{
    audio::{Audio, Command as AudioCommand},
    mixer::Mixer,
};
use std::io::Write;

fn workspace(label: &str) -> PathBuf {
    let root = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("target")
        .join(format!("karaoke-{label}-{}", unique()));
    fs::create_dir_all(&root).unwrap();
    root
}
fn fixture(root: &Path, name: &str, seconds: usize) -> Stems {
    let frames = seconds * 44100;
    let source = root.join(name);
    let vocals = root.join(format!("{name}-vocals.f32"));
    let accompaniment = root.join(format!("{name}-accompaniment.f32"));
    let mut v = BufWriter::new(fs::File::create(&vocals).unwrap());
    let mut a = BufWriter::new(fs::File::create(&accompaniment).unwrap());
    let mut wav = BufWriter::new(fs::File::create(&source).unwrap());
    let bytes = (frames * 4) as u32;
    for b in [
        b"RIFF".to_vec(),
        (36 + bytes).to_le_bytes().to_vec(),
        b"WAVEfmt ".to_vec(),
        16u32.to_le_bytes().to_vec(),
        1u16.to_le_bytes().to_vec(),
        2u16.to_le_bytes().to_vec(),
        44100u32.to_le_bytes().to_vec(),
        176400u32.to_le_bytes().to_vec(),
        4u16.to_le_bytes().to_vec(),
        16u16.to_le_bytes().to_vec(),
        b"data".to_vec(),
        bytes.to_le_bytes().to_vec(),
    ] {
        wav.write_all(&b).unwrap();
    }
    for i in 0..frames {
        let voice = (i as f32 * std::f32::consts::TAU * 440. / 44100.).sin() * 0.2;
        let backing = (i as f32 * std::f32::consts::TAU * 220. / 44100.).sin() * 0.1;
        for _ in 0..2 {
            v.write_all(&voice.to_le_bytes()).unwrap();
            a.write_all(&backing.to_le_bytes()).unwrap();
            wav.write_all(&(((voice + backing) * 32768.) as i16).to_le_bytes())
                .unwrap();
        }
    }
    Stems {
        source,
        vocals,
        accompaniment,
        frames: frames as u64,
    }
}
fn wait(mut predicate: impl FnMut() -> bool) {
    let deadline = Instant::now() + Duration::from_secs(15);
    while !predicate() {
        assert!(Instant::now() < deadline, "Karaoke verification timed out");
        thread::sleep(Duration::from_millis(10));
    }
}
fn python() -> PathBuf {
    let out = Command::new("python")
        .args(["-c", "import sys; print(sys.executable)"])
        .output()
        .expect("Python is needed for the subprocess protocol test");
    assert!(out.status.success());
    PathBuf::from(String::from_utf8(out.stdout).unwrap().trim())
}
const FIXTURE_WORKER: &str = r#"
import argparse,json,time
from pathlib import Path
p=argparse.ArgumentParser()
for a in ['input','model','output','device']:p.add_argument('--'+a)
args=p.parse_args()
print(json.dumps({'progress':0.5,'backend':'fixture','message':'Fixture processor (not ML inference)'}),flush=True)
time.sleep(0.1)
data=Path(args.input).read_bytes()
out=Path(args.output)
(out/'vocals.f32').write_bytes(data)
(out/'accompaniment.f32').write_bytes(bytes(len(data)))
(out/'result.json').write_text(json.dumps({'frames':len(data)//8,'backend':'fixture','device':'protocol test'}))
"#;

#[test]
fn stems_remain_synchronized_at_all_levels_and_after_seek() {
    let root = workspace("mixer");
    let stems = fixture(&root, "Arabic English 123 - تجربة.wav", 1);
    for (level, start) in [(1., 0.), (0.3, 0.), (0., 0.), (0.3, 0.5)] {
        let mut mix = Mixer::stems(&stems, start);
        mix.vocal_gain = level;
        let mut samples = Vec::new();
        wait(|| {
            samples.extend(mix.render(2048));
            mix.ended()
        });
        let first = (start * 44100.) as usize;
        assert_eq!(samples.len(), (44100 - first) * 2);
        for (i, pair) in samples.chunks_exact(2).enumerate() {
            let n = (first + i) as f32;
            let expected = (n * std::f32::consts::TAU * 220. / 44100.).sin() * 0.1
                + level * (n * std::f32::consts::TAU * 440. / 44100.).sin() * 0.2;
            assert!((pair[0] - expected).abs() < 0.00001);
            assert_eq!(pair[0], pair[1]);
        }
    }
}

#[test]
fn cache_reuses_and_invalidates_source_model_and_damaged_stems() {
    let root = workspace("cache");
    let stems = fixture(&root, "English fixture 123.wav", 1);
    let model = root.join("955717e8.th");
    fs::write(&model, b"fixture model only").unwrap();
    let config = Config {
        python: python(),
        model: model.clone(),
        cache: root.join("cache"),
        cpu: true,
    };
    let cancel = AtomicBool::new(false);
    let (tx, rx) = mpsc::channel();
    let first = Instant::now();
    prepare_with_worker(&stems.source, &config, &cancel, &tx, FIXTURE_WORKER).unwrap();
    let first_time = first.elapsed();
    let events: Vec<_> = rx.try_iter().collect();
    assert!(events
        .iter()
        .any(|e| matches!(e,Event::Progress(p,_)if *p==0.5)));
    let ready = events
        .into_iter()
        .find_map(|e| {
            if let Event::Ready(s, _) = e {
                Some(s)
            } else {
                None
            }
        })
        .unwrap();
    let key1 = key(&stems.source, &model, &cancel).unwrap();
    let cached_at = Instant::now();
    // A failing script proves the second preparation is served by cache.
    prepare_with_worker(
        &stems.source,
        &config,
        &cancel,
        &tx,
        "raise RuntimeError('cache miss')",
    )
    .unwrap();
    let cached_time = cached_at.elapsed();
    assert!(rx
        .try_iter()
        .any(|e| matches!(e,Event::Ready(_,m)if m.contains("Cached"))));
    // Change content without changing file size.
    let mut f = fs::OpenOptions::new()
        .write(true)
        .open(&stems.source)
        .unwrap();
    use std::io::{Seek, SeekFrom};
    f.seek(SeekFrom::Start(44)).unwrap();
    f.write_all(b"changed").unwrap();
    drop(f);
    assert_ne!(key1, key(&stems.source, &model, &cancel).unwrap());
    let after_source = key(&stems.source, &model, &cancel).unwrap();
    fs::write(&model, b"fixture model ONLY").unwrap();
    let key2 = key(&stems.source, &model, &cancel).unwrap();
    assert_ne!(after_source, key2);
    fs::write(&ready.vocals, b"corrupt").unwrap();
    assert!(cached(
        ready.vocals.parent().unwrap(),
        &key1,
        &stems.source,
        &cancel
    )
    .is_none());
    fs::write(root.join("timing.txt"),format!("Fixture subprocess preparation: {first_time:?}; validated cached startup: {cached_time:?}. Backend=fixture, not model inference.")).unwrap();
}

#[test]
fn preparation_cancels_retries_and_rejects_track_changes() {
    let root = workspace("cancel");
    let stems = fixture(&root, "تجربة English 456.wav", 1);
    let model = root.join("955717e8.th");
    fs::write(&model, b"fixture").unwrap();
    let config = Config {
        python: python(),
        model,
        cache: root.join("cache"),
        cpu: true,
    };
    let cancel = Arc::new(AtomicBool::new(false));
    let stop = cancel.clone();
    let (tx, rx) = mpsc::channel();
    let source = stems.source.clone();
    let worker_config = config.clone();
    let worker = thread::spawn(move || {
        prepare_with_worker(
            &source,
            &worker_config,
            &stop,
            &tx,
            "import time; time.sleep(60)",
        )
    });
    wait(|| {
        rx.try_iter()
            .any(|e| matches!(e,Event::Progress(p,_)if p>=0.18))
    });
    let start = Instant::now();
    cancel.store(true, Ordering::Relaxed);
    assert!(worker.join().unwrap().is_err());
    assert!(start.elapsed() < Duration::from_secs(2));
    assert!(
        fs::read_dir(&config.cache).unwrap().next().is_none(),
        "Canceled partial audio must be removed"
    );
    let (tx, _rx) = mpsc::channel();
    prepare_with_worker(
        &stems.source,
        &config,
        &AtomicBool::new(false),
        &tx,
        FIXTURE_WORKER,
    )
    .unwrap();
    let mut karaoke = Karaoke::default();
    karaoke.config = config.clone();
    karaoke.track(Some(stems.source.clone()));
    let (tx, rx) = mpsc::channel();
    karaoke.cancel();
    karaoke.job = Some(Job {
        origin: (karaoke.target.clone(), karaoke.config.model.clone(), stamp(&stems.source), stamp(&karaoke.config.model)),
        cancel: Arc::new(AtomicBool::new(false)),
        rx,
    });
    karaoke.track(Some(root.join("different.wav")));
    let _ = tx.send(Event::Ready(stems.clone(), "stale result".into()));
    karaoke.poll();
    assert!(karaoke.ready.is_none());
    karaoke.clear().unwrap();
    assert!(!config.cache.exists());
    assert!(stems.source.exists());
}

#[test]
fn missing_model_runtime_corrupt_source_and_failed_worker_are_actionable() {
    let root = workspace("errors");
    let stems = fixture(&root, "English العربية 789.wav", 1);
    let mut config = Config {
        python: python(),
        model: root.join("955717e8.th"),
        cache: root.join("cache"),
        cpu: true,
    };
    let (tx, _rx) = mpsc::channel();
    let cancel = AtomicBool::new(false);
    assert!(prepare(&stems.source, &config, &cancel, &tx)
        .unwrap_err()
        .contains("Missing local"));
    fs::write(&config.model, b"fixture").unwrap();
    let error = prepare_with_worker(
        &stems.source,
        &config,
        &cancel,
        &tx,
        "raise RuntimeError('processing failed')",
    )
    .unwrap_err();
    assert!(error.contains("processing failed"), "{error}");
    fs::write(&stems.source, b"unsupported audio").unwrap();
    assert!(
        prepare_with_worker(&stems.source, &config, &cancel, &tx, FIXTURE_WORKER)
            .unwrap_err()
            .contains("Unsupported")
    );
    config.python = root.join("missing.exe");
    assert!(prepare(&stems.source, &config, &cancel, &tx)
        .unwrap_err()
        .contains("Missing Karaoke Python"));
    assert!(prepare(
        Path::new("https://example.test/song.mp3"),
        &config,
        &cancel,
        &tx
    )
    .unwrap_err()
    .contains("local music"));
}

#[test]
fn native_playback_preserves_pause_seek_mode_position_and_track_identity() {
    if crate::audio::outputs().is_empty() {
        println!("SKIP: native Karaoke playback requires a Windows audio output");
        return;
    }
    let root = workspace("native");
    let stems = fixture(&root, "Arabic English 123 - اختبار.wav", 8);
    let second = fixture(&root, "English fixture 456.wav", 8);
    let audio = Audio::new();
    audio.send(AudioCommand::Load(Some(stems.source.clone()), 0));
    wait(|| audio.state().position > 0.2);
    audio.send(AudioCommand::Pause);
    wait(|| !audio.state().playing);
    thread::sleep(Duration::from_millis(50));
    let position = audio.state().position;
    audio.send(AudioCommand::Karaoke(Some(stems.clone())));
    wait(|| audio.state().karaoke && !audio.state().loading);
    assert!(!audio.state().playing);
    assert!((audio.state().position - position).abs() < 0.03);
    audio.send(AudioCommand::Seek(2.));
    wait(|| !audio.state().loading && (audio.state().position - 2.).abs() < 0.03);
    assert!(!audio.state().playing);
    audio.shared.lock().unwrap().vocal_gain = 0.3;
    audio.send(AudioCommand::Pause);
    wait(|| audio.state().position > 2.1);
    let position = audio.state().position;
    audio.send(AudioCommand::Karaoke(None));
    wait(|| !audio.state().karaoke && !audio.state().loading);
    assert!(audio.state().playing);
    assert!((audio.state().position - position).abs() < 0.15);
    audio.send(AudioCommand::Karaoke(Some(stems.clone())));
    wait(|| audio.state().karaoke);
    audio.shared.lock().unwrap().vocal_gain = 0.;
    audio.send(AudioCommand::Stop);
    wait(|| !audio.state().playing && audio.state().position == 0.);
    audio.send(AudioCommand::Load(Some(second.source.clone()), 0));
    wait(|| !audio.state().karaoke && audio.state().position > 0.1);
    audio.send(AudioCommand::Karaoke(Some(stems.clone())));
    thread::sleep(Duration::from_millis(100));
    assert!(!audio.state().karaoke);
    audio.send(AudioCommand::Load(Some(stems.source.clone()), 0));
    wait(|| audio.state().position > 0.1 && audio.state().position < 1.);
    let missing = Stems {
        vocals: root.join("missing.f32"),
        ..stems
    };
    audio.send(AudioCommand::Karaoke(Some(missing)));
    wait(|| audio.state().error.is_some());
    wait(|| !audio.state().karaoke);
    assert!(
        audio.state().playing,
        "A failed stem must leave Original playing"
    );
    assert!(audio
        .state()
        .error
        .unwrap()
        .contains("Returned to Original"));
}
#[test]
fn source_or_model_changes_during_processing_are_rejected_before_cache_commit() {
    for change_model in [false, true] {
        let root = workspace("changed-during-preparation");
        let stems = fixture(&root, "Arabic English 321 - أغنية.wav", 1);
        let model = root.join("955717e8.th");
        fs::write(&model, b"fixture model").unwrap();
        let config = Config {
            python: python(),
            model: model.clone(),
            cache: root.join("cache"),
            cpu: true,
        };
        let (tx, rx) = mpsc::channel();
        let source = stems.source.clone();
        let config2 = config.clone();
        let worker = thread::spawn(move || {
            prepare_with_worker(
                &source,
                &config2,
                &AtomicBool::new(false),
                &tx,
                &FIXTURE_WORKER.replace("time.sleep(0.1)", "time.sleep(0.5)"),
            )
        });
        wait(|| {
            rx.try_iter()
                .any(|e| matches!(e,Event::Progress(p,_)if p>=0.18))
        });
        let mut file = fs::OpenOptions::new()
            .append(true)
            .open(if change_model { &model } else { &stems.source })
            .unwrap();
        file.write_all(b"changed").unwrap();
        drop(file);
        assert!(worker
            .join()
            .unwrap()
            .unwrap_err()
            .contains("changed during preparation"));
        assert!(fs::read_dir(&config.cache).unwrap().next().is_none());
    }
}

#[test]
fn automatic_cache_discovery_survives_restart_and_preserves_selected_mode() {
    let root=workspace("automatic-cache");
    let stems=fixture(&root,"English العربية 123.wav",1);
    let config=Config{python:python(),model:root.join("955717e8.th"),cache:root.join("cache"),cpu:true};
    fs::write(&config.model,b"fixture").unwrap();
    let (tx,_)=mpsc::channel();
    prepare_with_worker(&stems.source,&config,&AtomicBool::new(false),&tx,FIXTURE_WORKER).unwrap();
    for mode in [Mode::Original,Mode::Reduced,Mode::Instrumental] {
        // A new controller has no in-memory result. Lookup must not invoke Python.
        let mut k=Karaoke::default();k.config=config.clone();k.config.python=root.join("cannot-run.exe");k.mode=mode;
        let start=Instant::now();k.track(Some(stems.source.clone()));
        assert!(start.elapsed()<Duration::from_millis(50));
        wait(||{k.poll();!k.busy()});assert!(k.ready.is_some());assert_eq!(k.mode,mode);assert!(k.message.contains("Cached"));
        k.lookup();wait(||{k.poll();!k.busy()});assert_eq!(k.mode,mode);
        // Explicit Reprocess bypasses the valid cache and reports the missing processor.
        k.reprocess();wait(||{k.poll();!k.busy()});assert!(k.message.contains("Missing Karaoke Python"));assert_eq!(k.mode,mode);
    }
}
#[test]
fn forced_reprocessing_bypasses_cache_and_keeps_previous_result_on_failure() {
    let root=workspace("reprocess");
    let stems=fixture(&root,"Reprocess.wav",1);
    let config=Config{python:python(),model:root.join("955717e8.th"),cache:root.join("cache"),cpu:true};
    fs::write(&config.model,b"fixture").unwrap();let (tx,_)=mpsc::channel();
    prepare_with_worker(&stems.source,&config,&AtomicBool::new(false),&tx,FIXTURE_WORKER).unwrap();
    let error=prepare_with_worker_mode(&stems.source,&config,&AtomicBool::new(false),&tx,"raise RuntimeError('forced reprocess ran')",true).unwrap_err();
    assert!(error.contains("forced reprocess ran"));
    let cache_key=key(&stems.source,&config.model,&AtomicBool::new(false)).unwrap();
    assert!(cached(&config.cache.join(&cache_key),&cache_key,&stems.source,&AtomicBool::new(false)).is_some());
}
#[test]
fn cache_completion_is_rejected_if_source_changes_before_ui_poll() {
    let root=workspace("late-change");let stems=fixture(&root,"Track.wav",1);
    let model=root.join("955717e8.th");fs::write(&model,b"fixture").unwrap();
    let mut k=Karaoke::default();k.config.model=model.clone();k.target=Some(stems.source.clone());
    let (tx,rx)=mpsc::channel();k.job=Some(Job{origin:(k.target.clone(),model.clone(),stamp(&stems.source),stamp(&model)),cancel:Arc::new(AtomicBool::new(false)),rx});
    tx.send(Event::Ready(stems.clone(),"late".into())).unwrap();
    // A different size makes the change visible even when Windows reuses the same write time.
    fs::write(&model,b"changed model").unwrap();k.poll();assert!(k.ready.is_none());assert!(!k.busy());
}
#[test]
fn existing_cpu_runtime_is_verified_and_recovers_from_failed_validation() {
    let mut config=Config::default();
    config.cpu=true;config.cache=workspace("setup-verification");
    if !config.python.is_file()||!config.model.is_file(){println!("SKIP: optional real CPU installation not present");return;}
    let mut setup=crate::karaoke_setup::Setup::default();
    let mut missing=config.clone();missing.python=config.cache.join("missing.exe");
    setup.verify(&missing);wait(||{setup.poll();!setup.busy()});assert!(!setup.verified);assert!(setup.details.contains("missing"));
    setup.verify(&config);assert!(setup.busy());setup.cancel();assert!(!setup.busy());assert!(!setup.verified);
    setup.verify(&config);
    let start=Instant::now();
    while setup.busy(){setup.poll();assert!(start.elapsed()<Duration::from_secs(60));thread::sleep(Duration::from_millis(10));}
    assert!(setup.verified,"{}",setup.message);let completed=setup.completed.take().unwrap();assert_eq!(completed.python,config.python);assert!(completed.cpu);
    // An older saved automatic-GPU preference remains usable with a CPU-only runtime.
    config.cpu=false;setup.verify(&config);
    let start=Instant::now();while setup.busy(){setup.poll();assert!(start.elapsed()<Duration::from_secs(60));thread::sleep(Duration::from_millis(10));}
    assert!(setup.verified,"{}",setup.details);
    let completed=setup.completed.take().unwrap();
    assert!(!completed.cpu,"Runtime verification must preserve the saved NVIDIA preference even when CPU fallback is needed");
    if !setup.gpu_ready { assert!(setup.message.contains("CPU fallback")); }
}

#[test]
fn clear_rejects_original_media_or_unrelated_files_in_custom_cache() {
    let root=workspace("clear-safety");let stems=fixture(&root,"Original.wav",1);
    let mut k=Karaoke::default();k.config.cache=root.clone();k.target=Some(stems.source.clone());
    assert!(k.clear().unwrap_err().contains("original track"));assert!(stems.source.is_file());
    k.target=None;assert!(k.clear().unwrap_err().contains("unrelated files"));assert!(stems.source.is_file());
}

#[test]
fn processor_status_uses_worker_and_manifest_not_current_preference() {
    let root=workspace("processor-status");let stems=fixture(&root,"Mixed English العربية 123.wav",1);
    let model=root.join("955717e8.th");fs::write(&model,b"fixture").unwrap();
    let mut k=Karaoke::default();k.config.model=model.clone();k.target=Some(stems.source.clone());
    k.message="Prepare track".into();k.config.cpu=false;
    assert_eq!(k.status(),"Prepare this track using NVIDIA GPU");
    let (tx,rx)=mpsc::channel();k.job=Some(Job{origin:(k.target.clone(),model.clone(),stamp(&stems.source),stamp(&model)),cancel:Arc::new(AtomicBool::new(false)),rx});
    worker_progress(r#"{"backend":"cuda","progress":0.3,"message":"Separating vocals"}"#,&tx,&mut String::new());
    k.poll();k.select_device(true);assert!(k.busy());assert_eq!(k.status(),"Separating vocals on NVIDIA GPU");
    worker_progress(r#"{"backend":"cpu","fallback_reason":"Simulated CUDA out of memory","message":"Retrying on CPU"}"#,&tx,&mut String::new());
    k.poll();assert_eq!(k.status(),"GPU processing couldn’t continue. Retrying on CPU.");assert!(k.details.contains("Simulated"));
    tx.send(Event::ResultOrigin(ResultOrigin{backend:"cpu".into(),device:"CPU".into(),seconds:Some(18.2),cached:false})).unwrap();
    tx.send(Event::Ready(stems.clone(),"Karaoke ready".into())).unwrap();k.poll();
    assert_eq!(k.status(),"Karaoke ready · Processed on CPU in 18.2 s");
    k.select_device(false);k.poll();assert!(!k.busy());assert_eq!(k.ready,Some(stems));
    assert!(k.status().contains("Processed on CPU"));
    k.result_origin.as_mut().unwrap().cached=true;
    assert_eq!(k.status(),"Karaoke ready · Using saved result from CPU");
    k.result_origin=Some(ResultOrigin{backend:"cuda".into(),device:"RTX 3070".into(),seconds:Some(18.2),cached:false});
    assert_eq!(k.status(),"Karaoke ready · Processed on RTX 3070 in 18.2 s");
}

#[test]
fn old_cache_manifest_without_timing_stays_compatible() {
    let manifest:Manifest=serde_json::from_str(r#"{"key":"old","frames":1,"backend":"cpu","device":"CPU","vocals":"v","accompaniment":"a"}"#).unwrap();
    assert!(manifest.seconds.is_none());
    let model=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/debug/karaoke-models/955717e8.th");
    if model.is_file(){let key=key(&model,&model,&AtomicBool::new(false)).unwrap();assert!(key.contains("-9a68cb6cd9af5489-"));}
}
