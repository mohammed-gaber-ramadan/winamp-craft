//! Explicit local acceptance command; never reads or writes player settings.
use crate::{audio::{Audio,Command},karaoke::{Config,Karaoke,Mode},lyrics::Lyrics};
use std::{path::PathBuf,fs,time::{Duration,Instant},thread};
fn wait(mut condition:impl FnMut()->bool)->Result<(),String>{
    let start=Instant::now();while !condition(){if start.elapsed()>Duration::from_secs(20){return Err("Playback check timed out".into());}thread::sleep(Duration::from_millis(10));}Ok(())
}
pub fn run(args:&[String])->Result<(),String>{
    let i=args.iter().position(|a|a=="--karaoke-check").unwrap();
    let source=PathBuf::from(args.get(i+1).ok_or("Track path required")?);
    let report=PathBuf::from(args.get(i+2).ok_or("Report path required")?);
    let before=fs::read(&source).map_err(|e|e.to_string())?;
    let mut karaoke=Karaoke::default();karaoke.config=Config::default();
    if args.iter().any(|a|a=="--prefer-gpu"){karaoke.config.cpu=false;}
    if args.iter().any(|a|a=="--gpu"){
        let base=crate::karaoke_setup::installed(true).ok_or("No verified GPU runtime installed")?;
        karaoke.config.python=base.join("karaoke-runtime/Scripts/python.exe");karaoke.config.model=base.join("karaoke-models/955717e8.th");karaoke.config.cpu=false;
    }
    let mut statuses=Vec::new();
    let start=Instant::now();karaoke.track(Some(source.clone()));
    wait(||{karaoke.poll();!karaoke.busy()})?;
    let cache_hit=karaoke.ready.is_some();
    let lookup_seconds=start.elapsed().as_secs_f32();
    if args.iter().any(|a|a=="--cache-only")&&!cache_hit{return Err("Expected automatic cache hit after restart".into());}
    let mut background_cancel_retry=false;
    if args.iter().any(|a|a=="--cancel-retry"){
        let playback=Audio::new();playback.send(Command::Load(Some(source.clone()),0));
        wait(||playback.state().position>0.1)?;
        karaoke.reprocess();
        wait(||{karaoke.poll();karaoke.progress>=0.2||!karaoke.busy()})?;
        if !karaoke.busy(){return Err("Preparation ended before cancellation test".into());}
        let position=playback.state().position;
        thread::sleep(Duration::from_millis(200));karaoke.poll();
        if !playback.state().playing||playback.state().position<=position{return Err("Background preparation interrupted playback".into());}
        karaoke.cancel();if karaoke.busy(){return Err("Cancellation did not detach job".into());}
        thread::sleep(Duration::from_millis(300));background_cancel_retry=true;
    }
    if !cache_hit||args.iter().any(|a|a=="--reprocess")||background_cancel_retry{
        karaoke.mode=Mode::Original;
        karaoke.reprocess();let start=Instant::now();
        while karaoke.busy(){
            let poll=Instant::now();karaoke.poll();let status=karaoke.status();if statuses.last()!=Some(&status){statuses.push(status);}assert!(poll.elapsed()<Duration::from_millis(100),"UI polling blocked");
            if start.elapsed()>Duration::from_secs(1200){karaoke.cancel();return Err("Preparation timed out".into());}
            thread::sleep(Duration::from_millis(10));
        }
        if karaoke.mode!=Mode::Original{return Err("Preparation changed selected mode".into());}
    }
    let preparation_seconds=start.elapsed().as_secs_f32();
    let final_status=karaoke.status();
    if let Some(i)=args.iter().position(|a|a=="--expect-backend") {
        if karaoke.result_origin.as_ref().map(|o|&o.backend)!=args.get(i+1){return Err(format!("Unexpected result origin: {final_status}"));}
    }
    if args.iter().any(|a|a=="--expect-fallback") && !karaoke.fallback {return Err("Expected observed CPU fallback".into());}

    let stems=karaoke.ready.clone().ok_or_else(||karaoke.message.clone())?;
    let audio=Audio::new();
    {let mut s=audio.shared.lock().unwrap();s.volume=0.42;s.bands=[1.,2.,3.,2.,1.,0.,-1.,-2.,-1.,0.];s.preamp=-3.;s.enabled=true;}
    audio.send(Command::Restore(Some(source.clone()),0,1.,false));
    wait(||!audio.state().loading&&audio.state().duration>1.&&audio.state().position==1.)?;
    let original_duration=audio.state().duration;
    let stem_duration=stems.frames as f32/44100.;
    if (original_duration-stem_duration).abs()>0.1{return Err("Separated audio duration differs from the original".into());}
    for mode in [Mode::Original,Mode::Reduced,Mode::Instrumental,Mode::Original]{
        let position=audio.state().position;
        audio.shared.lock().unwrap().vocal_gain=if mode==Mode::Instrumental{0.}else{0.3};
        audio.send(Command::Karaoke(if mode==Mode::Original{None}else{Some(stems.clone())}));
        wait(||!audio.state().loading&&audio.state().karaoke==(mode!=Mode::Original))?;
        let state=audio.state();
        if state.playing||(state.position-position).abs()>0.03||state.volume!=0.42||state.bands[2]!=3.||state.preamp!= -3.||!state.enabled{return Err("Mode switch changed playback position/state/volume/EQ".into());}
    }
    audio.send(Command::Karaoke(Some(stems.clone())));wait(||audio.state().karaoke&&!audio.state().loading)?;
    audio.send(Command::Seek(2.));wait(||!audio.state().loading&&(audio.state().position-2.).abs()<0.03)?;
    let mut lyrics=Lyrics::default();lyrics.track(Some(source.clone()));wait(||{lyrics.poll();!lyrics.lines.is_empty()||!lyrics.message.contains("Reading")})?;
    let timed_lines=lyrics.lines.len();
    if let Some(line)=lyrics.lines.get(1){
        audio.send(Command::Seek(line.time));wait(||!audio.state().loading&&(audio.state().position-line.time).abs()<0.03)?;
        if lyrics.current(audio.state().position)!=Some(1){return Err("Lyrics failed to follow seek".into());}
    }
    let paused=audio.state().position;thread::sleep(Duration::from_millis(100));
    if (audio.state().position-paused).abs()>0.03{return Err("Paused lyrics clock moved".into());}
    audio.send(Command::Pause);wait(||audio.state().position>paused+0.1)?;
    let saved=karaoke.ready.clone();let origin=karaoke.status();let selected=karaoke.config.cpu;
    karaoke.select_device(!selected);
    thread::sleep(Duration::from_millis(150));karaoke.poll();
    if karaoke.busy()||karaoke.ready!=saved||karaoke.status()!=origin||!audio.state().playing||audio.state().position<=paused {return Err("Device preference interrupted playback or changed saved result".into());}
    karaoke.select_device(selected);
    audio.send(Command::Karaoke(None));wait(||!audio.state().karaoke&&!audio.state().loading)?;
    if !audio.state().playing{return Err("Playing mode switch paused playback".into());}
    audio.send(Command::Pause);wait(||!audio.state().playing)?;
    // Full saved songs exercise alignment far beyond the short generated fixtures.
    let near_end=(stem_duration-1.).max(0.);
    audio.send(Command::Seek(near_end));
    wait(||!audio.state().loading&&(audio.state().position-near_end).abs()<0.03)?;
    for mode in [Mode::Reduced,Mode::Instrumental,Mode::Original]{
        audio.shared.lock().unwrap().vocal_gain=if mode==Mode::Instrumental{0.}else{0.3};
        audio.send(Command::Karaoke(if mode==Mode::Original{None}else{Some(stems.clone())}));
        wait(||!audio.state().loading&&audio.state().karaoke==(mode!=Mode::Original))?;
        let state=audio.state();
        if state.playing||(state.position-near_end).abs()>0.03||state.volume!=0.42||state.bands[2]!=3.||state.preamp!= -3.||!state.enabled{return Err("Near-end mode switch changed playback position/state/volume/EQ".into());}
    }
    if fs::read(&source).map_err(|e|e.to_string())?!=before{return Err("Original file changed".into());}
    fs::write(report,serde_json::to_vec_pretty(&serde_json::json!({
        "track":source,"automatic_cache_hit":cache_hit,"lookup_seconds":lookup_seconds,
        "total_ready_seconds":preparation_seconds,"status":final_status,"status_transitions":statuses,"fallback":karaoke.fallback,"details":karaoke.details,
        "processor_switch_preserves_playback_and_result":"PASS",
        "modes_pause_resume_seek_volume_eq":"PASS","near_end_seek_modes":"PASS",
        "original_duration_seconds":original_duration,"stem_duration_seconds":stem_duration,
        "background_cancel_retry":background_cancel_retry,"timed_lyrics_lines":timed_lines,"lyrics_status":lyrics.message,"source_unchanged":true
    })).unwrap()).map_err(|e|e.to_string())?;
    Ok(())
}
