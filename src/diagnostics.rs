//! Opt-in checks use isolated audio state and never write user preferences.
use crate::audio::{Audio,Command};
use std::{path::PathBuf,time::{Duration,Instant},thread};
#[repr(C)]struct Counters{cb:u32,faults:u32,values:[usize;9]}
#[link(name="psapi")]unsafe extern "system"{fn GetProcessMemoryInfo(process:isize,counters:*mut Counters,size:u32)->i32;}
fn memory()->usize{unsafe{let mut c=Counters{cb:std::mem::size_of::<Counters>()as u32,faults:0,values:[0;9]};if GetProcessMemoryInfo(-1,&mut c,c.cb)==0{return 0;}c.values[8]}}
fn wait(mut check:impl FnMut()->bool){let deadline=Instant::now()+Duration::from_secs(10);while !check(){assert!(Instant::now()<deadline,"Audio check timed out");thread::sleep(Duration::from_millis(10));}}
pub fn run(){
 let _=std::fs::remove_file(crate::app_dir().join("roadmap-smoke-failure.txt"));
 let audio=Audio::new();let baseline=memory();let start=Instant::now();audio.send(Command::Load(Some(PathBuf::from("target/two-hour-original.wav")),0));wait(||audio.state().position>0.2);let startup=start.elapsed();
 assert!(startup<Duration::from_secs(5));let first=memory();audio.send(Command::Seek(7198.));wait(||audio.state().position>7198.2);let last=memory();
 assert!(first.saturating_sub(baseline)<64*1024*1024);assert!(last.saturating_sub(first)<16*1024*1024);
 audio.send(Command::Pause);wait(||!audio.state().playing);let pos=audio.state().position;thread::sleep(Duration::from_millis(150));assert!((audio.state().position-pos).abs()<0.03);
 audio.send(Command::Restore(Some("target/two-hour-original.wav".into()),0,120.,false));wait(||!audio.state().loading&&(audio.state().position-120.).abs()<0.03);assert!(!audio.state().playing);assert!((audio.state().position-120.).abs()<0.03);
 audio.send(Command::Pause);wait(||audio.state().position>120.1);
 audio.send(Command::Output(crate::audio::outputs().first().cloned().unwrap_or_default()));thread::sleep(Duration::from_millis(250));assert!(audio.state().playing);assert!(audio.state().error.is_none(),"{:?}",audio.state().error);
 audio.send(Command::Load(Some("target/does-not-exist.wav".into()),0));wait(||audio.state().error.is_some());assert!(audio.state().error.unwrap().contains("Missing file"));
 let text=format!("PASS: two-hour native playback starts in {startup:?}; seeks to 7198s; pause; paused restore; output switching; actionable missing-file error. Private bytes baseline={baseline}, playing={first}, near-end={last}. Decoder buffering is independent of track duration.");
 std::fs::write(crate::app_dir().join("roadmap-smoke-test.txt"),text).unwrap();
}
