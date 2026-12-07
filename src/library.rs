//! Read-only local collection indexing. Audio is never moved or modified.
use std::{path::{Path,PathBuf},io::Read,sync::mpsc,thread};
use serde::{Serialize,Deserialize};
use windows::{core::PCWSTR,Win32::{Foundation::*,System::{Com::*,Com::StructuredStorage::*},UI::Shell::PropertiesSystem::*}};
#[derive(Clone,Default,Serialize,Deserialize)]
#[serde(default)]
pub struct Entry{pub path:PathBuf,pub title:String,pub artist:String,pub album:String,pub genre:String,pub number:u32,pub duration:f32,pub fingerprint:String,pub missing:bool,pub artwork:Option<PathBuf>,pub track_gain:Option<f32>,pub album_gain:Option<f32>}
pub struct Scan{pub entries:Vec<Entry>,pub warnings:Vec<String>}
pub fn is_audio(path:&Path)->bool{path.extension().and_then(|s|s.to_str()).is_some_and(|s|["mp3","wav","flac","m4a","aac","wma","aiff","aif","ogg"].contains(&s.to_lowercase().as_str()))}
pub fn fingerprint(path:&Path)->std::io::Result<String>{
 let mut f=std::fs::File::open(path)?;let len=f.metadata()?.len();let mut hash=14695981039346656037u64;
 let mut buf=vec![0;65536];loop{let n=f.read(&mut buf)?;if n==0{break;}for b in &buf[..n]{hash=(hash^*b as u64).wrapping_mul(1099511628211);}}
 Ok(format!("{len:x}-{hash:x}"))
}
unsafe fn property(store:&IPropertyStore,name:&str)->Option<PROPVARIANT>{let w:Vec<u16>=name.encode_utf16().chain(Some(0)).collect();let mut key=PROPERTYKEY::default();PSGetPropertyKeyFromName(PCWSTR(w.as_ptr()),&mut key).ok()?;store.GetValue(&key).ok()}
pub(crate) unsafe fn text(store:&IPropertyStore,name:&str)->String{
 let Some(mut v)=property(store,name)else{return String::new()};
 let result=PropVariantToStringAlloc(&v).or_else(|_|PropVariantGetStringElem(&v,0)).ok().map(|p|{let s=p.to_string().unwrap_or_default();CoTaskMemFree(Some(p.0 as _));s}).unwrap_or_default();let _=PropVariantClear(&mut v);result
}
pub(crate) unsafe fn number(store:&IPropertyStore,name:&str)->u64{let Some(mut v)=property(store,name)else{return 0};let n=PropVariantToUInt64(&v).unwrap_or(0);let _=PropVariantClear(&mut v);n}
pub fn read(path:&Path,cache:&Path)->Entry{
 let mut e=Entry{path:path.to_owned(),title:path.file_stem().unwrap_or_default().to_string_lossy().into_owned(),..Default::default()};
 e.fingerprint=fingerprint(path).unwrap_or_default();
 unsafe{
  let w:Vec<u16>=path.to_string_lossy().encode_utf16().chain(Some(0)).collect();
  if let Ok(store)=SHGetPropertyStoreFromParsingName::<_,_,IPropertyStore>(PCWSTR(w.as_ptr()),None,GPS_DEFAULT){
   let title=text(&store,"System.Title");if !title.is_empty(){e.title=title;}
   e.artist=text(&store,"System.Music.Artist");e.album=text(&store,"System.Music.AlbumTitle");e.genre=text(&store,"System.Music.Genre");e.number=number(&store,"System.Music.TrackNumber")as u32;e.duration=number(&store,"System.Media.Duration")as f32/10_000_000.;
  }
 }
 if let Ok(mut f)=std::fs::File::open(path){let mut bytes=Vec::new();let _=f.by_ref().take(16*1024*1024).read_to_end(&mut bytes);let art=tags(&bytes,&mut e);if let Some(data)=art{
  let _=std::fs::create_dir_all(cache);let raw=cache.join(format!("{}.art",e.fingerprint));let png=cache.join(format!("{}.png",e.fingerprint));
  if !png.exists()&&std::fs::write(&raw,data).is_ok(){let _=convert_art(&raw,&png);let _=std::fs::remove_file(&raw);}
  if png.exists(){e.artwork=Some(png);}
 }}
 e
}
fn synchsafe(b:&[u8])->usize{b.iter().fold(0,|n,b|(n<<7)|(*b as usize&127))}
fn tag_text(b:&[u8])->String{
 if b.is_empty(){return String::new()}match b[0]{
  1|2=>{let b=&b[1..];let le=b.starts_with(&[255,254]);String::from_utf16_lossy(&b.chunks_exact(2).map(|p|if le{u16::from_le_bytes([p[0],p[1]])}else{u16::from_be_bytes([p[0],p[1]])}).filter(|n|*n!=0xfeff).collect::<Vec<_>>())},
  0=>b[1..].iter().map(|b|*b as char).collect(),_=>String::from_utf8_lossy(&b[1..]).into_owned()
 }.trim_matches('\0').to_string()
}
fn gain(e:&mut Entry,key:&str,value:&str){let g=value.trim().split_whitespace().next().and_then(|v|v.parse::<f32>().ok()).filter(|v|v.is_finite()).map(|v|v.clamp(-60.,30.));match key.to_uppercase().as_str(){"REPLAYGAIN_TRACK_GAIN"=>e.track_gain=g,"REPLAYGAIN_ALBUM_GAIN"=>e.album_gain=g,_=>{}}}
/// Bounded ID3v2 and FLAC artwork/ReplayGain parser; Windows handles the other tags.
fn tags(data:&[u8],e:&mut Entry)->Option<Vec<u8>>{
 let mut art=None;
 if data.starts_with(b"ID3")&&data.len()>=10{
  let version=data[3];let end=(10+synchsafe(&data[6..10])).min(data.len());let mut i=10;
  if data[5]&0x40!=0&&i+4<=end{let n=if version==4{synchsafe(&data[i..i+4])}else{u32::from_be_bytes(data[i..i+4].try_into().unwrap())as usize+4};i+=n;}
  while i+10<=end{let id=&data[i..i+4];let n=if version==4{synchsafe(&data[i+4..i+8])}else{u32::from_be_bytes(data[i+4..i+8].try_into().unwrap())as usize};if n==0||i+10+n>end{break;}let b=&data[i+10..i+10+n];
   match id{
    b"TIT2"=>e.title=tag_text(b),b"TPE1"=>e.artist=tag_text(b),b"TALB"=>e.album=tag_text(b),b"TCON"=>e.genre=tag_text(b),
    b"TRCK"=>e.number=tag_text(b).split('/').next().unwrap_or("").parse().unwrap_or(0),
    b"TXXX"=>{let s=tag_text(b);if let Some((k,v))=s.split_once('\0'){gain(e,k,v);}},
    b"APIC"=>{if b.len()>4{if let Some(mime_end)=b[1..].iter().position(|b|*b==0){let mut j=mime_end+3;if j<b.len(){if b[0]==1||b[0]==2{while j+1<b.len()&&b[j..j+2]!=[0,0]{j+=2;}j+=2;}else{while j<b.len()&&b[j]!=0{j+=1;}j+=1;}if j<b.len(){art=Some(b[j..].to_vec());}}}}},
    _=>{}
   }i+=10+n;
  }
 }else if data.starts_with(b"fLaC"){
  let mut i=4;while i+4<=data.len(){let kind=data[i]&127;let last=data[i]&128!=0;let n=((data[i+1]as usize)<<16)|((data[i+2]as usize)<<8)|data[i+3]as usize;i+=4;if i+n>data.len(){break;}let b=&data[i..i+n];
   if kind==6{let mut j=4;for _ in 0..2{if j+4>b.len(){break;}let n=u32::from_be_bytes(b[j..j+4].try_into().unwrap())as usize;j+=4+n;}j+=16;if j+4<=b.len(){let n=u32::from_be_bytes(b[j..j+4].try_into().unwrap())as usize;j+=4;if j+n<=b.len(){art=Some(b[j..j+n].to_vec());}}}
   if kind==4&&b.len()>=8{let mut j=4+u32::from_le_bytes(b[..4].try_into().unwrap())as usize;if j+4<=b.len(){let count=u32::from_le_bytes(b[j..j+4].try_into().unwrap()).min(4096);j+=4;for _ in 0..count{if j+4>b.len(){break;}let n=u32::from_le_bytes(b[j..j+4].try_into().unwrap())as usize;j+=4;if j+n>b.len(){break;}if let Ok(s)=std::str::from_utf8(&b[j..j+n]){if let Some((k,v))=s.split_once('='){gain(e,k,v);}}j+=n;}}}
   i+=n;if last{break;}
  }
 }art
}
fn convert_art(raw:&Path,png:&Path)->Result<(),String>{unsafe{
 use windows::Win32::Graphics::Imaging::*;
 let factory:IWICImagingFactory=CoCreateInstance(&CLSID_WICImagingFactory,None,CLSCTX_INPROC_SERVER).map_err(|e|e.to_string())?;
 let w:Vec<u16>=raw.to_string_lossy().encode_utf16().chain(Some(0)).collect();
 let decoder=factory.CreateDecoderFromFilename(PCWSTR(w.as_ptr()),None,GENERIC_READ,WICDecodeMetadataCacheOnLoad).map_err(|e|e.to_string())?;
 let frame=decoder.GetFrame(0).map_err(|e|e.to_string())?;let(mut width,mut height)=(0,0);frame.GetSize(&mut width,&mut height).map_err(|e|e.to_string())?;
 if width==0||height==0||width>4096||height>4096{return Err("Artwork exceeds 4096 pixels".into());}
 let converter=factory.CreateFormatConverter().map_err(|e|e.to_string())?;converter.Initialize(&frame,&GUID_WICPixelFormat32bppRGBA,WICBitmapDitherTypeNone,None,0.,WICBitmapPaletteTypeCustom).map_err(|e|e.to_string())?;
 let mut pixels=vec![0;width as usize*height as usize*4];converter.CopyPixels(std::ptr::null(),width*4,&mut pixels).map_err(|e|e.to_string())?;
 image::save_buffer(png,&pixels,width,height,image::ColorType::Rgba8).map_err(|e|e.to_string())
}}
pub fn scan(folders:Vec<PathBuf>,cache:PathBuf)->mpsc::Receiver<Scan>{
 let(tx,rx)=mpsc::channel();thread::spawn(move||unsafe{
  let com=CoInitializeEx(None,COINIT_MULTITHREADED).is_ok();let mut result=Scan{entries:Vec::new(),warnings:Vec::new()};let mut seen=std::collections::HashSet::new();let mut stack=folders;
  while let Some(dir)=stack.pop(){if dir.is_file(){if is_audio(&dir){result.entries.push(read(&dir,&cache));}continue;}let Ok(canonical)=dir.canonicalize()else{result.warnings.push(format!("Folder unavailable: {}",dir.display()));continue};if !seen.insert(canonical){continue;}
   match std::fs::read_dir(&dir){Ok(files)=>for file in files{match file{Ok(file)=>{let p=file.path();let Ok(ty)=file.file_type()else{continue};if ty.is_symlink(){continue;}if ty.is_dir(){stack.push(p);}else if is_audio(&p){result.entries.push(read(&p,&cache));}},Err(e)=>result.warnings.push(e.to_string())}},Err(e)=>result.warnings.push(format!("{}: {e}",dir.display()))}
  }
  result.entries.sort_by(|a,b|a.path.cmp(&b.path));let _=tx.send(result);if com{CoUninitialize();}
 });rx
}
/// Only unique content matches are automatically relinked; ambiguous copies remain missing.
pub fn reconcile(old:&mut Vec<Entry>,found:Vec<Entry>)->Vec<(PathBuf,PathBuf)>{
 let mut counts=std::collections::HashMap::new();for e in &found{*counts.entry(e.fingerprint.clone()).or_insert(0usize)+=1;}
 let mut moves=Vec::new();for e in old.iter_mut(){e.missing=!e.path.exists();}
 for e in found{
  if let Some(existing)=old.iter_mut().find(|v|v.path==e.path){*existing=e;continue;}
  let candidates:Vec<usize>=old.iter().enumerate().filter(|(_,v)|v.missing&&!e.fingerprint.is_empty()&&v.fingerprint==e.fingerprint).map(|(i,_)|i).collect();
  if candidates.len()==1&&counts.get(&e.fingerprint)==Some(&1){let i=candidates[0];moves.push((old[i].path.clone(),e.path.clone()));old[i]=e;}else{old.push(e);}
 }moves
}
#[cfg(test)]mod tests{
 use super::*;
 #[test]fn tags_and_gain(){let mut e=Entry::default();let title=b"\x03Original title";let mut d=b"ID3\x03\0\0\0\0\0\x19TIT2\0\0\0\x0f\0\0".to_vec();d.extend_from_slice(title);tags(&d,&mut e);assert_eq!(e.title,"Original title");gain(&mut e,"REPLAYGAIN_TRACK_GAIN","-6.5 dB");assert_eq!(e.track_gain,Some(-6.5));}
 #[test]fn duplicate_content_does_not_guess_a_relocation(){let mut old=vec![Entry{path:"missing.wav".into(),fingerprint:"same".into(),..Default::default()}];let found=vec![Entry{path:"copy-a.wav".into(),fingerprint:"same".into(),..Default::default()},Entry{path:"copy-b.wav".into(),fingerprint:"same".into(),..Default::default()}];assert!(reconcile(&mut old,found).is_empty());assert_eq!(old.len(),3);assert!(old[0].missing);}
 #[test]fn moved_content_keeps_identity(){let mut old=vec![Entry{path:"missing-old.wav".into(),fingerprint:"same".into(),..Default::default()}];let found=Entry{path:"moved.wav".into(),fingerprint:"same".into(),title:"Restored".into(),..Default::default()};let moves=reconcile(&mut old,vec![found]);assert_eq!(old.len(),1);assert_eq!(moves.len(),1);assert_eq!(old[0].title,"Restored");}
}
