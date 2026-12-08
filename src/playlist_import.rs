//! Staged, read-only playlist import and folder-prefix repair.
use crate::{library,Track,valid_stream};
use std::{fs,path::{Path,PathBuf}};
#[derive(Clone,Copy,Debug,PartialEq,Eq)]
pub enum Status{Resolved,Missing,Unsupported}
pub struct Item{pub track:Track,pub status:Status,pub proposed:Option<PathBuf>}
pub struct Preview{pub name:String,pub items:Vec<Item>,pub replace:bool,pub message:String}
impl Preview{
    pub fn from_tracks(name:String,tracks:Vec<Track>)->Self{Self{name,items:tracks.into_iter().map(|track|{let status=classify(&track);Item{track,status,proposed:None}}).collect(),replace:false,message:String::new()}}
    pub fn read(path:&Path)->Result<Self,String>{
        let mut tracks=Vec::new();parse(path,0,&mut tracks)?;
        Ok(Self::from_tracks(path.file_stem().unwrap_or_default().to_string_lossy().into(),tracks))
    }
    pub fn counts(&self)->(usize,usize,usize){
        (self.items.iter().filter(|e|e.status==Status::Resolved).count(),self.items.iter().filter(|e|e.status==Status::Missing).count(),self.items.iter().filter(|e|e.status==Status::Unsupported).count())
    }
    /// Preview only. Prefix matching is by path components; never a string substring.
    pub fn prefix(&mut self,old:&Path,new:&Path,known:&[library::Entry])->usize{
        let mut count=0;
        for item in &mut self.items{
            item.proposed=None;
            if item.status!=Status::Missing{continue;}
            let Some(path)=&item.track.path else{continue;};
            if let Ok(suffix)=path.strip_prefix(old){
                let candidate=new.join(suffix);
                if verified(path,&candidate,known){item.proposed=Some(candidate);count+=1;}
            }
        }count
    }
    pub fn apply_proposals(&mut self,known:&[library::Entry])->usize{
        let mut n=0;
        for item in &mut self.items{
            if let Some(p)=item.proposed.take(){
                // Check again after the preview; a disconnected candidate must stay missing.
                if item.track.path.as_ref().is_some_and(|old|verified(old,&p,known)){item.track.path=Some(p);item.status=Status::Resolved;n+=1;}
            }
        }n
    }
    pub fn tracks(&self)->Vec<Track>{self.items.iter().filter(|e|e.status!=Status::Unsupported).map(|e|e.track.clone()).collect()}
}
pub fn verified(old:&Path,new:&Path,known:&[library::Entry])->bool{
    if !new.is_file()||!library::is_audio(new){return false;}
    known.iter().find(|e|e.path==old).filter(|e|!e.fingerprint.is_empty()).is_none_or(|e|library::fingerprint(new).is_ok_and(|f|f==e.fingerprint))
}
pub fn classify(track:&Track)->Status{
    let Some(p)=&track.path else{return Status::Resolved;};
    if valid_stream(&p.to_string_lossy()){return Status::Resolved;}
    if !library::is_audio(p)||p.to_string_lossy().contains("://"){return Status::Unsupported;}
    if p.is_file(){Status::Resolved}else{Status::Missing}
}
fn decode(bytes:Vec<u8>)->Result<String,String>{
    if bytes.starts_with(&[255,254])||bytes.starts_with(&[254,255]){
        let little=bytes[0]==255;if bytes.len()%2!=0{return Err("Playlist has incomplete Unicode text.".into());}
        String::from_utf16(&bytes[2..].chunks_exact(2).map(|b|if little{u16::from_le_bytes([b[0],b[1]])}else{u16::from_be_bytes([b[0],b[1]])}).collect::<Vec<_>>()).map_err(|_|"Playlist has invalid Unicode text.".into())
    }else{String::from_utf8(bytes).map(|s|s.trim_start_matches('\u{feff}').to_owned()).map_err(|_|"Save this playlist as UTF-8 (M3U8) or Unicode and try again.".into())}
}
fn parse(path:&Path,depth:usize,tracks:&mut Vec<Track>)->Result<(),String>{
    if depth>4{return Err("Playlist nesting exceeds four levels.".into());}
    if fs::metadata(path).map_err(|e|format!("Cannot open playlist: {e}"))?.len()>16*1024*1024{return Err("Playlist exceeds 16 MB.".into());}
    let text=decode(fs::read(path).map_err(|e|e.to_string())?)?;
    let pls=path.extension().is_some_and(|e|e.eq_ignore_ascii_case("pls"));
    let mut entries=Vec::new();let mut title=None;let mut duration=0.;
    if pls{
        let mut files=std::collections::BTreeMap::<u32,(String,String,f32)>::new();
        for line in text.lines(){
            let Some((key,value))=line.trim().split_once('=')else{continue;};let key=key.to_lowercase();
            for prefix in ["file","title","length"]{
                if let Some(n)=key.strip_prefix(prefix).and_then(|n|n.parse::<u32>().ok()){
                    let row=files.entry(n).or_default();match prefix{"file"=>row.0=value.trim().to_owned(),"title"=>row.1=value.to_owned(),_=>row.2=value.parse::<f32>().unwrap_or(0.).max(0.)}
                }
            }
        }
        entries.extend(files.into_values().filter(|e|!e.0.is_empty()));
    }else{
        for line in text.lines(){
            let line=line.trim();if line.is_empty(){continue;}
            if let Some(info)=line.strip_prefix("#EXTINF:"){if let Some((d,t))=info.split_once(','){title=Some(t.to_owned());duration=d.parse::<f32>().unwrap_or(0.).max(0.);}continue;}
            if line.starts_with('#'){continue;}
            entries.push((line.trim_matches('"').to_owned(),title.take().unwrap_or_default(),duration));duration=0.;
        }
    }
    for(item,title,duration)in entries{
        if tracks.len()>=100_000{return Err("Playlist exceeds 100,000 entries.".into());}
        let p=PathBuf::from(&item);
        let p=if item.contains("://")||p.is_absolute(){p}else{path.parent().unwrap_or(Path::new(".")).join(p)};
        if !item.contains("://")&&p.is_file()&&p.extension().is_some_and(|s|["m3u","m3u8","pls"].iter().any(|e|s.eq_ignore_ascii_case(e))){parse(&p,depth+1,tracks)?;continue;}
        let title=if title.is_empty(){if item.contains("://"){item.clone()}else{p.file_stem().unwrap_or_default().to_string_lossy().into()}}else{title};
        tracks.push(Track{path:Some(p),title,duration:if duration.is_finite(){duration}else{0.},demo:0});
    }Ok(())
}
#[cfg(test)]
mod tests{
    use super::*;
    fn dir()->PathBuf{let p=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join(format!("playlist-import-test-{}",std::process::id()));fs::create_dir_all(&p).unwrap();p}
    #[test]fn unicode_order_duplicates_status_and_prefix_are_staged(){
        let p=dir();let song=p.join("أغنية.wav");fs::write(&song,b"fixture").unwrap();let list=p.join("import.m3u8");
        fs::write(&list,"\u{feff}#EXTM3U\nأغنية.wav\nold/a.wav\nأغنية.wav\nhttps://radio.example/live\nftp://bad/file.mp3\nreadme.txt\n").unwrap();
        let mut preview=Preview::read(&list).unwrap();assert_eq!(preview.counts(),(3,1,2));assert_eq!(preview.tracks().len(),4);assert_eq!(preview.tracks()[0].path,preview.tracks()[2].path);
        let replacement=p.join("new");fs::create_dir_all(&replacement).unwrap();fs::write(replacement.join("a.wav"),b"new").unwrap();
        assert_eq!(preview.prefix(&p.join("old"),&replacement,&[]),1);assert_eq!(preview.counts().1,1);
        let known=vec![library::Entry{path:p.join("old/a.wav"),fingerprint:"wrong".into(),..Default::default()}];
        assert_eq!(preview.prefix(&p.join("old"),&replacement,&known),0);
        preview.prefix(&p.join("old"),&replacement,&[]);assert_eq!(preview.apply_proposals(&[]),1);assert_eq!(preview.counts().1,0);
    }
    #[test]fn pls_numeric_order_and_absolute_paths(){
        let p=dir();let list=p.join("numeric.pls");fs::write(&list,"[playlist]\nFile10=C:\\Music\\ten.mp3\nTitle10=Ten\nFile2=two.mp3\nFile1=https://radio.example/live\n").unwrap();
        let preview=Preview::read(&list).unwrap();assert_eq!(preview.items.len(),3);assert!(preview.items[0].track.path.as_ref().unwrap().to_string_lossy().starts_with("https:"));assert_eq!(preview.items[2].track.path.as_ref().unwrap(),Path::new(r"C:\Music\ten.mp3"));
    }
}
