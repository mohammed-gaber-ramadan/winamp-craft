//! Optional collection views; the Classic face and transport remain unchanged.
use crate::*;
use crate::collection::{self,Album,Search,Watch};
use crate::playlist_import::{self,Preview,Status};
use std::sync::atomic::Ordering;
#[derive(Clone,PartialEq,Eq)]
pub enum Group{Album(Album),Artist(String),Genre(String),Folder(String)}
#[derive(Default)]
pub struct View{
    pub search:Search,pub group:Option<Group>,pub filtered:Vec<usize>,pub last_query:String,pub dirty:bool,
    pub groups:Vec<(String,Group)>,pub group_tab:usize,pub watch:Watch,pub pending:Option<Instant>,pub index_ready:bool,pub preview:Option<Preview>,
    pub old_prefix:Option<PathBuf>,pub new_prefix:Option<PathBuf>,pub import_notice:String,pub benchmark:Option<library_bench::Check>,
}
impl View{
    pub fn reset_search(&mut self,entries:&[library::Entry]){self.search=Search::new(entries);self.dirty=true;self.group_tab=usize::MAX;}
    fn results(&mut self,query:&str){
        if !self.dirty&&self.last_query==query{return;}
        let group=match &self.group{
            Some(Group::Album(k))=>self.search.albums.get(k),Some(Group::Artist(k))=>self.search.artists.get(k),
            Some(Group::Genre(k))=>self.search.genres.get(k),Some(Group::Folder(k))=>self.search.folders.get(k),None=>None
        };
        self.filtered=self.search.query(query,group.map(Vec::as_slice));self.last_query=query.into();self.dirty=false;
    }
}
impl Player{
    pub(crate) fn reset_collection(&mut self){
        // A running worker owns the previous generation. Wait for it before accepting restore.
        self.collection.reset_search(&self.settings.library);
        self.collection.group=None;self.collection.watch.configure(&self.settings.folders);
        if !self.private_run{
            match collection::replace(&collection::index_path(&settings_path()),&self.settings.library){
                Ok(())=>{self.collection.index_ready=true;self.storage_error=None;}
                Err(e)=>self.storage_error=Some(e)
            }
        }
        self.start_scan();
    }
    pub(crate) fn begin_collection_scan(&mut self,rebuild:bool){
        if self.scan.is_some(){self.rescan_requested=true;return;}
        if self.private_run{return;}
        let extra=std::mem::take(&mut self.pending_metadata);
        self.scan=Some(collection::scan(self.settings.folders.clone(),extra,self.settings.library.clone(),settings_path().parent().unwrap().join("artwork"),
            (self.collection.index_ready||rebuild).then(||collection::index_path(&settings_path())),rebuild));
        self.collection.pending=None;
    }
    pub(crate) fn poll_collection(&mut self){
        if !self.private_run&&self.collection.watch.changed(){self.collection.pending.get_or_insert_with(Instant::now);}
        if self.scan.is_none()&&(!self.pending_metadata.is_empty()||self.collection.pending.is_some_and(|t|t.elapsed()>Duration::from_millis(350))){self.begin_collection_scan(false);}
        let result=self.scan.as_ref().and_then(|job|job.rx.try_recv().ok());
        if let Some(result)=result{
            self.scan=None;
            if result.persisted&&!self.collection.index_ready{self.collection.index_ready=true;if self.storage_error.as_ref().is_some_and(|e|e.starts_with("Library migration stopped:")){self.storage_error=None;self.save_settings();}}
            let moves:std::collections::HashMap<_,_>=result.moves.iter().cloned().collect();
            for list in self.settings.playlists.values_mut().chain(std::iter::once(&mut self.settings.history)).chain(std::iter::once(&mut self.settings.tracks)){
                for track in list{if let Some(p)=track.path.as_mut(){if let Some(new)=moves.get(p){*p=new.clone();}}}
            }
            let by_path:std::collections::HashMap<_,_>=result.entries.iter().map(|e|(&e.path,e)).collect();
            for track in &mut self.settings.tracks{if let Some(e)=track.path.as_ref().and_then(|p|by_path.get(p)){track.title=e.title.clone();track.duration=e.duration;}}
            if let Some(p)=self.library_selected.as_mut(){if let Some(new)=moves.get(p){*p=new.clone();}}
            self.settings.library=result.entries;self.collection.search=result.search;self.collection.dirty=true;self.collection.group_tab=usize::MAX;
            let message=format!("Library: {} tracks; {} relinked; {} files refreshed. {}",self.settings.library.len(),moves.len(),result.reread,result.warnings.join("; "));
            if self.library_open||!result.warnings.is_empty(){self.tell(message);}
            // Only reference repairs affect settings. Routine scans persist solely to the index.
            if !moves.is_empty(){self.save_settings();}
            if self.rescan_requested{self.rescan_requested=false;self.start_scan();}
        }
    }
    pub(crate) fn use_tracks(&mut self,tracks:Vec<Track>,play:bool){
        let (tracks,skipped)=playable(tracks);
        if tracks.is_empty(){self.tell(format!("No playable tracks. {skipped} unavailable tracks skipped."));return;}
        if play{
            self.audio.send(Command::Unload);self.current=None;self.loaded=false;self.scroll=0;self.selected=Some(0);
            self.settings.tracks=tracks;self.play(0);
        }else{self.settings.tracks.extend(tracks);}
        self.tell(format!("{} unavailable tracks skipped.",skipped));self.save_settings();
    }
    pub(crate) fn choose_playlist_import(&mut self){
        if let Some(path)=rfd::FileDialog::new().set_title("Import playlist").add_filter("Playlists",&["m3u","m3u8","pls"]).pick_file(){
            match Preview::read(&path){Ok(p)=>{self.collection.preview=Some(p);self.collection.old_prefix=None;self.collection.new_prefix=None;},Err(e)=>{self.collection.import_notice=e;}}
        }
    }
    pub(crate) fn collection_dialog(&mut self,ctx:&egui::Context){
        if !self.library_open{return;}
        let mut open=true;let mut remove=None;let mut enqueue=None;let mut album_action=None;let mut edit=None;let mut locate=None;
        egui::Window::new(t("Music library")).id(Id::new("Music library")).open(&mut open).default_width(475.).default_height(490.).max_height(650.).vscroll(true).show(ctx,|ui|i18n::body(ui,|ui|{
            i18n::row(ui,|ui|{
                if text::button(ui,t("Add folder")).clicked(){self.open_folder();}
                if ui.add_enabled(self.scan.is_none(),egui::Button::new(t("Rescan folders"))).clicked(){self.start_scan();}
                if ui.add_enabled(self.scan.is_none(),egui::Button::new(t("Rebuild index"))).clicked(){self.begin_collection_scan(true);}
            });
            if let Some(job)=&self.scan{ui.spinner();text::label(ui,format!("{}: {}",t("Scanning in background"),job.progress.load(Ordering::Relaxed)));}
            let folders=self.settings.folders.clone();
            for (i,p) in folders.iter().enumerate(){i18n::row(ui,|ui|{
                text::label(ui,format!("{}{}",if p.to_string_lossy().starts_with(r"\\"){format!("{}: ",t("Manual refresh"))}else if p.is_dir(){String::new()}else{format!("{}: ",t("Unavailable"))},p.display()));
                if ui.add_enabled(self.scan.is_none(),egui::Button::new(t("Remove folder"))).clicked(){remove=Some(i);}
            });}
            i18n::row(ui,|ui|{for (i,name)in ["Tracks","Artists","Albums","Genres","Folders"].iter().enumerate(){
                if text::selectable_label(ui,self.library_tab==i,t(name)).clicked(){self.library_tab=i;self.collection.group=None;self.collection.dirty=true;}
            }});
            let label=text::label(ui,t("Search library"));
            native_edit::singleline(ui,"library-query","Search library",&mut self.library_query,280.).labelled_by(label.id);
            if self.library_tab>0{
                if self.collection.group_tab!=self.library_tab{self.collection.group_tab=self.library_tab;
                self.collection.groups=match self.library_tab{
                    1=>self.collection.search.artists.keys().map(|s|(s.clone(),Group::Artist(s.clone()))).collect(),
                    2=>self.collection.search.albums.keys().map(|k|(format!("{} · {}",if k.0.is_empty(){t("Unknown album")}else{k.0.clone()},k.1),Group::Album(k.clone()))).collect(),
                    3=>self.collection.search.genres.keys().map(|s|(s.clone(),Group::Genre(s.clone()))).collect(),
                    _=>self.collection.search.folders.keys().map(|s|(s.clone(),Group::Folder(s.clone()))).collect()
                };
                }
                let choices=&self.collection.groups;
                // Group list is also virtualized; queries apply to track metadata below.
                egui::ScrollArea::vertical().id_salt("library-groups").max_height(100.).show_rows(ui,22.,choices.len(),|ui,range|{
                    for i in range{let(label,group)=&choices[i];if text::selectable_label(ui,self.collection.group.as_ref()==Some(group),if label.is_empty(){t("Unknown")}else{label.clone()}).clicked(){self.collection.group=Some(group.clone());self.collection.dirty=true;}}
                });
            }
            if self.collection.group.is_some()&&text::button(ui,t("Show all tracks")).clicked(){self.collection.group=None;self.collection.dirty=true;}
            self.collection.results(&self.library_query);
            if let Some(Group::Album(key))=&self.collection.group{
                text::label(ui,format!("{} · {}",key.0,key.1));
                i18n::row(ui,|ui|{
                    if text::button(ui,t("Play album")).clicked(){album_action=Some(true);}
                    if text::button(ui,t("Queue album")).clicked(){album_action=Some(false);}
                });
            }
            text::label(ui,tf("{} tracks",&[&self.collection.filtered.len()]));
            if self.collection.filtered.is_empty(){text::label(ui,t("No matching tracks"));}
            egui::ScrollArea::vertical().id_salt("library-tracks").max_height(240.).show_rows(ui,24.,self.collection.filtered.len(),|ui,range|{
                for row in range{
                    let i=self.collection.filtered[row];let e=&self.settings.library[i];
                    let label=format!("{}{} · {} · {}",if e.missing{format!("{}: ",t("Unavailable"))}else{String::new()},e.title,e.artist,e.album);
                    let r=text::selectable_label(ui,self.library_selected.as_ref()==Some(&e.path),label).on_hover_text(e.path.display().to_string());
                    if r.clicked(){self.library_selected=Some(e.path.clone());}
                    if r.double_clicked(){enqueue=Some(i);}
                }
            });
            if let Some(e)=self.settings.library.iter().find(|e|self.library_selected.as_ref()==Some(&e.path)){
                ui.separator();text::label(ui,format!("{} · {} · {} / {}",e.title,e.album_artist,e.disc.max(1),e.number));
                if let Some(path)=&e.artwork{
                    if self.artwork.as_ref().map(|(p,_)|p)!=Some(path){
                        self.artwork=std::fs::read(path).ok().and_then(|b|image::load_from_memory(&b).ok()).map(|img|{let img=img.thumbnail(160,160).to_rgba8();let color=egui::ColorImage::from_rgba_unmultiplied([img.width()as usize,img.height()as usize],img.as_raw());(path.clone(),ctx.load_texture("album-art",color,egui::TextureOptions::LINEAR))});
                    }
                    if let Some((_,texture))=&self.artwork{ui.image((texture.id(),Vec2::splat(80.)));}
                }
                i18n::row(ui,|ui|{
                    if text::button(ui,t("Add to queue")).clicked(){enqueue=self.settings.library.iter().position(|v|v.path==e.path);}
                    if text::button(ui,t("Locate missing file")).clicked(){locate=Some(e.path.clone());}
                    if text::button(ui,t("Edit tags…")).clicked(){edit=Some(e.path.clone());}
                });
            }
        }));
        self.library_open=open;
        if let Some(i)=remove{
            let p=self.settings.folders.remove(i);
            self.settings.library.retain(|e|!e.path.starts_with(&p)||self.settings.folders.iter().any(|f|e.path.starts_with(f)));
            self.collection.group=None;self.collection.reset_search(&self.settings.library);self.collection.watch.configure(&self.settings.folders);
            if let Err(e)=collection::replace(&collection::index_path(&settings_path()),&self.settings.library){self.storage_error=Some(e);}
            self.start_scan();self.save_settings();self.tell("Folder removed from library. Music files and saved playlists are preserved.");
        }
        if let Some(play)=album_action{
            if let Some(Group::Album(key))=&self.collection.group{
                let tracks=self.collection.search.albums.get(key).into_iter().flatten().map(|i|entry_track(&self.settings.library[*i])).collect();self.use_tracks(tracks,play);
            }
        }
        if let Some(i)=enqueue{self.use_tracks(vec![entry_track(&self.settings.library[i])],false);}
        if let Some(path)=edit{self.open_tag_editor(path);}
        if let Some(old)=locate{
            if let Some(path)=rfd::FileDialog::new().set_title("Locate the original audio file").pick_file(){
                if playlist_import::verified(&old,&path,&self.settings.library){
                    for list in self.settings.playlists.values_mut().chain(std::iter::once(&mut self.settings.history)).chain(std::iter::once(&mut self.settings.tracks)){
                        for track in list{if track.path.as_ref()==Some(&old){track.path=Some(path.clone());}}
                    }
                    if let Some(e)=self.settings.library.iter_mut().find(|e|e.path==old){e.path=path.clone();e.fingerprint.clear();}
                    self.pending_metadata.push(path.clone());self.library_selected=Some(path);self.collection.reset_search(&self.settings.library);self.start_scan();self.save_settings();
                }else{self.tell("The selected file does not match. Choose the original file.");}
            }
        }
    }
    pub(crate) fn import_dialog(&mut self,ctx:&egui::Context){
        let Some(mut preview)=self.collection.preview.take()else{return;};let mut open=true;let mut confirm=false;let mut cancel=false;
        egui::Window::new(t("Import playlist")).id(Id::new("playlist-preview")).open(&mut open).default_width(480.).max_height(650.).vscroll(true).show(ctx,|ui|i18n::body(ui,|ui|{
            let label=text::label(ui,t("Playlist name"));native_edit::singleline(ui,"import-playlist-name","Playlist name",&mut preview.name,300.).labelled_by(label.id);
            let(r,m,u)=preview.counts();text::label(ui,format!("{}: {r} · {}: {m} · {}: {u}",t("Resolved"),t("Missing"),t("Unsupported")));
            text::label(ui,t("Missing entries stay in the playlist for later repair. Unsupported entries are excluded."));
            i18n::row(ui,|ui|{
                if text::button(ui,t("Choose old folder")).clicked(){self.collection.old_prefix=rfd::FileDialog::new().set_title("Old playlist folder prefix").pick_folder();}
                if text::button(ui,t("Choose new folder")).clicked(){self.collection.new_prefix=rfd::FileDialog::new().set_title("New music folder").pick_folder();}
            });
            // Old locations may no longer exist; native Unicode entry handles those paths.
            let mut old=self.collection.old_prefix.as_ref().map(|p|p.display().to_string()).unwrap_or_default();
            let mut new=self.collection.new_prefix.as_ref().map(|p|p.display().to_string()).unwrap_or_default();
            text::label(ui,t("Old folder prefix"));if native_edit::singleline(ui,"old-prefix","Old folder prefix",&mut old,360.).changed(){self.collection.old_prefix=(!old.is_empty()).then(||old.into());}
            text::label(ui,t("New folder"));if native_edit::singleline(ui,"new-prefix","New folder",&mut new,360.).changed(){self.collection.new_prefix=(!new.is_empty()).then(||new.into());}
            if let(Some(old),Some(new))=(&self.collection.old_prefix,&self.collection.new_prefix){
                if text::button(ui,t("Preview folder repair")).clicked(){let n=preview.prefix(old,new,&self.settings.library);preview.message=format!("{n} verified replacement paths. {}",t("Apply repairs to preview before saving."));}
            }
            if preview.items.iter().any(|i|i.proposed.is_some())&&text::button(ui,t("Apply repairs to preview")).clicked(){let n=preview.apply_proposals(&self.settings.library);preview.message=format!("{n} {}",t("paths repaired in preview"));}
            let mut manual=None;
            egui::ScrollArea::vertical().id_salt("import-items").max_height(220.).show_rows(ui,44.,preview.items.len(),|ui,range|{
                for i in range{
                    let item=&preview.items[i];
                    i18n::row(ui,|ui|{
                        text::label(ui,format!("{}: {}",t(match item.status{Status::Resolved=>"Resolved",Status::Missing=>"Missing",Status::Unsupported=>"Unsupported"}),item.track.title));
                        if item.status==Status::Missing&&text::button(ui,t("Locate file")).clicked(){manual=Some(i);}
                    });
                    text::label(ui,item.proposed.as_ref().map(|p|format!("→ {}",p.display())).unwrap_or_else(||item.track.path.as_ref().map(|p|p.display().to_string()).unwrap_or_default()));
                }
            });
            if let Some(i)=manual{
                if let Some(path)=rfd::FileDialog::new().set_title("Choose a replacement audio file").pick_file(){
                    let old=preview.items[i].track.path.as_ref().unwrap();
                    if playlist_import::verified(old,&path,&self.settings.library){preview.items[i].proposed=Some(path);preview.message=t("Apply repairs to preview before saving.");}
                    else{preview.message=t("The selected file does not match. Choose the original file.");}
                }
            }
            if self.settings.playlists.contains_key(preview.name.trim()){
                text::label(ui,t("A playlist with this name exists. Rename it or explicitly replace it."));
                ui.checkbox(&mut preview.replace,t("Replace existing playlist"));
            }
            text::label(ui,&preview.message);
            let ready=!preview.name.trim().is_empty()&&(preview.replace||!self.settings.playlists.contains_key(preview.name.trim()))&&!preview.tracks().is_empty();
            i18n::row(ui,|ui|{
                if ui.add_enabled(ready,egui::Button::new(t("Save imported playlist"))).clicked(){confirm=true;}
                if text::button(ui,t("Cancel")).clicked(){cancel=true;}
            });
        }));
        if confirm{
            self.settings.playlists.insert(preview.name.trim().into(),preview.tracks());self.save_settings();
            self.collection.import_notice=format!("{}: {}",t("Playlist saved"),preview.name.trim());self.queue_open=true;
        }else if open&&!cancel{self.collection.preview=Some(preview);}
    }
}
fn entry_track(e:&library::Entry)->Track{Track{path:Some(e.path.clone()),title:e.title.clone(),duration:e.duration,demo:0}}
pub(crate) fn playable(tracks:Vec<Track>)->(Vec<Track>,usize){
    let n=tracks.len();let playable=tracks.into_iter().filter(|t|playlist_import::classify(t)==Status::Resolved).collect::<Vec<_>>();let skipped=n-playable.len();(playable,skipped)
}
#[cfg(test)]mod tests{
    use super::*;
    #[test]fn album_actions_skip_unavailable_without_touching_original_order(){
        let tracks=vec![Track{path:Some("missing-album-test.mp3".into()),title:"Missing".into(),duration:0.,demo:0},Track{path:Some("https://radio.example/live".into()),title:"Stream".into(),duration:0.,demo:0},Track{path:None,title:"Demo".into(),duration:2.,demo:0}];
        let(good,skip)=playable(tracks);assert_eq!(skip,1);assert_eq!(good[0].title,"Stream");assert_eq!(good[1].title,"Demo");
    }
}
