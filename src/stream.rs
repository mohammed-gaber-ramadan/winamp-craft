//! Bounded, cancellable Media Foundation decoding. All COM objects stay on their owner thread.
use std::{path::PathBuf,sync::mpsc,thread};
use windows::{core::PCWSTR,Win32::{Media::MediaFoundation::*,System::{Com::*,Com::StructuredStorage::*,Variant::*}}};
pub enum Packet { Status(String), Info(f32), Samples(Vec<f32>), End, Error(String) }
pub struct Stream { pub rx:mpsc::Receiver<Packet>,pub pending:std::collections::VecDeque<f32>,pub eof:bool }
pub struct Decoder { reader:IMFSourceReader,pub duration:f32,pub eof:bool,skip:f32 }
impl Decoder {
 pub fn open(path:&PathBuf,position:f32)->Result<Self,String>{unsafe{
  let url=path.to_string_lossy();
  if !url.starts_with("http://")&&!url.starts_with("https://"){std::fs::File::open(path).map_err(|e|match e.kind(){
   std::io::ErrorKind::NotFound=>format!("Missing file: {}. Use Library > Locate missing file.",path.display()),
   std::io::ErrorKind::PermissionDenied=>format!("Unreadable file: {}. Check its permissions.",path.display()),
   _=>format!("Cannot read {}: {e}",path.display())})?;}
  // Select the HTTP byte-stream handler rather than the ASF network-source handler.
  let resolved=if let Some(rest)=url.strip_prefix("http://"){format!("httpd://{rest}")}else if let Some(rest)=url.strip_prefix("https://"){format!("httpsd://{rest}")}else{url.to_string()};
  let wide:Vec<u16>=resolved.encode_utf16().chain(Some(0)).collect();
  let reader=MFCreateSourceReaderFromURL(PCWSTR(wide.as_ptr()),None).map_err(|e|format!("Unsupported, corrupt or unavailable media: {}. Try another file, check the connection or install its Windows codec. {e}",path.display()))?;
  let stream=MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
  reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32,false).map_err(|e|e.to_string())?;
  reader.SetStreamSelection(stream,true).map_err(|e|e.to_string())?;
  let media=MFCreateMediaType().map_err(|e|e.to_string())?;
  media.SetGUID(&MF_MT_MAJOR_TYPE,&MFMediaType_Audio).map_err(|e|e.to_string())?;
  media.SetGUID(&MF_MT_SUBTYPE,&MFAudioFormat_PCM).map_err(|e|e.to_string())?;
  for (key,value) in [(&MF_MT_AUDIO_BITS_PER_SAMPLE,16),(&MF_MT_AUDIO_NUM_CHANNELS,2),(&MF_MT_AUDIO_SAMPLES_PER_SECOND,44100)]{media.SetUINT32(key,value).map_err(|e|e.to_string())?;}
  reader.SetCurrentMediaType(stream,None,&media).map_err(|e|format!("Cannot convert audio to stereo PCM: {e}"))?;
  let duration=reader.GetPresentationAttribute(MF_SOURCE_READER_MEDIASOURCE.0 as u32,&MF_PD_DURATION).ok().map(|mut v|{let n=v.Anonymous.Anonymous.Anonymous.uhVal as f64/10_000_000.;let _=PropVariantClear(&mut v);n as f32}).unwrap_or(0.);
  if position>0.{
   let mut v=PROPVARIANT::default();(*v.Anonymous.Anonymous).vt=VT_I8;(*v.Anonymous.Anonymous).Anonymous.hVal=(position as f64*10_000_000.)as i64;
   reader.SetCurrentPosition(&windows::core::GUID::zeroed(),&v).map_err(|e|format!("This source cannot seek: {e}"))?;
  }
  Ok(Self{reader,duration,eof:false,skip:position})
 }}
 pub fn packet(&mut self)->Result<Vec<f32>,String>{unsafe{
  let mut sample=None;let mut flags=0;let mut stamp=0;
  self.reader.ReadSample(MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32,0,None,Some(&mut flags),Some(&mut stamp),Some(&mut sample)).map_err(|e|format!("Audio read failed. Check for a damaged file or disconnected stream: {e}"))?;
  self.eof=flags&MF_SOURCE_READERF_ENDOFSTREAM.0 as u32!=0;
  let Some(sample)=sample else{return Ok(Vec::new())};
  let buffer=sample.ConvertToContiguousBuffer().map_err(|e|e.to_string())?;let mut ptr=std::ptr::null_mut();let mut len=0;
  buffer.Lock(&mut ptr,None,Some(&mut len)).map_err(|e|e.to_string())?;
  if len>4*1024*1024{let _=buffer.Unlock();return Err("Oversized decoder packet".into());}
  let skip=(((self.skip as f64-stamp as f64/10_000_000.).max(0.)*44100.).round()as usize)*4;
  let bytes=std::slice::from_raw_parts(ptr,len as usize);
  let out=bytes[skip.min(bytes.len())..].chunks_exact(2).map(|b|i16::from_le_bytes([b[0],b[1]])as f32/32768.).collect();
  buffer.Unlock().map_err(|e|e.to_string())?;Ok(out)
 }}
}
pub fn start(path:Option<PathBuf>,index:usize,position:f32)->Stream{
 // Eight packets of 1024 stereo frames; dropping the receiver cancels the producer.
 let(tx,rx)=mpsc::sync_channel(8);
 thread::spawn(move||unsafe{
  let com=CoInitializeEx(None,COINIT_MULTITHREADED).is_ok();
  if MFStartup(MF_VERSION,MFSTARTUP_FULL).is_err(){let _=tx.send(Packet::Error("Windows decoder initialization failed".into()));if com{CoUninitialize();}return;}
  let result=(||->Result<(),String>{
   if let Some(path)=path{
    let radio=path.to_string_lossy().starts_with("http://")||path.to_string_lossy().starts_with("https://");
    for attempt in 0..=3{
     if attempt>0{if tx.send(Packet::Status(format!("Reconnecting ({attempt}/3)..."))).is_err(){return Ok(());}for _ in 0..(10u32<<(attempt-1)){thread::sleep(std::time::Duration::from_millis(100));match tx.try_send(Packet::Status(format!("Reconnecting ({attempt}/3)..."))){Err(mpsc::TrySendError::Disconnected(_))=>return Ok(()),_=>{}}}}
     let result=(||->Result<(),String>{
      if tx.send(Packet::Status(if radio{"Connecting / buffering..."}else{"Loading audio..."}.into())).is_err(){return Ok(());}
      let mut d=Decoder::open(&path,position)?;if tx.send(Packet::Info(d.duration)).is_err(){return Ok(());}
      let mut count=0;while !d.eof{let packet=d.packet()?;count+=packet.len();for c in packet.chunks(2048){if tx.send(Packet::Samples(c.to_vec())).is_err(){return Ok(());}}}
      if count==0&&position==0.{return Err("This file contains no playable audio. Try another file.".into());}
      if radio{return Err("Station disconnected or ended. Check the stream URL or use Reconnect.".into());}Ok(())
     })();
     match result{Ok(())=>break,Err(e)if !radio||attempt==3=>return Err(e),Err(_)=>{}}
    }
   }else{
    if tx.send(Packet::Info(32.)).is_err(){return Ok(());}
    for frame in (((position*44100.)as usize).min(44100*32)..44100*32).step_by(1024){let data=crate::audio::demo_chunk(index,frame,1024);if tx.send(Packet::Samples(data)).is_err(){return Ok(());}}
   }let _=tx.send(Packet::End);Ok(())
  })();if let Err(e)=result{let _=tx.send(Packet::Error(e));}let _=MFShutdown();if com{CoUninitialize();}
 });Stream{rx,pending:Default::default(),eof:false}
}


/// Read both prepared stems on the same frame clock. Bounded queues keep seeks cheap.
pub fn raw(path:PathBuf,frames:u64,position:f32)->Stream{
 let(tx,rx)=mpsc::sync_channel(8);
 thread::spawn(move||{
  use std::io::{Read,Seek,SeekFrom,BufReader};
  let result=(||->Result<(),String>{
   let mut file=BufReader::new(std::fs::File::open(path).map_err(|e|format!("Cannot read karaoke stem: {e}"))?);
   file.seek(SeekFrom::Start(((position.max(0.)as f64*44100.).round()as u64).min(frames)*8)).map_err(|e|e.to_string())?;
   if tx.send(Packet::Info(frames as f32/44100.)).is_err(){return Ok(());}
   let mut bytes=[0u8;8192];loop{
    let mut n=0;while n<bytes.len(){let count=file.read(&mut bytes[n..]).map_err(|e|e.to_string())?;if count==0{break;}n+=count;}
    if n==0{break;}if n%8!=0{return Err("Truncated karaoke stem. Clear generated files and Retry.".into());}
    let samples:Vec<f32>=bytes[..n].chunks_exact(4).map(|b|f32::from_le_bytes(b.try_into().unwrap())).collect();
    if samples.iter().any(|x|!x.is_finite()){return Err("Invalid karaoke samples. Clear generated files and Retry.".into());}
    if tx.send(Packet::Samples(samples)).is_err(){return Ok(());}
   }let _=tx.send(Packet::End);Ok(())
  })();if let Err(e)=result{let _=tx.send(Packet::Error(e));}
 });Stream{rx,pending:Default::default(),eof:false}
}

#[cfg(test)]
mod tests{
 use super::*;use std::{fs::File,io::{Write,Seek,SeekFrom},time::{Duration,Instant}};
 #[test]
 #[ignore="Needs Windows network access: this restricted account returns WinINet 0x80072EE4. Run explicitly on a clean Windows desktop."]
 fn http_audio_decodes_and_cancels_without_affecting_local_playback(){
  use std::{net::TcpListener,io::{Read,Write},sync::{Arc,atomic::{AtomicBool,Ordering}}};
  let listener=TcpListener::bind("127.0.0.1:0").unwrap();let address=listener.local_addr().unwrap();listener.set_nonblocking(true).unwrap();
  let stop=Arc::new(AtomicBool::new(false));let quit=stop.clone();
  let worker=thread::spawn(move||{
   // Original silent MPEG-1 Layer III frames: 128 kbps / 44.1 kHz stereo.
   let mut wav=Vec::new();for _ in 0..100{wav.extend([255,251,144,0]);wav.extend(vec![0u8;413]);}
   while !quit.load(Ordering::Relaxed){
    if let Ok((mut socket,_))=listener.accept(){let _=socket.set_read_timeout(Some(Duration::from_secs(1)));let mut request=[0;4096];let _=socket.read(&mut request);let header=format!("HTTP/1.1 200 OK\r\nContent-Type: audio/mpeg\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",wav.len());let _=socket.write_all(header.as_bytes());if !request.starts_with(b"HEAD"){let _=socket.write_all(&wav);}}
    else{thread::sleep(Duration::from_millis(5));}
   }
  });
  let source=start(Some(format!("http://{address}/original.mp3").into()),0,0.);
  let deadline=Instant::now()+Duration::from_secs(10);loop{assert!(Instant::now()<deadline);match source.rx.recv_timeout(Duration::from_secs(10)).unwrap(){Packet::Samples(v)=>{assert!(!v.is_empty());break;},Packet::Error(e)=>panic!("{e}"),_=>{}}}
  drop(source);stop.store(true,Ordering::Relaxed);worker.join().unwrap();
 }
 #[test]fn corrupt_media_returns_an_actionable_error(){
  let path=std::env::current_dir().unwrap().join("target/corrupt-original.wav");std::fs::write(&path,b"This is not audio").unwrap();let source=start(Some(path),0,0.);
  loop{match source.rx.recv_timeout(Duration::from_secs(5)).unwrap(){Packet::Error(e)=>{assert!(e.contains("Unsupported")||e.contains("no playable audio"));break;},_=>{}}}
 }
 #[test]fn two_hour_file_starts_incrementally_and_seeks_near_end(){
  let path=std::env::current_dir().unwrap().join("target/two-hour-original.wav");
  let rate=8000u32;let bytes=rate*2*7200;let mut f=File::create(&path).unwrap();
  f.write_all(b"RIFF").unwrap();f.write_all(&(36+bytes).to_le_bytes()).unwrap();f.write_all(b"WAVEfmt ").unwrap();f.write_all(&16u32.to_le_bytes()).unwrap();f.write_all(&1u16.to_le_bytes()).unwrap();f.write_all(&1u16.to_le_bytes()).unwrap();f.write_all(&rate.to_le_bytes()).unwrap();f.write_all(&(rate*2).to_le_bytes()).unwrap();f.write_all(&2u16.to_le_bytes()).unwrap();f.write_all(&16u16.to_le_bytes()).unwrap();f.write_all(b"data").unwrap();f.write_all(&bytes.to_le_bytes()).unwrap();f.set_len(bytes as u64+44).unwrap();
  // An original 440 Hz tone in the first and last second; silence between.
  let tone:Vec<u8>=(0..rate).flat_map(|n|(((n as f32*std::f32::consts::TAU*440./rate as f32).sin()*8000.)as i16).to_le_bytes()).collect();
  f.seek(SeekFrom::Start(44)).unwrap();f.write_all(&tone).unwrap();f.seek(SeekFrom::End(-(tone.len()as i64))).unwrap();f.write_all(&tone).unwrap();drop(f);
  let start_time=Instant::now();let a=start(Some(path.clone()),0,0.);
  let info=loop{let p=a.rx.recv_timeout(Duration::from_secs(10)).unwrap();if !matches!(p,Packet::Status(_)){break p;}};match info{Packet::Info(d)=>assert!((d-7200.).abs()<0.1),_=>panic!("Expected duration")}
  match a.rx.recv_timeout(Duration::from_secs(5)).unwrap(){Packet::Samples(v)=>{assert!(v.len()<=2048);assert!(v.iter().any(|v|v.abs()>0.1));},_=>panic!("Expected first audio before EOF")}
  assert!(start_time.elapsed()<Duration::from_secs(10));drop(a);
  let near_end=start(Some(path),0,7199.);
  loop{if matches!(near_end.rx.recv_timeout(Duration::from_secs(5)).unwrap(),Packet::Info(_)){break;}}
  let mut count=0;let mut peak=0f32;
  loop{match near_end.rx.recv_timeout(Duration::from_secs(5)).unwrap(){Packet::Samples(v)=>{count+=v.len();for x in v{peak=peak.max(x.abs());}},Packet::End=>break,Packet::Error(e)=>panic!("{e}"),_=>{}}}
  assert!(count>80000&&count<90000,"{count}");assert!(peak>0.1);
 }
}
