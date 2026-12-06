//! Continuous frame mixer shared by playback and fixture verification.
use crate::stream::{self,Stream,Packet};
use std::path::PathBuf;
#[derive(Clone,Debug,PartialEq)]
pub struct Next{pub path:Option<PathBuf>,pub demo:usize,pub id:usize,pub gain:f32}
pub struct Mixer{
 pub vocals:Option<Stream>,pub vocal_gain:f32,pub current:Stream,pub prepared:Option<(Stream,Next,usize,f32)>,pub position:usize,pub duration:f32,pub gain:f32,pub crossfade:f32,
 pub status:String,pub transition:Option<Next>,pub error:Option<String>,
}
fn fill(stream:&mut Stream,duration:&mut f32,error:&mut Option<String>,status:&mut String){
 while stream.pending.len()<8192&&!stream.eof{
  match stream.rx.try_recv(){
   Ok(Packet::Status(s))=>*status=s,Ok(Packet::Info(d))=>*duration=d,Ok(Packet::Samples(v))=>{stream.pending.extend(v);*status="Playing".into();},
   Ok(Packet::End)=>stream.eof=true,Ok(Packet::Error(e))=>{*error=Some(e);stream.eof=true;},
   Err(std::sync::mpsc::TryRecvError::Disconnected)=>{stream.eof=true;break;},Err(_)=>break
  }
 }
}
impl Mixer{
 pub fn new(path:Option<PathBuf>,demo:usize,position:f32)->Self{Self{vocals:None,vocal_gain:1.,current:stream::start(path,demo,position),prepared:None,position:(position*44100.)as usize,duration:0.,gain:1.,crossfade:0.,status:String::new(),transition:None,error:None}}
 pub fn stems(stems:&crate::karaoke::Stems,position:f32)->Self{
  let mut mix=Self::new(None,0,position);
  mix.current=stream::raw(stems.accompaniment.clone(),stems.frames,position);
  mix.vocals=Some(stream::raw(stems.vocals.clone(),stems.frames,position));
  mix.duration=stems.frames as f32/44100.;mix
 }
 pub fn prepare(&mut self,next:Option<Next>){
  if self.vocals.is_some(){self.prepared=None;return;}
  if self.prepared.as_ref().map(|(_,n,_,_)|n)==next.as_ref(){return;}self.prepared=next.map(|n|(stream::start(n.path.clone(),n.demo,0.),n,0,0.));
 }
 pub fn pump(&mut self){
  if let Some(vocals)=self.vocals.as_mut(){fill(vocals,&mut self.duration,&mut self.error,&mut self.status);}
  fill(&mut self.current,&mut self.duration,&mut self.error,&mut self.status);
  if let Some((stream,_,_,duration))=self.prepared.as_mut(){let mut error=None;fill(stream,duration,&mut error,&mut String::new());if let Some(e)=error{self.error=Some(format!("Next track: {e}"));self.prepared=None;}}
 }
 pub fn ended(&self)->bool{self.current.eof&&self.current.pending.is_empty()&&self.prepared.is_none()}
 pub fn render(&mut self,count:usize)->Vec<f32>{
  self.pump();let mut out=Vec::with_capacity(count);
  while out.len()+2<=count{
   if self.current.pending.len()<2{
    self.pump();
    if self.current.eof&&self.current.pending.is_empty(){
     if self.prepared.as_ref().is_some_and(|(s,_,_,_)|!s.pending.is_empty()){
      let(next,info,position,duration)=self.prepared.take().unwrap();self.current=next;self.position=position;self.duration=duration;self.gain=info.gain;self.transition=Some(info);continue;
     }else{break;}
    }
    if self.current.pending.len()<2{break;}
   }
   if self.vocals.as_ref().is_some_and(|v|v.pending.len()<2){
    self.pump();
    if self.vocals.as_ref().is_some_and(|v|v.pending.len()<2){
     if self.vocals.as_ref().is_some_and(|v|v.eof){self.error=Some("Karaoke stem ended early. Returning to Original.".into());}
     break;
    }
   }
   let mut pair=[self.current.pending.pop_front().unwrap()*self.gain,self.current.pending.pop_front().unwrap()*self.gain];
   if let Some(vocals)=self.vocals.as_mut(){for sample in &mut pair{*sample+=vocals.pending.pop_front().unwrap()*self.vocal_gain*self.gain;}}
   let left=(self.duration*44100.)as usize;let fade=(self.crossfade.clamp(0.,10.)*44100.)as usize;
   if fade>0&&left>self.position&&left-self.position<=fade{
    if let Some((next,info,position,_))=self.prepared.as_mut(){
     if next.pending.len()>=2{let mix=1.-(left-self.position)as f32/fade as f32;for x in &mut pair{*x=*x*(1.-mix)+next.pending.pop_front().unwrap()*info.gain*mix;}*position+=1;}
    }
   }
   out.extend(pair);self.position+=1;
  }out
 }
}
#[cfg(test)]mod tests{
 use super::*;use std::{io::Write,time::{Duration,Instant}};
 fn fixture(name:&str,start:usize,frames:usize)->PathBuf{
  let path=std::env::current_dir().unwrap().join("target").join(name);let mut f=std::fs::File::create(&path).unwrap();let size=(frames*4)as u32;
  for b in [b"RIFF".to_vec(),(36+size).to_le_bytes().to_vec(),b"WAVEfmt ".to_vec(),16u32.to_le_bytes().to_vec(),1u16.to_le_bytes().to_vec(),2u16.to_le_bytes().to_vec(),44100u32.to_le_bytes().to_vec(),176400u32.to_le_bytes().to_vec(),4u16.to_le_bytes().to_vec(),16u16.to_le_bytes().to_vec(),b"data".to_vec(),size.to_le_bytes().to_vec()]{f.write_all(&b).unwrap();}
  for i in start..start+frames{let x=((i as f32*std::f32::consts::TAU*440./44100.).sin()*8000.)as i16;f.write_all(&x.to_le_bytes()).unwrap();f.write_all(&x.to_le_bytes()).unwrap();}path
 }
 #[test]fn continuous_wav_pair_has_no_inserted_or_dropped_frames(){
  let a=fixture("gapless-a.wav",0,22050);let b=fixture("gapless-b.wav",22050,22050);
  let mut m=Mixer::new(Some(a),0,0.);m.prepare(Some(Next{path:Some(b),demo:0,id:1,gain:1.}));
  let mut samples=Vec::new();let deadline=Instant::now()+Duration::from_secs(10);
  while !m.ended()&&Instant::now()<deadline{samples.extend(m.render(2048));std::thread::sleep(Duration::from_millis(1));}
  assert!(m.ended());assert_eq!(samples.len(),88200);
  for (i,pair) in samples.chunks_exact(2).enumerate(){let x=((i as f32*std::f32::consts::TAU*440./44100.).sin()*8000.)as i16 as f32/32768.;assert!((pair[0]-x).abs()<0.0001,"Discontinuity at frame {i}");}
 }
 #[test]fn replay_gain_and_crossfade_mix_frames(){
  fn source(v:f32)->Stream{let(tx,rx)=std::sync::mpsc::channel();drop(tx);Stream{rx,pending:vec![v;8].into(),eof:true}}
  let mut m=Mixer{vocals:None,vocal_gain:1.,current:source(0.5),prepared:Some((source(-0.5),Next{path:None,demo:0,id:1,gain:1.},0,4./44100.)),position:0,duration:4./44100.,gain:0.5,crossfade:4./44100.,status:String::new(),transition:None,error:None};
  let out=m.render(8);assert!((out[0]-0.25).abs()<0.0001);assert!((out[6]+0.3125).abs()<0.0001);
 }
}
