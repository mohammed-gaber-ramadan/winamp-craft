//! Versioned, rebuildable collection journal. Preferences never contain the large index.
use crate::library::{self, Entry};
use serde::{Deserialize, Serialize};
use std::{collections::{BTreeMap, HashMap, HashSet}, fs::{self, OpenOptions}, io::{Read, Write}, path::{Path, PathBuf}, sync::{Arc, atomic::{AtomicUsize, Ordering}, mpsc}, thread, time::{Duration, SystemTime, UNIX_EPOCH}};

const VERSION:u32=1;
#[derive(Serialize,Deserialize)]
struct Transaction { version:u32, entries:Vec<Entry>, remove:Vec<PathBuf>,#[serde(default)] moves:Vec<(PathBuf,PathBuf)> }
fn err(e:impl std::fmt::Display)->String {e.to_string()}
fn encoded(entries:Vec<Entry>,remove:Vec<PathBuf>,moves:Vec<(PathBuf,PathBuf)>)->Result<Vec<u8>,String>{
    let mut bytes=serde_json::to_vec(&Transaction{version:VERSION,entries,remove,moves}).map_err(err)?;
    bytes.push(b'\n'); Ok(bytes)
}
pub fn index_path(settings:&Path)->PathBuf {settings.with_file_name("library-v1.jsonl")}
/// Only complete, valid transactions count. A torn final append is discarded before retry.
pub fn load(path:&Path)->Result<Vec<Entry>,String>{
    let bytes=fs::read(path).map_err(err)?;
    let mut map=BTreeMap::new();let mut offset=0;
    for line in bytes.split_inclusive(|b|*b==b'\n'){
        if !line.ends_with(b"\n"){break;}
        let tx:Transaction=serde_json::from_slice(line).map_err(|e|format!("Library index damaged: {e}"))?;
        if tx.version!=VERSION{return Err("Library index requires a different player version.".into());}
        for p in tx.remove {map.remove(&p);}
        for e in tx.entries {map.insert(e.path.clone(),e);}
        offset+=line.len();
    }
    if offset==0{return Err("Library index has no complete migration. Original settings retained.".into());}
    Ok(map.into_values().collect())
}
pub fn replace(path:&Path,entries:&[Entry])->Result<(),String>{
    fs::create_dir_all(path.parent().ok_or("Index has no parent folder")?).map_err(err)?;
    let tmp=path.with_extension("migration.tmp");
    let mut file=fs::File::create(&tmp).map_err(err)?;
    file.write_all(&encoded(entries.to_vec(),Vec::new(),aliases(path).unwrap_or_default().into_iter().collect())?).map_err(err)?;file.sync_all().map_err(err)?;
    fs::rename(&tmp,path).map_err(err)
}
/// Migration is committed before settings may omit their legacy library. Preserve exact source bytes.
pub fn migrate(settings:&Path,seed:&[Entry])->Result<Vec<Entry>,String>{
    let path=index_path(settings);
    if path.exists(){return load(&path);}
    fs::create_dir_all(settings.parent().ok_or("Settings have no parent")?).map_err(err)?;
    if settings.exists(){
        let backup=settings.with_file_name("settings.before-v0.5.0.json");
        if !backup.exists(){
            let temp=backup.with_extension("copy.tmp");let mut f=fs::File::create(&temp).map_err(err)?;
            f.write_all(&fs::read(settings).map_err(err)?).map_err(err)?;f.sync_all().map_err(err)?;drop(f);
            fs::rename(temp,&backup).map_err(|e|format!("Cannot preserve settings before migration: {e}"))?;
        }
    }
    replace(&path,seed)?;load(&path)
}
pub fn aliases(path:&Path)->Result<HashMap<PathBuf,PathBuf>,String>{
    let bytes=fs::read(path).map_err(err)?;let mut aliases=HashMap::new();
    for line in bytes.split_inclusive(|b|*b==b'\n'){
        if !line.ends_with(b"\n"){break;}
        let tx:Transaction=serde_json::from_slice(line).map_err(err)?;
        if tx.version!=VERSION{return Err("Unknown library version".into());}
        for(old,new)in tx.moves{
            for target in aliases.values_mut(){if *target==old{*target=new.clone();}}
            aliases.insert(old,new);
        }
    }Ok(aliases)
}
#[cfg(test)]
pub fn append(path:&Path,old:&[Entry],new:&[Entry])->Result<(),String>{append_moves(path,old,new,&[])}
fn append_moves(path:&Path,old:&[Entry],new:&[Entry],moves:&[(PathBuf,PathBuf)])->Result<(),String>{
    let previous:HashMap<_,_>=old.iter().map(|e|(&e.path,e)).collect();
    let next:HashSet<_>=new.iter().map(|e|&e.path).collect();
    let remove=old.iter().filter(|e|!next.contains(&e.path)).map(|e|e.path.clone()).collect::<Vec<_>>();
    let changed=new.iter().filter(|e|previous.get(&e.path).is_none_or(|p|serde_json::to_vec(*p).ok()!=serde_json::to_vec(*e).ok())).cloned().collect::<Vec<_>>();
    if changed.is_empty()&&remove.is_empty()&&moves.is_empty(){return Ok(());}
    let mut f=OpenOptions::new().read(true).write(true).open(path).map_err(err)?;
    // Validate before writing; never overwrite a corrupt or newer index.
    load(path)?;
    let mut bytes=Vec::new();f.read_to_end(&mut bytes).map_err(err)?;
    let valid=bytes.iter().rposition(|b|*b==b'\n').map(|i|i+1).unwrap_or(0);
    f.set_len(valid as u64).map_err(err)?;drop(f);
    let mut f=OpenOptions::new().append(true).open(path).map_err(err)?;
    f.write_all(&encoded(changed,remove,moves.to_vec())?).map_err(err)?;f.sync_all().map_err(err)?;
    let compact=f.metadata().map_err(err)?.len()>64*1024*1024;drop(f);if compact{replace(path,new)?;}Ok(())
}
#[derive(Clone,Debug,PartialEq,Eq,PartialOrd,Ord)]
pub struct Album(pub String,pub String);
pub fn album(e:&Entry)->Album {Album(e.album.clone(),if e.album_artist.is_empty(){e.artist.clone()}else{e.album_artist.clone()})}
pub fn album_order(a:&Entry,b:&Entry)->std::cmp::Ordering{
    (a.disc.max(1),if a.number==0{u32::MAX}else{a.number},&a.path).cmp(&(b.disc.max(1),if b.number==0{u32::MAX}else{b.number},&b.path))
}
#[derive(Default)]
pub struct Search { pub text:Vec<String>,pub albums:BTreeMap<Album,Vec<usize>>,pub artists:BTreeMap<String,Vec<usize>>,pub genres:BTreeMap<String,Vec<usize>>,pub folders:BTreeMap<String,Vec<usize>> }
impl Search{
    pub fn new(entries:&[Entry])->Self{
        let mut s=Self::default();
        for(i,e)in entries.iter().enumerate(){
            s.text.push(format!("{} {} {} {} {} {}",e.title,e.artist,e.album,e.album_artist,e.genre,e.path.display()).to_lowercase());
            s.albums.entry(album(e)).or_default().push(i);
            s.artists.entry(e.artist.clone()).or_default().push(i);
            s.genres.entry(e.genre.clone()).or_default().push(i);
            s.folders.entry(e.path.parent().unwrap_or(Path::new("")).display().to_string()).or_default().push(i);
        }
        for items in s.albums.values_mut(){items.sort_by(|a,b|album_order(&entries[*a],&entries[*b]));}
        s
    }
    pub fn query(&self,query:&str,group:Option<&[usize]>)->Vec<usize>{
        let q=query.to_lowercase();let words=q.split_whitespace().collect::<Vec<_>>();
        let matches=|i:usize|words.iter().all(|w|self.text[i].contains(w));
        match group{Some(g)=>g.iter().copied().filter(|i|matches(*i)).collect(),None=>(0..self.text.len()).filter(|i|matches(*i)).collect()}
    }
}
pub struct ResultSet {pub entries:Vec<Entry>,pub moves:Vec<(PathBuf,PathBuf)>,pub warnings:Vec<String>,pub search:Search,pub reread:usize,pub persisted:bool}
pub struct Job {pub rx:mpsc::Receiver<ResultSet>,pub progress:Arc<AtomicUsize>}
fn stamp(path:&Path)->Option<(u64,u128)>{
    let m=fs::metadata(path).ok()?;Some((m.len(),m.modified().ok()?.duration_since(UNIX_EPOCH).ok()?.as_nanos()))
}
/// Reconcile in the worker, including missing checks and search preparation. No media writes.
pub fn scan(roots:Vec<PathBuf>,extra:Vec<PathBuf>,old:Vec<Entry>,cache:PathBuf,index:Option<PathBuf>,rebuild:bool)->Job {
    let(tx,rx)=mpsc::channel();let progress=Arc::new(AtomicUsize::new(0));let count=progress.clone();
    thread::spawn(move||{
        use windows::Win32::System::Com::*;
        let com=unsafe{CoInitializeEx(None,COINIT_MULTITHREADED).is_ok()};
        let previous:HashMap<_,_>=old.iter().map(|e|(e.path.clone(),e)).collect();
        let offline=roots.iter().filter(|p|!p.is_dir()).cloned().collect::<Vec<_>>();
        let mut stack=roots;stack.extend(extra);
        // Existing manually opened files stay indexed alongside configured roots.
        stack.extend(old.iter().map(|e|e.path.clone()));
        let mut seen=HashSet::new();let mut found=HashSet::new();let mut entries=Vec::new();let mut warnings=Vec::new();let mut reread=0;
        while let Some(p)=stack.pop(){
            if p.is_file(){
                if !library::is_audio(&p)||!found.insert(p.canonicalize().unwrap_or(p.clone()).to_string_lossy().to_lowercase()){continue;}
                let Some((len,modified))=stamp(&p)else{continue;};
                let e=match previous.get(&p).filter(|e|!rebuild&&!e.fingerprint.is_empty()&&e.file_size==len&&e.modified_ns==modified){
                    Some(e)=>{let mut e=(*e).clone();e.missing=false;e},
                    None=>{reread+=1;library::read(&p,&cache)}
                };
                entries.push(e);count.fetch_add(1,Ordering::Relaxed);
            }else{
                let Ok(canonical)=p.canonicalize()else{if !previous.contains_key(&p){warnings.push(format!("Folder unavailable: {}",p.display()));}continue;};
                if !seen.insert(canonical){continue;}
                match fs::read_dir(&p){
                    Ok(files)=>for f in files.flatten(){if f.file_type().is_ok_and(|t|!t.is_symlink()){stack.push(f.path());}},
                    Err(e)=>warnings.push(format!("{}: {e}",p.display()))
                }
            }
        }
        // Linear path/identity reconciliation, with both old and new ambiguity checked.
        let mut by_path:HashMap<PathBuf,Entry>=entries.into_iter().map(|e|(e.path.clone(),e)).collect();
        let mut new_fp:HashMap<String,Vec<PathBuf>>=HashMap::new();
        for e in by_path.values(){if !previous.contains_key(&e.path)&&!e.fingerprint.is_empty(){new_fp.entry(e.fingerprint.clone()).or_default().push(e.path.clone());}}
        let mut old_fp:HashMap<String,usize>=HashMap::new();
        for e in &old{if !by_path.contains_key(&e.path)&&!e.fingerprint.is_empty(){*old_fp.entry(e.fingerprint.clone()).or_default()+=1;}}
        let mut moves=Vec::new();
        for original in &old{
            if by_path.contains_key(&original.path){continue;}
            if old_fp.get(&original.fingerprint)==Some(&1){
                if let Some(paths)=new_fp.get(&original.fingerprint).filter(|v|v.len()==1){
                    // A disconnected root retains its references until it returns.
                    if !offline.iter().any(|p|original.path.starts_with(p)){moves.push((original.path.clone(),paths[0].clone()));continue;}
                }
            }
            let mut e=original.clone();e.missing=true;by_path.insert(e.path.clone(),e);
        }
        let mut entries=by_path.into_values().collect::<Vec<_>>();entries.sort_by(|a,b|a.path.cmp(&b.path));
        let persistent=index.is_some();
        if let Some(p)=index{
            let result=if rebuild{replace(&p,&entries)}else{load(&p).and_then(|previous|append_moves(&p,&previous,&entries,&moves))};
            if let Err(e)=result{
                warnings.push(format!("Library save failed; previous index retained: {e}"));
                let search=Search::new(&old);let _=tx.send(ResultSet{entries:old,moves:Vec::new(),warnings,search,reread,persisted:false});
                if com{unsafe{CoUninitialize();}}return;
            }
        }
        let search=Search::new(&entries);let _=tx.send(ResultSet{entries,moves,warnings,search,reread,persisted:persistent});
        if com{unsafe{CoUninitialize();}}
    });Job{rx,progress}
}

/// Windows recursive notifications are coalesced by the UI before launching a scan.
pub struct Watch { handles:Vec<windows::Win32::Foundation::HANDLE>, roots:Vec<PathBuf>, online:Vec<bool>, checked:std::time::Instant }
impl Default for Watch{fn default()->Self{Self{handles:Vec::new(),roots:Vec::new(),online:Vec::new(),checked:std::time::Instant::now()}}}
impl Drop for Watch{fn drop(&mut self){self.close();}}
impl Watch{
    fn close(&mut self){for h in self.handles.drain(..){unsafe{let _=windows::Win32::Storage::FileSystem::FindCloseChangeNotification(h);}}}
    pub fn configure(&mut self,roots:&[PathBuf]){
        self.close();self.roots=roots.to_vec();self.online=roots.iter().map(|p|!p.to_string_lossy().starts_with(r"\\")&&p.is_dir()).collect();self.checked=std::time::Instant::now();
        for p in roots{
            // Watching UNC/network roots is deliberately manual refresh in v0.5.
            if p.to_string_lossy().starts_with(r"\\"){continue;}
            let w=p.as_os_str().to_string_lossy().encode_utf16().chain(Some(0)).collect::<Vec<_>>();
            use windows::{core::PCWSTR,Win32::Storage::FileSystem::*};
            if let Ok(h)=unsafe{FindFirstChangeNotificationW(PCWSTR(w.as_ptr()),true,FILE_NOTIFY_CHANGE_FILE_NAME|FILE_NOTIFY_CHANGE_DIR_NAME|FILE_NOTIFY_CHANGE_LAST_WRITE|FILE_NOTIFY_CHANGE_SIZE)}{self.handles.push(h);}
        }
    }
    pub fn changed(&mut self)->bool{
        let mut changed=false;
        for h in &self.handles{
            if unsafe{windows::Win32::System::Threading::WaitForSingleObject(*h,0)}==windows::Win32::Foundation::WAIT_OBJECT_0{
                changed=true;unsafe{let _=windows::Win32::Storage::FileSystem::FindNextChangeNotification(*h);}
            }
        }
        if self.checked.elapsed()>Duration::from_secs(2){
            self.checked=std::time::Instant::now();let online=self.roots.iter().map(|p|!p.to_string_lossy().starts_with(r"\\")&&p.is_dir()).collect::<Vec<_>>();
            if online!=self.online{let roots=self.roots.clone();self.configure(&roots);changed=true;}
        }
        changed
    }
}

pub fn benchmark(path:&Path)->Result<(),String>{
    use std::time::Instant;
    let entries=(0..50_000).map(|i|Entry{path:format!("C:/Music/أغاني/{i:05}.mp3").into(),title:format!("Song أغنية {i}"),artist:format!("Artist {}",i%101),album:format!("Album {}",i%501),album_artist:format!("Artist {}",i%101),disc:1+(i%2),number:i%20,artwork:(i%4==0).then(||PathBuf::from("fixture-cover.png")),..Default::default()}).collect::<Vec<_>>();
    let build=Instant::now();let search=Search::new(&entries);let build_ms=build.elapsed().as_secs_f64()*1000.;
    let queries=(0..30).map(|i|match i%5{0=>format!("song {}",i*119),1=>format!("artist {}",i),2=>"أغنية".into(),3=>format!("album {}",i),_=>format!("{:05}.mp3",i*911)}).collect::<Vec<_>>();
    let _=search.query("warm",None);let mut cached=Vec::new();let mut legacy=Vec::new();
    for q in &queries{
        let now=Instant::now();std::hint::black_box(search.query(q,None));cached.push(now.elapsed().as_secs_f64()*1000.);
        let now=Instant::now();std::hint::black_box(entries.iter().filter(|e|format!("{} {} {} {}",e.title,e.artist,e.album,e.genre).to_lowercase().contains(q)).count());legacy.push(now.elapsed().as_secs_f64()*1000.);
    }
    cached.sort_by(f64::total_cmp);legacy.sort_by(f64::total_cmp);
    let report=serde_json::json!({"tracks":entries.len(),"queries":queries.len(),"index_build_ms":build_ms,"cached_search_p95_ms":cached[28],"reconstructed_v042_search_p95_ms":legacy[28],"scope":"In-memory search only; excludes physical scan, native edit Apply, UI scheduling, visible frame and audible playback. Does not establish the 200 ms input-to-visible gate.","timestamp":SystemTime::now().duration_since(UNIX_EPOCH).map_err(err)?.as_secs()});
    fs::write(path,serde_json::to_vec_pretty(&report).map_err(err)?).map_err(err)
}

#[cfg(test)]
mod tests{
    use super::*;
    fn fixture(name:&str)->PathBuf{let p=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join(format!("collection-test-{name}-{}",std::process::id()));let _=fs::remove_dir_all(&p);fs::create_dir_all(&p).unwrap();p}
    #[test]fn migration_and_torn_append_preserve_source_and_retry(){
        let p=fixture("migration");let settings=p.join("settings.json");fs::write(&settings,b"{\"library\":[],\"theme\":7}").unwrap();
        let e=Entry{path:p.join("أغنية.mp3"),title:"أغنية".into(),..Default::default()};
        assert_eq!(migrate(&settings,&[e.clone()]).unwrap().len(),1);
        assert_eq!(fs::read(settings.with_file_name("settings.before-v0.5.0.json")).unwrap(),fs::read(&settings).unwrap());
        let index=index_path(&settings);OpenOptions::new().append(true).open(&index).unwrap().write_all(b"{\"interrupted").unwrap();
        assert_eq!(load(&index).unwrap().len(),1);
        let mut updated=e.clone();updated.title="New".into();append(&index,&[e],&[updated]).unwrap();
        assert_eq!(load(&index).unwrap()[0].title,"New");
        assert_eq!(migrate(&settings,&[]).unwrap().len(),1);
        fs::write(&index,b"{\"version\":99,\"entries\":[],\"remove\":[]}\n").unwrap();assert!(load(&index).is_err());
        assert_eq!(fs::read(&settings).unwrap(),b"{\"library\":[],\"theme\":7}");
    }
    #[test]fn relink_is_durable_before_settings_save_and_survives_compaction(){
        let p=fixture("alias");let path=p.join("library.jsonl");
        let a=Entry{path:p.join("old.wav"),fingerprint:"same".into(),..Default::default()};
        let mut b=a.clone();b.path=p.join("new.wav");replace(&path,&[a.clone()]).unwrap();
        append_moves(&path,&[a.clone()],&[b.clone()],&[(a.path.clone(),b.path.clone())]).unwrap();
        assert_eq!(aliases(&path).unwrap()[&a.path],b.path);replace(&path,&[b.clone()]).unwrap();
        assert_eq!(aliases(&path).unwrap()[&a.path],b.path);assert_eq!(load(&path).unwrap().len(),1);
    }
    #[test]fn watcher_batches_local_add_edit_rename_remove(){
        let p=fixture("watch");let mut watch=Watch::default();watch.configure(&[p.clone()]);
        let wait=|w:&mut Watch|{let until=std::time::Instant::now()+Duration::from_secs(5);while std::time::Instant::now()<until{if w.changed(){return;}thread::sleep(Duration::from_millis(10));}panic!("No recursive folder change within five seconds");};
        let file=p.join("a.wav");fs::write(&file,b"one").unwrap();wait(&mut watch);
        fs::write(&file,b"longer").unwrap();wait(&mut watch);
        let moved=p.join("b.wav");fs::rename(&file,&moved).unwrap();wait(&mut watch);
        fs::remove_file(moved).unwrap();wait(&mut watch);
    }
    #[test]fn albums_separate_compilations_and_order_discs(){
        let items=vec![Entry{album:"Hits".into(),artist:"Singer A".into(),album_artist:"Various".into(),disc:2,number:1,path:"b.mp3".into(),..Default::default()},Entry{album:"Hits".into(),artist:"Singer B".into(),album_artist:"Various".into(),disc:1,number:3,path:"a.mp3".into(),..Default::default()},Entry{album:"Hits".into(),artist:"Solo".into(),path:"c.mp3".into(),..Default::default()}];
        let search=Search::new(&items);assert_eq!(search.albums.len(),2);assert_eq!(search.albums[&Album("Hits".into(),"Various".into())],vec![1,0]);
        assert_eq!(search.query("a.mp3",None),vec![1]);
    }
    #[test]fn incremental_scan_avoids_unchanged_reads_and_keeps_offline_tracks(){
        let p=fixture("incremental");let root=p.join("Music");fs::create_dir_all(&root).unwrap();let song=root.join("a.wav");fs::write(&song,b"not audio but stable fixture").unwrap();
        let job=scan(vec![root.clone()],vec![],vec![],p.join("art"),None,false);let first=job.rx.recv_timeout(Duration::from_secs(15)).unwrap();assert_eq!(first.reread,1);
        let second=scan(vec![root.clone()],vec![],first.entries,p.join("art"),None,false).rx.recv_timeout(Duration::from_secs(15)).unwrap();assert_eq!(second.reread,0);
        let renamed=root.join("renamed.wav");fs::rename(&song,&renamed).unwrap();
        let third=scan(vec![root.clone()],vec![],second.entries,p.join("art"),None,false).rx.recv_timeout(Duration::from_secs(15)).unwrap();assert_eq!(third.moves,vec![(song,renamed.clone())]);
        fs::rename(&root,p.join("disconnected")).unwrap();
        let offline=scan(vec![root.clone()],vec![],third.entries,p.join("art"),None,false).rx.recv_timeout(Duration::from_secs(15)).unwrap();assert!(offline.entries[0].missing);
        fs::rename(p.join("disconnected"),&root).unwrap();
        let online=scan(vec![root],vec![],offline.entries,p.join("art"),None,false).rx.recv_timeout(Duration::from_secs(15)).unwrap();assert_eq!(online.entries.len(),1);assert!(!online.entries[0].missing);assert_eq!(online.reread,0);
    }
}
