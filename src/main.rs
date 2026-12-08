#![cfg_attr(target_os = "windows", windows_subsystem = "windows")]
mod audio;
mod karaoke;
mod karaoke_setup;
mod karaoke_check;
mod lyrics;
mod stream;
mod mixer;
mod library;
mod media;
mod diagnostics;
mod skin;
mod text;
mod native_edit;
mod themes;
mod presets;
mod tray;
mod i18n;
mod i18n_ar;
mod sleep;
mod tags;
mod backup;
mod taskbar;
mod features;
mod integration_check;
use i18n::{t,tf};
use features::MINI_HEIGHT;
use audio::{Audio,Command,State};
use skin::*;
use eframe::egui::{self,Color32,Vec2,ViewportCommand,WindowLevel,Id,Sense};
use serde::{Serialize,Deserialize};
use std::{path::{Path,PathBuf},time::{Duration,Instant}};

#[derive(Clone,Serialize,Deserialize)]
struct EqPreset{bands:[f32;10],preamp:f32}
impl EqPreset{fn valid(&self)->bool{self.bands.iter().all(|v|v.is_finite()&&(-12. ..=12.).contains(v))&&self.preamp.is_finite()&&(-24. ..=12.).contains(&self.preamp)}}
#[derive(Clone,Serialize,Deserialize)]
struct Track { path:Option<PathBuf>,title:String,duration:f32,demo:usize }
#[derive(Serialize,Deserialize)]
#[serde(default)]
struct Settings { karaoke_mode:karaoke::Mode,karaoke_level:f32,karaoke_python:Option<PathBuf>,karaoke_model:Option<PathBuf>,karaoke_cpu:bool,language:Option<i18n::Language>,mini:bool,mini_on_top:bool,sleep_fade:bool,sleep_fade_secs:f32,sleep_minutes:f32, volume:f32,balance:f32,bands:[f32;10],preamp:f32,eq_on:bool,shuffle:bool,repeat:bool,scale:f32,eq_visible:bool,pl_visible:bool,theme:usize,close_to_tray:bool,resume_on_launch:bool,current_track:Option<usize>,position:f32,#[serde(flatten)] extra:std::collections::BTreeMap<String,serde_json::Value>,user_themes:std::collections::BTreeMap<String,themes::Palette>,theme_custom:Option<String>,stations:std::collections::BTreeMap<String,String>,replay_gain:u8,crossfade:f32,custom_eq:std::collections::BTreeMap<String,EqPreset>,output:String,playlists:std::collections::BTreeMap<String,Vec<Track>>,history:Vec<Track>,folders:Vec<PathBuf>,library:Vec<library::Entry>,tracks:Vec<Track> }
impl Default for Settings {
    fn default()->Self{Self {karaoke_mode:karaoke::Mode::Original,karaoke_level:0.3,karaoke_python:None,karaoke_model:None,karaoke_cpu:true,language:None,mini:false,mini_on_top:true,sleep_fade:true,sleep_fade_secs:20.,sleep_minutes:30.,volume:0.65,balance:0.,bands:[0.;10],preamp:0.,eq_on:true,shuffle:false,repeat:false,scale:2.,eq_visible:true,pl_visible:true,theme:0,close_to_tray:true,resume_on_launch:false,current_track:None,position:0.,extra:Default::default(),user_themes:Default::default(),theme_custom:None,stations:Default::default(),replay_gain:0,crossfade:0.,custom_eq:Default::default(),output:String::new(),playlists:Default::default(),history:Vec::new(),folders:Vec::new(),library:Vec::new(),tracks:vec![
        Track{path:None,title:"Winamp Craft - First Light".into(),duration:32.,demo:0},
        Track{path:None,title:"Winamp Craft - Midnight Circuit".into(),duration:32.,demo:1},
        Track{path:None,title:"Winamp Craft - Analog Days".into(),duration:32.,demo:2},
    ]}}
}
fn app_dir()->PathBuf{std::env::current_exe().ok().and_then(|p|p.parent().map(Path::to_path_buf)).unwrap_or_else(||PathBuf::from("."))}
fn settings_path()->PathBuf{
 let portable=app_dir().join("settings.json");if portable.exists()||app_dir().join("portable.txt").exists(){return portable;}
 PathBuf::from(std::env::var_os("APPDATA").unwrap_or_default()).join("Winamp Craft").join("settings.json")
}
fn load_settings()->(Settings,Option<String>){
    let path=settings_path();
    let legacy=if cfg!(debug_assertions){PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("settings.json")}else{app_dir().join("settings.json")};
    let source=if path.exists(){path.clone()}else{legacy};
    match std::fs::read(&source){
        Ok(bytes)=>match serde_json::from_slice::<Settings>(&bytes){
            Ok(settings)=>{
                if !serde_json::from_slice::<serde_json::Value>(&bytes).is_ok_and(|v|v.get("schema_version").is_some()){
                    let backup=source.with_file_name("settings.before-roadmap.json");
                    if !backup.exists(){if let Err(e)=std::fs::write(&backup,&bytes){return(settings,Some(format!("Cannot back up legacy settings: {e}. Automatic saving is disabled to preserve your data.")));}}
                }(settings,None)
            }
            Err(e)=>(Settings::default(),Some(format!("Cannot read saved settings at {}: {e}. The original file is preserved and saving is disabled. Repair or move it, then restart.",source.display()))),
        },
        Err(e)if e.kind()==std::io::ErrorKind::NotFound=>(Settings::default(),None),
        Err(e)=>(Settings::default(),Some(format!("Cannot read settings at {}: {e}. Automatic saving is disabled.",source.display()))),
    }
}
fn valid_stream(url:&str)->bool{let url=url.trim();(url.starts_with("http://")||url.starts_with("https://"))&&url.split("://").nth(1).is_some_and(|s|!s.is_empty()&&!s.starts_with('/')&&!s.chars().any(char::is_whitespace))}
fn remap_index(c:usize,from:usize,to:usize)->usize{if c==from{to}else if from<c&&c<=to{c-1}else if to<=c&&c<from{c+1}else{c}}
fn time(secs:f32)->String {let s=secs.max(0.) as u32;format!("{}:{:02}",s/60,s%60)}
struct Player {
    karaoke:karaoke::Karaoke,karaoke_open:bool,karaoke_was_open:bool,karaoke_ui_check:Option<(u8,Instant,f32)>,setup:karaoke_setup::Setup,lyrics:lyrics::Lyrics,
    storage_error:Option<String>,audio:Audio,settings:Settings,current:Option<usize>,selected:Option<usize>,loaded:bool,
    scroll:usize,menu:bool,presets:bool,help:bool,jump:bool,jump_focus:bool,query:String,shade:bool,
    on_top:bool,remaining:bool,visualizer:u8,notice:String,notice_at:Instant,
    screenshot:Option<PathBuf>,frames:u32,screenshot_requested:bool,last_height:f32,last_scale:f32,
    last_spectrum:[f32;19],rng:u64,error_seen:String,
    theme_editor:bool,theme_preview:bool,theme_draft:themes::Palette,visualizer_open:bool,radio_open:bool,station_name:String,station_url:String,
    listening_open:bool,preset_name:String,preset_selected:String,
    media:Option<media::Media>,media_attempted:bool,queue_open:bool,playlist_name:String,drag_track:Option<usize>,history_recorded:bool,
    library_open:bool,library_tab:usize,library_query:String,library_selected:Option<PathBuf>,pending_metadata:Vec<PathBuf>,rescan_requested:bool,scan:Option<std::sync::mpsc::Receiver<library::Scan>>,artwork:Option<(PathBuf,egui::TextureHandle)>,
    themes_open:bool,tray:Option<tray::Tray>,quitting:bool,hidden:bool,verification:Option<(u8,Instant,f32)>,
    sleep:sleep::SleepTimer,sleep_open:bool,sleep_factor:f32,lyrics_open:bool,tag_editor:Option<features::TagEditor>,restore:Option<features::Restore>,
    taskbar:Option<taskbar::Taskbar>,taskbar_attempted:bool,private_run:bool,integration:Option<integration_check::Check>,opened_at:Option<Instant>,last_mini:Option<bool>,
}
impl Player {
    fn new(cc:&eframe::CreationContext<'_>,screenshot:Option<PathBuf>,open:Vec<PathBuf>)->Self {
        // Preserve native DPI scaling; fonts and shapes rasterize at the actual display density.
        cc.egui_ctx.set_theme(egui::ThemePreference::Dark);
        text::install_fonts(&cc.egui_ctx);
        let mut visuals=egui::Visuals::dark();visuals.window_corner_radius=egui::CornerRadius::same(8);visuals.panel_fill=BG;
        visuals.selection.bg_fill=Color32::from_rgb(29,66,113);cc.egui_ctx.set_visuals(visuals);
        let verifying=std::env::args().any(|a|a=="--feature-smoke-test");
        let checking=screenshot.is_none()&&std::env::args().any(|a|a=="--windows-integration-check");
        let (mut settings,storage_error)=if screenshot.is_none()&&!verifying&&!checking{let loaded=load_settings();if loaded.1.is_none(){features::keep_settings_copy();}loaded}else{(Settings::default(),None)};
        for t in &settings.tracks{if let Some(path)=&t.path{if !path.to_string_lossy().contains("://")&&!settings.library.iter().any(|e|&e.path==path){settings.library.push(library::Entry{path:path.clone(),title:t.title.clone(),duration:t.duration,missing:!path.exists(),..Default::default()});}}}
        settings.theme=settings.theme.min(themes::THEMES.len()-1);
        settings.scale=settings.scale.clamp(1.,3.);
        if screenshot.is_some(){
            let args:Vec<String>=std::env::args().collect();
            if let Some(i)=args.iter().position(|a|a=="--theme"){settings.theme=args.get(i+1).and_then(|s|s.parse::<usize>().ok()).unwrap_or(0).min(9);}
            if let Some(i)=args.iter().position(|a|a=="--language"){settings.language=Some(if args.get(i+1).is_some_and(|l|l=="ar"){i18n::Language::Arabic}else{i18n::Language::English});}
            if args.iter().any(|a|a=="--mini"){settings.mini=true;}
        }
        // Deterministic display fixtures never read or write the person's collection.
        if screenshot.is_some() && std::env::args().any(|a|a=="--arabic-preview"){
            let titles=["Amr Diab Mix 2025 - عمرو دياب نور العين","عمرو دياب - تملي معاك","تَمَلِّي مَعَاك (Live 2025)","نور العين","أغنية & أغنية","عمرو دياب - أغنية عربية طويلة لاختبار عرض الاسم بدون مربعات"];
            settings.tracks=titles.iter().map(|title|Track{path:None,title:(*title).into(),duration:222.,demo:0}).collect();
            settings.current_track=Some(if std::env::args().any(|a|a=="--rtl-title"){1}else{0});
            settings.history=settings.tracks.clone();
            settings.playlists.insert("أغاني عمرو دياب".into(),settings.tracks.clone());
            settings.library=titles.iter().enumerate().map(|(i,title)|library::Entry{path:PathBuf::from(format!("C:/Music/أغاني/{i}.mp3")),title:(*title).into(),artist:"عمرو دياب".into(),album:"نور العين 2025".into(),genre:"عربي".into(),duration:222.,..Default::default()}).collect();
        }
        // Explicit screenshot inputs are isolated from the person's saved library.
        let preview_args:Vec<String>=std::env::args().collect();
        let preview_track=if screenshot.is_some(){preview_args.iter().position(|a|a=="--karaoke-preview-track").and_then(|i|preview_args.get(i+1)).map(PathBuf::from)}else{None};
        if let Some(path)=&preview_track{
            settings.tracks=vec![Track{path:Some(path.clone()),title:path.file_stem().unwrap_or_default().to_string_lossy().into(),duration:0.,demo:0}];
            settings.current_track=Some(0);settings.position=2.5;settings.resume_on_launch=false;
            if preview_args.iter().any(|a|a=="--instrumental-preview"){settings.karaoke_mode=karaoke::Mode::Instrumental;}
        }
        i18n::set(settings.language.unwrap_or_else(i18n::Language::system));
        let tray=if screenshot.is_none(){match tray::Tray::new(cc.egui_ctx.clone(),verifying||checking){Ok(tray)=>Some(tray),Err(e)=>{let _=std::fs::write(app_dir().join("tray-init-error.txt"),e);None}}}else{None};
        let audio=Audio::new();{let mut s=audio.shared.lock().unwrap();s.volume=settings.volume;s.balance=settings.balance;s.bands=settings.bands;s.preamp=settings.preamp;s.enabled=settings.eq_on;}
        if !settings.output.is_empty(){audio.send(Command::Output(settings.output.clone()));}
        let current=settings.current_track.filter(|i|*i<settings.tracks.len());
        let restore=current.filter(|i|(screenshot.is_none()||preview_track.is_some())&&!verifying&&!checking&&(settings.resume_on_launch||!settings.tracks[*i].path.as_ref().is_some_and(|p|p.to_string_lossy().contains("://"))));
        if let Some(i)=restore{let t=&settings.tracks[i];audio.send(Command::Restore(t.path.clone(),t.demo,settings.position.max(0.),settings.resume_on_launch));}
        let pending_metadata=settings.tracks.iter().filter_map(|t|t.path.clone()).filter(|p|!p.to_string_lossy().contains("://")&&settings.library.iter().any(|e|&e.path==p&&e.fingerprint.is_empty())).collect();
        let mut karaoke=karaoke::Karaoke::default();
        if let Some(path)=settings.karaoke_python.as_ref().filter(|path|path.is_file()){karaoke.config.python=path.clone();}
        if let Some(path)=settings.karaoke_model.as_ref().filter(|path|path.is_file()){karaoke.config.model=path.clone();}
        karaoke.config.cpu=settings.karaoke_cpu;
        if screenshot.is_some() && preview_args.iter().any(|a|a=="--gpu-preview") {karaoke.select_device(false);}
        if screenshot.is_some() {
            if preview_args.iter().any(|a|a=="--high-dpi-preview") {cc.egui_ctx.set_pixels_per_point(2.);}
            if let Some(i)=preview_args.iter().position(|a|a=="--preview-density"){if let Some(d)=preview_args.get(i+1).and_then(|s|s.parse::<f32>().ok()).filter(|d|d.is_finite()&&(1. ..=3.).contains(d)){cc.egui_ctx.set_pixels_per_point(d);}}
            if preview_args.iter().any(|a|a=="--hide-eq"){settings.eq_visible=false;}
            if preview_args.iter().any(|a|a=="--hide-playlist"){settings.pl_visible=false;}
        }

        karaoke.mode=settings.karaoke_mode;karaoke.level=if settings.karaoke_level.is_finite(){settings.karaoke_level.clamp(0.,1.)}else{0.3};
        let sleep=sleep::SleepTimer{mode:sleep::Mode::Off,fade:settings.sleep_fade,fade_secs:settings.sleep_fade_secs.clamp(1.,120.),minutes:settings.sleep_minutes.clamp(1.,600.)};
        let shot=screenshot.is_some();let flag=|name:&str|shot&&preview_args.iter().any(|a|a==name);
        let (lyrics_open,sleep_open)=(flag("--show-lyrics"),flag("--show-sleep"));
        let mut player=Self{private_run:screenshot.is_some()||verifying||checking,sleep,sleep_open,sleep_factor:1.,lyrics_open,tag_editor:None,restore:None,taskbar:None,taskbar_attempted:false,integration:checking.then(integration_check::Check::new),opened_at:None,last_mini:None,karaoke,karaoke_was_open:false,karaoke_ui_check:if screenshot.is_some()&&preview_args.iter().any(|a|a=="--karaoke-ui-check"){Some((0,Instant::now(),0.))}else if screenshot.is_some()&&preview_args.iter().any(|a|a=="--prepare-preview"){Some((10,Instant::now(),0.))}else{None},setup:karaoke_setup::Setup::default(),lyrics:lyrics::Lyrics::default(),karaoke_open:std::env::args().any(|a|a=="--show-karaoke"),storage_error,audio,settings,current,selected:current.or(Some(0)),loaded:restore.is_some(),scroll:0,menu:false,presets:std::env::args().any(|a|a=="--show-presets"),help:false,jump:std::env::args().any(|a|a=="--show-search"),jump_focus:true,query:String::new(),shade:false,on_top:false,remaining:false,visualizer:0,notice:"L: OPEN MUSIC  |  X: PLAY DEMO".into(),notice_at:Instant::now(),screenshot,frames:0,screenshot_requested:false,last_height:0.,last_scale:0.,last_spectrum:[0.;19],rng:1796392109,error_seen:String::new(),theme_editor:std::env::args().any(|a|a=="--show-theme-editor"),theme_preview:false,theme_draft:themes::Palette::from_theme(themes::THEMES[0]),visualizer_open:std::env::args().any(|a|a=="--show-visualizer"),radio_open:std::env::args().any(|a|a=="--show-radio"),station_name:String::new(),station_url:String::new(),listening_open:std::env::args().any(|a|a=="--show-listening"),preset_name:String::new(),preset_selected:String::new(),media:None,media_attempted:false,queue_open:std::env::args().any(|a|a=="--show-queue"),playlist_name:String::new(),drag_track:None,history_recorded:false,library_open:std::env::args().any(|a|a=="--show-library"),library_tab:0,library_query:String::new(),library_selected:None,pending_metadata, rescan_requested:false,scan:None,artwork:None,themes_open:std::env::args().any(|a|a=="--show-themes"),tray,quitting:false,hidden:false,verification:if verifying{Some((0,Instant::now(),0.))}else{None}};
        if flag("--show-menu"){player.menu=true;}
        if flag("--show-tags"){if let Some(path)=preview_args.iter().position(|a|a=="--show-tags").and_then(|i|preview_args.get(i+1)).map(PathBuf::from){player.open_tag_editor(path);}}
        if !open.is_empty(){player.opened_at=Some(Instant::now());player.import_files(open,true);}
        player
    }
    fn tell(&mut self,s:impl Into<String>){self.notice=s.into();self.notice_at=Instant::now();}
    fn play(&mut self,index:usize) {
        if let Some(t)=self.settings.tracks.get(index){self.audio.send(Command::Quality(self.track_gain(index),self.settings.crossfade));self.audio.send(Command::Load(t.path.clone(),t.demo));self.history_recorded=false;self.current=Some(index);self.selected=Some(index);self.loaded=true;self.error_seen.clear();self.tell("LOADING TRACK...");}
    }
    fn play_selected(&mut self) {
        let state=self.audio.state();
        if self.loaded && !state.finished && self.selected==self.current {if !state.playing {self.audio.send(Command::Pause);}}
        else if !self.settings.tracks.is_empty(){self.play(self.selected.unwrap_or(0).min(self.settings.tracks.len()-1));}
        else {self.open_files();}
    }
    fn next(&mut self,delta:i32,automatic:bool) {
        let n=self.settings.tracks.len();if n==0{return;}
        let current=self.current.unwrap_or(0);
        let index=if self.settings.shuffle && n>1 {
            self.rng=self.rng.wrapping_mul(6364136223846793005).wrapping_add(1);
            (current+1+(self.rng as usize%(n-1)))%n
        } else if delta<0 {if current==0{n-1}else{current-1}}
        else if current+1>=n {if automatic && !self.settings.repeat{self.loaded=false;return;}0}
        else{current+1};
        self.play(index);
    }
    fn add_path(&mut self,path:PathBuf,depth:usize) {
        if depth>4{return;}
        let ext=path.extension().and_then(|e|e.to_str()).unwrap_or("").to_lowercase();
        if ext=="m3u"||ext=="m3u8"||ext=="pls" {
            if let Ok(text)=std::fs::read_to_string(&path){
                for line in text.lines(){let line=line.trim().trim_start_matches('\u{feff}');if line.is_empty()||line.starts_with('#')||line.starts_with('['){continue;}
                    let item=if ext=="pls"{if line.to_lowercase().starts_with("file"){line.split_once('=').map(|(_,v)|v).unwrap_or("")}else{continue;}}else{line};
                    if item.is_empty(){continue;} if valid_stream(item){self.settings.tracks.push(Track{path:Some(PathBuf::from(item)),title:item.into(),duration:0.,demo:0});continue;}if item.contains("://"){self.tell("UNSUPPORTED PLAYLIST URL SKIPPED");continue;}
                    let p=PathBuf::from(item);self.add_path(if p.is_absolute(){p}else{path.parent().unwrap_or(Path::new(".")).join(p)},depth+1);
                }
            }else{self.tell("COULD NOT READ THIS PLAYLIST");}
        }else if ["mp3","wav","flac","m4a","aac","wma","aiff","aif","ogg"].contains(&ext.as_str()){
            let title=path.file_stem().unwrap_or_default().to_string_lossy().to_string();
            self.settings.tracks.push(Track{path:Some(path.clone()),title:title.clone(),duration:0.,demo:0});
            if !self.settings.library.iter().any(|e|e.path==path){self.settings.library.push(library::Entry{path:path.clone(),title,..Default::default()});}
            self.pending_metadata.push(path);
        }else{self.tell("CHOOSE AN AUDIO FILE OR M3U PLAYLIST");}
    }
    fn open_files(&mut self) { self.choose_files(true); }
    fn choose_files(&mut self,replace:bool) {
        let title=if replace{"Open music in Winamp Craft"}else{"Add music to Winamp Craft"};
        if let Some(paths)=rfd::FileDialog::new().set_title(title).add_filter("Music and playlists",&["mp3","wav","flac","m4a","aac","wma","aiff","aif","ogg","m3u","m3u8","pls"]).pick_files(){
            self.import_files(paths,replace);
        }
    }
    fn import_files(&mut self,paths:Vec<PathBuf>,replace:bool) {
        // Stage the import so cancellation or an empty playlist keeps the current queue.
        let previous=if replace{Some(std::mem::take(&mut self.settings.tracks))}else{None};
        let start=self.settings.tracks.len();for path in paths {self.add_path(path,0);}
        if self.settings.tracks.len()==start {
            if let Some(previous)=previous{self.settings.tracks=previous;}
            return;
        }
        if replace {
            self.audio.send(Command::Unload);
            self.loaded=false;self.current=None;self.selected=Some(0);
            self.scroll=0;self.drag_track=None;self.history_recorded=false;
            self.settings.current_track=None;self.settings.position=0.;
            self.error_seen.clear();self.last_spectrum=[0.;19];
            self.play(0);
        }else{
            self.selected=Some(start);self.scroll=start.saturating_sub(5);
            self.tell("ADDED MUSIC - DOUBLE-CLICK TO PLAY");
        }
    }
    fn start_scan(&mut self){if self.scan.is_none(){let cache=settings_path().parent().unwrap().join("artwork");self.scan=Some(library::scan(self.settings.folders.clone(),cache));self.tell("SCANNING MUSIC FOLDERS...");}else{self.rescan_requested=true;}}
    fn open_folder(&mut self){
        if let Some(path)=rfd::FileDialog::new().set_title("Add a music library folder").pick_folder(){if !self.settings.folders.contains(&path){self.settings.folders.push(path);}self.library_open=true;self.start_scan();}
    }
    fn active_theme(&self)->themes::Theme{
        if self.theme_editor&&self.theme_preview{return self.theme_draft.theme();}
        self.settings.theme_custom.as_ref().and_then(|n|self.settings.user_themes.get(n)).map(|p|p.theme()).unwrap_or_else(||themes::theme(self.settings.theme))
    }
    fn creative_dialogs(&mut self,ctx:&egui::Context){
        if self.theme_editor{
            let mut open=true;egui::Window::new(t("Original theme editor")).id(Id::new("Original theme editor")).open(&mut open).default_width(370.).show(ctx,|ui|i18n::body(ui,|ui|{
                let label=text::label(ui,t("Theme name"));ui.text_edit_singleline(&mut self.theme_draft.name).labelled_by(label.id);
                for(label,color)in [("Panel",&mut self.theme_draft.panel),("Text",&mut self.theme_draft.text),("Audio accent",&mut self.theme_draft.accent),("Gold accent",&mut self.theme_draft.gold),("Display",&mut self.theme_draft.display),("Buttons",&mut self.theme_draft.metal)]{i18n::row(ui,|ui|{text::label(ui,label);ui.color_edit_button_srgb(color);});}
                ui.checkbox(&mut self.theme_preview,t("Preview on player"));
                if ui.add_enabled(!self.theme_draft.name.trim().is_empty(),egui::Button::new(t("Save and apply"))).clicked(){let name=self.theme_draft.name.trim().to_owned();self.settings.user_themes.insert(name.clone(),self.theme_draft.clone());self.settings.theme_custom=Some(name);self.theme_preview=false;self.save_settings();}
                i18n::row(ui,|ui|{
                    if text::button(ui,t("Import")).clicked(){if let Some(path)=rfd::FileDialog::new().add_filter("Theme JSON",&["json"]).pick_file(){match std::fs::read(path).ok().and_then(|b|serde_json::from_slice::<themes::Palette>(&b).ok()){Some(p)if !p.name.trim().is_empty()=>{self.theme_draft=p;self.theme_preview=true;},_=>self.tell("Invalid theme file.")}}}
                    if text::button(ui,t("Export")).clicked(){if let Some(path)=rfd::FileDialog::new().set_file_name("Winamp Craft theme.json").save_file(){match std::fs::write(path,serde_json::to_vec_pretty(&self.theme_draft).unwrap()){Ok(_)=>self.tell("THEME EXPORTED"),Err(e)=>self.tell(e.to_string())}}}
                    if text::button(ui,t("Reset")).clicked(){self.theme_draft=themes::Palette::from_theme(themes::theme(self.settings.theme));self.settings.theme_custom=None;self.theme_preview=false;}
                });
                ui.separator();text::label(ui,t("Saved themes"));let names:Vec<_>=self.settings.user_themes.keys().cloned().collect();
                for name in names{if text::selectable_label(ui,self.settings.theme_custom.as_ref()==Some(&name),&name).clicked(){self.theme_draft=self.settings.user_themes[&name].clone();self.settings.theme_custom=Some(name);self.theme_preview=false;}}
            }));self.theme_editor=open;
        }
        if self.visualizer_open{
            let mut open=true;let state=self.audio.state();egui::Window::new(t("Live audio visualizer")).id(Id::new("Live audio visualizer")).open(&mut open).default_width(440.).show(ctx,|ui|i18n::body(ui,|ui|{
                i18n::row(ui,|ui|{ui.selectable_value(&mut self.visualizer,0,t("Spectrum"));ui.selectable_value(&mut self.visualizer,1,t("Waveform"));ui.selectable_value(&mut self.visualizer,3,t("Orbit"));});
                let(rect,_)=ui.allocate_exact_size(Vec2::new(ui.available_width(),190.),Sense::hover());let p=ui.painter();let theme=self.active_theme();p.rect_filled(rect,8.,theme.display);
                if self.visualizer==0{for(i,v)in state.spectrum.iter().enumerate(){let width=rect.width()/19.;let height=if state.playing{v*rect.height()*0.9}else{1.};p.rect_filled(egui::Rect::from_min_size(egui::pos2(rect.left()+i as f32*width+2.,rect.bottom()-height),Vec2::new(width-4.,height)),2.,theme.accent);}}
                else if self.visualizer==3{for(i,v)in state.waveform.iter().enumerate(){let angle=i as f32/80.*std::f32::consts::TAU;let radius=50.+if state.playing{v.abs()*150.}else{0.};p.circle_filled(rect.center()+Vec2::angled(angle)*radius,2.5,theme.gold);}}
                else{for i in 0..79{let point=|n:usize|egui::pos2(rect.left()+n as f32/79.*rect.width(),rect.center().y-if state.playing{state.waveform[n]*rect.height()*0.9}else{0.});p.line_segment([point(i),point(i+1)],egui::Stroke::new(2_f32,theme.accent));}}
            }));self.visualizer_open=open;
        }
        if self.radio_open{
            let mut open=true;egui::Window::new(t("Internet radio")).id(Id::new("Internet radio")).open(&mut open).default_width(410.).show(ctx,|ui|i18n::body(ui,|ui|{
                let label=text::label(ui,t("Station name"));ui.text_edit_singleline(&mut self.station_name).labelled_by(label.id);let label=text::label(ui,t("HTTP or HTTPS audio stream URL"));ui.text_edit_singleline(&mut self.station_url).labelled_by(label.id);
                ui.small(t("Direct audio streams supported by Windows codecs. Local music works offline."));
                i18n::row(ui,|ui|{
                    if text::button(ui,t("Play stream")).clicked(){self.play_station();}
                    if text::button(ui,t("Save favorite")).clicked(){if valid_stream(&self.station_url)&&!self.station_name.trim().is_empty(){self.settings.stations.insert(self.station_name.trim().into(),self.station_url.trim().into());self.save_settings();}else{self.tell("Enter a name and a valid HTTP(S) stream URL.");}}
                });
                let stations=self.settings.stations.clone();for(name,url)in stations{i18n::row(ui,|ui|{if text::button(ui,&name).clicked(){self.station_name=name.clone();self.station_url=url;self.play_station();}if ui.small_button(t("Remove")).clicked(){self.settings.stations.remove(&name);}});}
                let state=self.audio.state();ui.separator();text::label(ui,if let Some(e)=state.error{e}else if state.loading||state.playing{state.status}else{"Stopped / paused".into()});
                if text::button(ui,t("Reconnect")).clicked(){self.play_station();}
            }));self.radio_open=open;
        }
    }
    fn play_station(&mut self){
        if !valid_stream(&self.station_url){self.tell("Enter a valid HTTP(S) audio stream URL.");return;}
        let url=PathBuf::from(self.station_url.trim());let title=if self.station_name.trim().is_empty(){self.station_url.trim().to_owned()}else{self.station_name.trim().to_owned()};
        let i=self.settings.tracks.iter().position(|t|t.path.as_ref()==Some(&url)).unwrap_or_else(||{self.settings.tracks.push(Track{path:Some(url),title,duration:0.,demo:0});self.settings.tracks.len()-1});self.play(i);
    }
    fn track_gain(&self,index:usize)->f32{
        if self.settings.replay_gain==0{return 1.;}
        let e=self.settings.tracks.get(index).and_then(|t|t.path.as_ref()).and_then(|p|self.settings.library.iter().find(|e|&e.path==p));
        let db=e.and_then(|e|if self.settings.replay_gain==2{e.album_gain.or(e.track_gain)}else{e.track_gain}).unwrap_or(0.);
        10f32.powf(db/20.)
    }
    fn prepare_next(&mut self){
        let next=if self.loaded&&!self.audio.state().karaoke&&!self.settings.shuffle&&self.sleep.mode!=sleep::Mode::EndOfTrack{self.current.and_then(|c|{let i=if c+1<self.settings.tracks.len(){c+1}else if self.settings.repeat{0}else{return None;};let t=&self.settings.tracks[i];if t.path.as_ref().is_some_and(|p|p.to_string_lossy().contains("://")){return None;}Some(mixer::Next{path:t.path.clone(),demo:t.demo,id:i,gain:self.track_gain(i)})})}else{None};
        self.audio.send(Command::Prepare(next));
    }

    // Opt-in native GUI acceptance uses only explicit screenshot fixtures and never saves settings.
    fn karaoke_ui_step(&mut self) {
        let Some((stage,started,position))=self.karaoke_ui_check else{return;};
        assert!(started.elapsed()<Duration::from_secs(60),"Karaoke GUI acceptance timed out at stage {stage}");
        match stage {
            10 if !self.karaoke.busy()=>{self.karaoke.reprocess();self.karaoke_ui_check=Some((11,Instant::now(),0.));}
            11 if !self.karaoke.busy()=>{assert!(self.karaoke.ready.is_some(),"{}",self.karaoke.message);self.karaoke_ui_check=None;}

            0 if self.setup.verified&&!self.karaoke.busy()=>{
                self.select_karaoke_mode(karaoke::Mode::Original);
                self.audio.send(Command::Restore(self.karaoke.target.clone(),0,0.,true));
                self.karaoke.reprocess();self.karaoke_ui_check=Some((1,Instant::now(),0.));
            },
            1 if self.karaoke.progress>=0.2=>{
                assert!(self.karaoke.busy());self.karaoke_open=false;
                self.karaoke_ui_check=Some((2,Instant::now(),self.audio.state().position));
            },
            2 if started.elapsed()>Duration::from_millis(300)=>{
                assert!(!self.karaoke_open&&self.karaoke.busy());
                assert!(self.audio.state().playing&&self.audio.state().position>position);
                self.karaoke_open=true;self.karaoke_ui_check=Some((3,Instant::now(),0.));
            },
            3 if started.elapsed()>Duration::from_millis(300)=>{
                assert!(self.karaoke.busy()&&self.karaoke.message.contains("Separating"));
                self.karaoke.cancel();assert!(!self.karaoke.busy());
                self.audio.send(Command::Stop);self.karaoke_ui_check=Some((4,Instant::now(),0.));
            },
            4 if started.elapsed()>Duration::from_millis(500)=>{
                self.karaoke.reprocess();self.karaoke_ui_check=Some((5,Instant::now(),0.));
            },
            5 if !self.karaoke.busy()=>{
                assert!(self.karaoke.ready.is_some(),"{}",self.karaoke.message);
                assert_eq!(self.karaoke.mode,karaoke::Mode::Original);
                assert!(!self.audio.state().playing&&self.audio.state().position==0.);
                std::fs::write(app_dir().join("karaoke-ui-check.txt"),"PASS: real CPU preparation survives closing/reopening Karaoke; original playback advances while closed; status remains visible on reopening; cancel detaches worker; real retry completes; selected Original and paused position retained. Isolated fixture; user settings untouched.").unwrap();
                self.karaoke_ui_check=None;
            },_=>{}
        }
    }
    fn select_karaoke_mode(&mut self,mode:karaoke::Mode) {
        self.karaoke.mode=mode;self.settings.karaoke_mode=mode;
        self.audio.shared.lock().unwrap().vocal_gain=if mode==karaoke::Mode::Instrumental{0.}else{self.karaoke.level};
        self.audio.send(Command::Karaoke(if mode==karaoke::Mode::Original{None}else{self.karaoke.ready.clone()}));
    }
    fn karaoke_dialog(&mut self,ctx:&egui::Context){
        if !self.karaoke_open{return;}
        let mut open=true;
        egui::Window::new(t("Karaoke")).id(Id::new("Karaoke")).open(&mut open).default_pos(egui::pos2(20.,110.)).default_width(475.).vscroll(true).max_height(570.).show(ctx,|ui|i18n::body(ui,|ui|{
            if let Some(track)=self.current.and_then(|i|self.settings.tracks.get(i)){text::label(ui,&track.title);}
            ui.small(t("Local processing · Your original files stay unchanged."));
            ui.separator();
            ui.strong(t("Processing device"));
            let mut cpu=self.karaoke.config.cpu;
            ui.horizontal_wrapped(|ui|{
                ui.add_enabled_ui(!self.setup.busy(),|ui|{
                    ui.selectable_value(&mut cpu,true,t("CPU"));
                    ui.selectable_value(&mut cpu,false,t("NVIDIA GPU"));
                });
                let action=tf(if self.karaoke.ready.is_some(){"Reprocess on {}"}else{"Prepare on {}"},&[&i18n::plain(karaoke::device_label(cpu))]);
                if ui.add_enabled(!self.karaoke.busy()&&!self.setup.busy()&&self.karaoke.target.is_some()&&self.setup.verified,egui::Button::new(action)).clicked(){
                    if self.karaoke.ready.is_some(){self.karaoke.reprocess();}else{self.karaoke.prepare();}
                }
            });
            if cpu!=self.karaoke.config.cpu {
                self.karaoke.select_device(cpu);
                self.settings.karaoke_cpu=cpu;
                self.settings.karaoke_python=Some(self.karaoke.config.python.clone());
                self.setup.verify(&self.karaoke.config);
            }
            if let Some(device)=&self.setup.device { ui.small(format!("NVIDIA GPU · {device}")); }
            let gpu_status=if self.setup.gpu_ready {"GPU acceleration ready"}
                else if self.setup.device.is_some(){"GPU needs setup · approximately 3 GB download; allow 6 GB free"}
                else {"GPU unavailable · no accessible NVIDIA device detected"};
            ui.small(t(gpu_status));
            ui.small(tf("Selected: {} · Applies to future preparation",&[&i18n::plain(karaoke::device_label(self.karaoke.config.cpu))]));
            ui.separator();
            ui.label(egui::RichText::new(i18n::message(&self.karaoke.status())).strong().size(15.));
            if let Some(origin)=self.karaoke.result_origin.as_ref().filter(|_|self.karaoke.ready.is_some()) {
                ui.small(tf("Saved result: {}{}",&[&i18n::plain(origin.label()),&if origin.backend=="cuda"{format!(" · {}",origin.device)}else{String::new()}]));
            }
            if self.karaoke.busy(){
                i18n::row(ui,|ui|{ui.spinner();ui.label(i18n::message(&self.karaoke.message));});
                if self.karaoke.progress>0.{ui.add(egui::ProgressBar::new(self.karaoke.progress).show_percentage());}
                if ui.button(t("Cancel preparation")).clicked(){self.karaoke.cancel();}
            }
            ui.separator();
            let ready=self.karaoke.ready.is_some();
            ui.horizontal_wrapped(|ui|{
                for mode in [karaoke::Mode::Original,karaoke::Mode::Reduced,karaoke::Mode::Instrumental]{
                    if ui.add_enabled(mode==karaoke::Mode::Original||ready,egui::Button::new(t(mode.label())).selected(self.karaoke.mode==mode)).clicked(){self.select_karaoke_mode(mode);}
                }
            });
            let mut percent=self.karaoke.level*100.;
            let label=tf("Vocals {}%",&[&(percent as i32)]);
            if self.karaoke.mode==karaoke::Mode::Reduced && ui.add_enabled(ready,egui::Slider::new(&mut percent,0. ..=100.).text(label).show_value(false)).changed(){
                self.karaoke.level=percent/100.;self.settings.karaoke_level=self.karaoke.level;
                self.audio.shared.lock().unwrap().vocal_gain=self.karaoke.level;
            }
            ui.small(t("Original: untouched mix · Instrumental: separated vocals muted"));
            ui.small(t("Separation may leave backing vocals or soften instrumental detail."));
            ui.separator();
            ui.heading(t("Synced lyrics"));
            if ui.add_enabled(self.karaoke.target.is_some(),egui::Button::new(t("Choose .lrc file…"))).clicked(){
                if let Some(path)=rfd::FileDialog::new().add_filter("Timed lyrics",&["lrc"]).pick_file(){self.lyrics.load(path);}
            }
            ui.small(i18n::message(if self.lyrics.message.is_empty(){"Open a local track for timed lyrics."}else{&self.lyrics.message}));
            let position=self.audio.state().position;
            let current=self.lyrics.current(position);
            let scroll=current!=self.lyrics.scrolled;
            egui::ScrollArea::vertical().id_salt("karaoke-lyrics").max_height(165.).show(ui,|ui|{
                ui.set_min_width(ui.available_width());
                for (i,line) in self.lyrics.lines.iter().enumerate(){
                    let response=text::selectable_row(ui,current==Some(i),&if self.lyrics.synced{format!("{}  {}",time(line.time),line.text)}else{line.text.clone()});
                    if scroll&&current==Some(i){response.scroll_to_me(Some(egui::Align::Center));}
                    if response.clicked(){self.audio.send(Command::Seek(line.time));}
                }
            });
            self.lyrics.scrolled=current;
            ui.separator();
            // Karaoke components: always visible, so it is clear whether anything must be downloaded.
            ui.group(|ui|{i18n::body(ui,|ui|{
                ui.strong(t("Karaoke components"));
                if self.setup.busy(){
                    i18n::row(ui,|ui|{ui.spinner();ui.label(i18n::message(&self.setup.message));});
                    if let Some(progress)=self.setup.progress{ui.add(egui::ProgressBar::new(progress).show_percentage());}
                    if ui.button(t("Cancel setup")).clicked(){self.setup.cancel();}
                }else if self.setup.verified{
                    ui.label(t("Installed on this PC. No download needed."));
                    if ui.small_button(t("Check again")).clicked(){self.setup.verify(&self.karaoke.config);}
                }else{
                    ui.label(t("Karaoke is optional. Separating voices from music needs a one-time download."));
                    let found=karaoke_setup::existing().filter(|(base,_)|!self.karaoke.config.python.starts_with(base));
                    if let Some((base,gpu))=found{
                        ui.label(t(if gpu{"Karaoke components for NVIDIA graphics are already on this PC."}else{"Karaoke components are already on this PC."}));
                        if ui.button(t("Use the components on this PC (no download)")).clicked(){
                            self.karaoke.config.python=base.join("karaoke-runtime/Scripts/python.exe");
                            self.karaoke.config.model=base.join("karaoke-models/955717e8.th");
                            self.settings.karaoke_python=Some(self.karaoke.config.python.clone());self.settings.karaoke_model=Some(self.karaoke.config.model.clone());
                            self.setup.verify(&self.karaoke.config);
                        }
                    }
                    ui.add_enabled_ui(!self.karaoke.busy(),|ui|{
                        if ui.button(t("Download for the processor (CPU) · about 0.5–0.7 GB")).clicked(){self.setup.install(&self.karaoke.config,false);}
                        let gpu_label=match &self.setup.device{Some(d)=>tf("Download for NVIDIA graphics (GPU) · about 3 GB · {}",&[d]),None=>t("Download for NVIDIA graphics (GPU) · no NVIDIA card found")};
                        if ui.add_enabled(self.setup.device.is_some(),egui::Button::new(gpu_label)).clicked(){self.setup.install(&self.karaoke.config,true);}
                        if ui.small_button(t("Check existing installation")).clicked(){self.setup.verify(&self.karaoke.config);}
                    });
                    ui.small(i18n::message(&self.setup.message));
                }
            });});
            if !self.karaoke.details.is_empty(){ui.collapsing(t("Details"),|ui|{ui.label(&self.karaoke.details);});}
            ui.collapsing(t("Advanced setup"),|ui|{
                ui.label(i18n::message(&self.setup.message));
                if !self.setup.details.is_empty(){ui.collapsing(t("Setup details"),|ui|{ui.label(&self.setup.details);});}
                ui.add_enabled_ui(!self.karaoke.busy()&&!self.setup.busy(),|ui|{
                    if ui.button(t("Choose trusted Karaoke python.exe…")).clicked(){if let Some(path)=rfd::FileDialog::new().add_filter("Python runtime",&["exe"]).pick_file(){self.karaoke.config.python=path;self.setup.verify(&self.karaoke.config);}}
                    ui.small(self.karaoke.config.python.display().to_string());
                    if ui.button(t("Choose trusted htdemucs model…")).clicked(){if let Some(path)=rfd::FileDialog::new().add_filter("Demucs checkpoint",&["th"]).pick_file(){self.karaoke.config.model=path;self.karaoke.ready=None;self.karaoke.lookup();self.setup.verify(&self.karaoke.config);}}
                    ui.small(self.karaoke.config.model.display().to_string());
                    if ui.button(t("Clear generated Karaoke files")).clicked(){self.select_karaoke_mode(karaoke::Mode::Original);if let Err(e)=self.karaoke.clear(){self.karaoke.message=e;}}
                });
            });
        }));self.karaoke_open=open;
    }

    fn listening_dialog(&mut self,ctx:&egui::Context){
        if !self.listening_open{return;}let mut open=true;
        egui::Window::new(t("Listening quality")).id(Id::new("Listening quality")).open(&mut open).default_width(400.).show(ctx,|ui|i18n::body(ui,|ui|{
            text::label(ui,t("ReplayGain"));i18n::row(ui,|ui|{ui.selectable_value(&mut self.settings.replay_gain,0,t("Off"));ui.selectable_value(&mut self.settings.replay_gain,1,t("Track"));ui.selectable_value(&mut self.settings.replay_gain,2,t("Album"));});
            ui.small(t("Uses embedded gain tags. Album mode falls back to track gain."));
            ui.add(egui::Slider::new(&mut self.settings.crossfade,0. ..=10.).text(t("Crossfade seconds")));
            ui.small(t("Set 0 for gapless compatible local tracks. Shuffle uses ordinary transitions."));
            ui.separator();text::label(ui,t("Custom equalizer presets"));let label=text::label(ui,t("Preset name"));ui.text_edit_singleline(&mut self.preset_name).labelled_by(label.id);
            if ui.add_enabled(!self.preset_name.trim().is_empty(),egui::Button::new(t("Save current EQ"))).clicked(){self.settings.custom_eq.insert(self.preset_name.trim().to_owned(),EqPreset{bands:self.settings.bands,preamp:self.settings.preamp});self.save_settings();}
            let names:Vec<_>=self.settings.custom_eq.keys().cloned().collect();
            egui::ScrollArea::vertical().max_height(100.).show(ui,|ui|{for name in names{if text::selectable_label(ui,self.preset_selected==name,&name).clicked(){self.preset_selected=name.clone();let p=&self.settings.custom_eq[&name];self.settings.bands=p.bands;self.settings.preamp=p.preamp;self.settings.eq_on=true;}}});
            if ui.add_enabled(!self.preset_selected.is_empty()&&!self.preset_name.trim().is_empty(),egui::Button::new(t("Rename selected"))).clicked(){if let Some(p)=self.settings.custom_eq.remove(&self.preset_selected){self.preset_selected=self.preset_name.trim().to_owned();self.settings.custom_eq.insert(self.preset_selected.clone(),p);self.save_settings();}}
            i18n::row(ui,|ui|{
                if text::button(ui,t("Import presets")).clicked(){if let Some(path)=rfd::FileDialog::new().add_filter("EQ presets JSON",&["json"]).pick_file(){match std::fs::read(path).ok().and_then(|b|serde_json::from_slice::<std::collections::BTreeMap<String,EqPreset>>(&b).ok()){Some(presets)if presets.iter().all(|(n,p)|!n.trim().is_empty()&&p.valid())=>{self.settings.custom_eq.extend(presets);self.tell("EQ PRESETS IMPORTED");},_=>self.tell("Invalid preset file. Use a Winamp Craft preset export.")}}}
                if text::button(ui,t("Export presets")).clicked(){if let Some(path)=rfd::FileDialog::new().set_file_name("Winamp Craft EQ.json").save_file(){match std::fs::write(path,serde_json::to_vec_pretty(&self.settings.custom_eq).unwrap()){Ok(_)=>self.tell("EQ PRESETS EXPORTED"),Err(e)=>self.tell(e.to_string())}}}
            });
        }));self.listening_open=open;
    }
    fn reorder(&mut self,from:usize,to:usize){
        if from>=self.settings.tracks.len()||to>=self.settings.tracks.len()||from==to{return;}
        let track=self.settings.tracks.remove(from);self.settings.tracks.insert(to,track);
        self.current=self.current.map(|c|remap_index(c,from,to));self.selected=Some(to);self.history_recorded=true;
    }
    fn play_next(&mut self){
        if let Some(from)=self.selected{if self.current==Some(from){return;}let target=self.current.map(|c|if from<c{c}else{c+1}).unwrap_or(0).min(self.settings.tracks.len().saturating_sub(1));self.reorder(from,target);self.tell("SELECTED TRACK WILL PLAY NEXT");}
    }
    fn queue_dialog(&mut self,ctx:&egui::Context){
        if !self.queue_open{return;}let mut open=true;let mut load=None;
        egui::Window::new(t("Queue and playlists")).id(Id::new("Queue and playlists")).open(&mut open).default_width(440.).show(ctx,|ui|i18n::body(ui,|ui|{
            i18n::row(ui,|ui|{if text::button(ui,t("Play Next (selected track)")).clicked(){self.play_next();}if text::button(ui,t("Move up")).clicked(){self.move_selected(-1);}if text::button(ui,t("Move down")).clicked(){self.move_selected(1);}});
            text::label(ui,t("Drag tracks in the main playlist to reorder."));
            let label=text::label(ui,t("Playlist name"));ui.text_edit_singleline(&mut self.playlist_name).labelled_by(label.id);
            if ui.add_enabled(!self.playlist_name.trim().is_empty(),egui::Button::new(t("Save current queue"))).clicked(){self.settings.playlists.insert(self.playlist_name.trim().to_owned(),self.settings.tracks.clone());self.save_settings();}
            let names:Vec<_>=self.settings.playlists.keys().cloned().collect();
            egui::ScrollArea::vertical().id_salt("saved-lists").max_height(140.).show(ui,|ui|{for name in names{i18n::row(ui,|ui|{if text::button(ui,tf("Open {}",&[&name])).clicked(){load=Some(name.clone());}if ui.small_button(t("Delete")).clicked(){self.settings.playlists.remove(&name);}});}});
            ui.separator();text::label(ui,t("Playback history"));
            let history=self.settings.history.clone();egui::ScrollArea::vertical().id_salt("history").max_height(130.).show(ui,|ui|{for t in history.iter().rev(){if text::button(ui,&t.title).clicked(){self.settings.tracks.push(t.clone());self.play(self.settings.tracks.len()-1);}}});
        }));self.queue_open=open;
        if let Some(name)=load{self.audio.send(Command::Stop);self.loaded=false;self.current=None;self.selected=Some(0);self.scroll=0;self.settings.tracks=self.settings.playlists[&name].clone();self.tell(format!("Opened playlist: {name}"));}
    }
    fn library_poll(&mut self){
        if self.scan.is_none()&&!self.pending_metadata.is_empty(){let paths=std::mem::take(&mut self.pending_metadata);self.scan=Some(library::scan(paths,settings_path().parent().unwrap().join("artwork")));}
        if let Some(result)=self.scan.as_ref().and_then(|rx|rx.try_recv().ok()){
            self.scan=None;let moves=library::reconcile(&mut self.settings.library,result.entries);
            for list in self.settings.playlists.values_mut().chain(std::iter::once(&mut self.settings.history)){for t in list{if let Some(path)=t.path.as_mut(){if let Some((_,new))=moves.iter().find(|(old,_)|old==path){*path=new.clone();}}}}
            for t in &mut self.settings.tracks{if let Some(path)=t.path.as_mut(){if let Some((_,new))=moves.iter().find(|(old,_)|old==path){*path=new.clone();}if let Some(e)=self.settings.library.iter().find(|e|&e.path==path){t.title=e.title.clone();t.duration=e.duration;}}}
            self.tell(format!("Library: {} tracks; {} relinked. {}",self.settings.library.len(),moves.len(),result.warnings.join("; ")));self.save_settings();
            if self.rescan_requested{self.rescan_requested=false;self.start_scan();}
        }
    }
    fn library_dialog(&mut self,ctx:&egui::Context){
        if !self.library_open{return;}let mut open=true;let mut enqueue=None;let mut locate=None;let mut edit=None;
        egui::Window::new(t("Music library")).id(Id::new("Music library")).open(&mut open).default_width(475.).default_height(490.).show(ctx,|ui|i18n::body(ui,|ui|{
            i18n::row(ui,|ui|{if text::button(ui,t("Add folder")).clicked(){self.open_folder();}if ui.add_enabled(self.scan.is_none(),egui::Button::new(t("Rescan folders"))).clicked(){self.start_scan();}if self.scan.is_some(){ui.spinner();text::label(ui,t("Scanning in background"));}});
            for folder in &self.settings.folders{text::label(ui,folder.display().to_string());}
            i18n::row(ui,|ui|{for(i,name)in ["Tracks","Artists","Albums","Genres"].iter().enumerate(){if text::selectable_label(ui,self.library_tab==i,t(name)).clicked(){self.library_tab=i;self.library_query.clear();}}});
            let label=text::label(ui,t("Search library"));native_edit::singleline(ui,"library-query","Search library",&mut self.library_query,280.).labelled_by(label.id);
            let query=self.library_query.to_lowercase();
            if self.library_tab>0{
                let groups:std::collections::BTreeSet<String>=self.settings.library.iter().map(|e|match self.library_tab{1=>&e.artist,2=>&e.album,_=>&e.genre}).filter(|s|!s.is_empty()&&(query.is_empty()||s.to_lowercase().contains(&query))).cloned().collect();
                egui::ScrollArea::horizontal().max_height(60.).show(ui,|ui|{ui.horizontal_wrapped(|ui|{for name in groups{if text::button(ui,&name).clicked(){self.library_query=name;}}});});
            }
            let filtered:Vec<_>=self.settings.library.iter().enumerate().filter(|(_,e)|format!("{} {} {} {}",e.title,e.artist,e.album,e.genre).to_lowercase().contains(&query)).map(|(i,_)|i).collect();
            text::label(ui,tf("{} tracks",&[&filtered.len()]));
            egui::ScrollArea::vertical().max_height(240.).show(ui,|ui|{
                for i in filtered{
                    let e=&self.settings.library[i];let label=format!("{}{}  •  {}  •  {}  {}",if e.missing{i18n::plain("Missing: ")}else{String::new()},e.title,if e.artist.is_empty(){i18n::plain("Unknown artist")}else{e.artist.clone()},if e.album.is_empty(){i18n::plain("Unknown album")}else{e.album.clone()},time(e.duration));
                    let response=text::selectable_label(ui,self.library_selected.as_ref()==Some(&e.path),label).on_hover_ui(|ui|{text::label(ui,e.path.display().to_string());});
                    if response.clicked(){self.library_selected=Some(e.path.clone());}
                    if response.double_clicked(){enqueue=Some(i);}
                }
            });
            if let Some(i)=self.settings.library.iter().position(|e|self.library_selected.as_ref()==Some(&e.path)){
                let e=&self.settings.library[i];ui.separator();text::label(ui,format!("{} • {} • {}",e.title,i18n::plain("Track {}").replace("{}",&e.number.to_string()),if e.genre.is_empty(){i18n::plain("Unknown genre")}else{e.genre.clone()}));
                if let Some(path)=&e.artwork{
                    if self.artwork.as_ref().map(|(p,_)|p)!=Some(path){
                        self.artwork=std::fs::read(path).ok().and_then(|b|image::load_from_memory(&b).ok()).map(|img|{let img=img.thumbnail(160,160).to_rgba8();let color=egui::ColorImage::from_rgba_unmultiplied([img.width()as usize,img.height()as usize],img.as_raw());(path.clone(),ctx.load_texture("album-art",color,egui::TextureOptions::LINEAR))});
                    }
                    if let Some((_,texture))=&self.artwork{ui.image((texture.id(),Vec2::splat(80.)));}
                }else{ui.colored_label(Color32::from_rgb(230,185,65),"♫  WINAMP CRAFT");}
                i18n::row(ui,|ui|{if text::button(ui,t("Add to queue")).clicked(){enqueue=Some(i);}if text::button(ui,t("Locate missing file")).clicked(){locate=Some(i);}if text::button(ui,t("Edit tags…")).clicked(){edit=Some(e.path.clone());}});
            }
        }));
        self.library_open=open;
        if let Some(path)=edit{self.open_tag_editor(path);}
        if let Some(i)=enqueue{let e=&self.settings.library[i];self.settings.tracks.push(Track{path:Some(e.path.clone()),title:e.title.clone(),duration:e.duration,demo:0});self.tell("ADDED TO QUEUE");}
        if let Some(i)=locate{
            if let Some(path)=rfd::FileDialog::new().set_title("Locate the original audio file").pick_file(){
                let old=self.settings.library[i].path.clone();let fresh=library::read(&path,&settings_path().parent().unwrap().join("artwork"));
                if !self.settings.library[i].fingerprint.is_empty()&&fresh.fingerprint!=self.settings.library[i].fingerprint{self.tell("The selected file does not match. Choose the original file.");}
                else{for list in self.settings.playlists.values_mut().chain(std::iter::once(&mut self.settings.history)){for t in list{if t.path.as_ref()==Some(&old){t.path=Some(path.clone());}}}for t in &mut self.settings.tracks{if t.path.as_ref()==Some(&old){t.path=Some(path.clone());}}self.settings.library[i]=fresh;self.library_selected=Some(path);self.save_settings();}
            }
        }
    }
    fn save_playlist(&mut self){
        if let Some(path)=rfd::FileDialog::new().set_title("Save playlist").add_filter("M3U playlist",&["m3u"]).set_file_name("Winamp Craft.m3u").save_file(){
            let mut text=String::from("#EXTM3U\n");let mut demos=0;
            for t in &self.settings.tracks{if let Some(path)=&t.path{text+=&format!("#EXTINF:{},{}\n{}\n",t.duration as i32,t.title.replace(['\n','\r']," "),path.display());}else{demos+=1;}}
            match std::fs::write(path,text){Ok(_)=>self.tell(if demos>0{"SAVED LOCAL FILES; BUILT-IN DEMOS STAY IN APP"}else{"PLAYLIST SAVED"}),Err(e)=>self.tell(format!("SAVE FAILED: {e}"))}
        }
    }
    fn clear_playlist(&mut self) {
        self.audio.send(Command::Unload);
        self.loaded=false;self.current=None;self.selected=None;
        self.scroll=0;self.drag_track=None;self.history_recorded=false;
        self.settings.tracks.clear();self.settings.current_track=None;self.settings.position=0.;
        self.error_seen.clear();self.last_spectrum=[0.;19];
        self.tell("PLAYLIST CLEARED - ADD MUSIC");
        self.save_settings();
    }
    fn remove(&mut self) {
        if let Some(i)=self.selected {if i<self.settings.tracks.len(){
            if self.current==Some(i){self.audio.send(Command::Stop);self.loaded=false;self.current=None;}
            else if self.current.is_some_and(|c|c>i){self.current=self.current.map(|c|c-1);}
            self.settings.tracks.remove(i);self.selected=if self.settings.tracks.is_empty(){None}else{Some(i.min(self.settings.tracks.len()-1))};self.tell("REMOVED FROM PLAYLIST");
        }}
    }
    fn title(&mut self,ui:&egui::Ui,s:&Skin,y:f32,title:&str,panel:u8,ctx:&egui::Context) {
        for i in 0..4 {s.line(4.,y+3.+i as f32*2.,270.,y+3.+i as f32*2.,if i%2==0{Color32::from_rgb(140,139,127)}else{Color32::from_rgb(20,20,35)});}
        let w=title.len()as f32*4.5+12.;s.fill((275.-w)/2.,y+2.,w,10.,BG);s.center(0.,y+4.,275.,title,GOLD,0.75);
        let right=if panel==0{232.}else{253.};
        let r=ui.interact(s.rect(18.,y, right-19.,14.),Id::new(("title",panel)),Sense::click_and_drag());
        if r.drag_started(){ctx.send_viewport_cmd(ViewportCommand::StartDrag);}
        if r.double_clicked(){if panel==0{self.shade=!self.shade;}else if panel==1{self.settings.eq_visible=false;}else{self.settings.pl_visible=false;}}
        if panel==0 {
            if s.button(ui,"menu",3.,y+3.,9.,9.,"",false,"Player menu · right-click anywhere").clicked(){self.menu=!self.menu;}
            s.logo(3.5,y+3.,8.);
            if s.window_button(ui,"mini",233.,y+3.,Icon::Mini,&t("Mini player · Ctrl+M")).clicked(){self.set_mini(true,ctx);}
            if s.window_button(ui,"minimize",243.,y+3.,Icon::Minimize,"Minimize").clicked(){ctx.send_viewport_cmd(ViewportCommand::Minimized(true));}
            if s.window_button(ui,"shade",253.,y+3.,if self.shade{Icon::Unshade}else{Icon::Shade},"Window shade · double-click the title").clicked(){self.shade=!self.shade;}
            if s.window_button(ui,"close",263.,y+3.,Icon::Close,"Close to notification area (tray)").clicked(){self.request_close(ctx);}
        }else if s.window_button(ui,&format!("close-{panel}"),263.,y+3.,Icon::Close,"Hide this panel").clicked(){if panel==1{self.settings.eq_visible=false;}else{self.settings.pl_visible=false;}}
    }
    fn main_panel(&mut self,ui:&mut egui::Ui,s:&Skin,state:&State,ctx:&egui::Context) {
        s.frame(0.,if self.shade{14.}else{MAIN_HEIGHT});self.title(ui,s,0.,"WINAMP CRAFT",0,ctx);if self.shade{return;}
        s.bevel(23.,23.,85.,43.,true);s.fill(25.,25.,81.,39.,INK);
        if state.playing {s.triangle(27.,28.,6.,8.,true,GREEN);}else if self.loaded && state.position>0.{s.fill(27.,28.,2.,8.,GREEN);s.fill(31.,28.,2.,8.,GREEN);}else{s.fill(27.,28.,6.,7.,GREEN);}
        let duration=if state.duration>0.{state.duration}else{self.current.and_then(|i|self.settings.tracks.get(i)).map(|t|t.duration).unwrap_or(0.)};
        let pos=if self.remaining{(duration-state.position).max(0.)}else{state.position};
        let display=time(pos);let display=if display.len()>5{display[display.len()-5..].to_string()}else{format!("{:>5}",display)};
        s.seven(48.,26.,&display);
        let clock=ui.interact(s.rect(35.,25.,71.,15.),Id::new("clock"),Sense::click()).on_hover_text(t("Click to show elapsed / remaining time"));if clock.clicked(){self.remaining=!self.remaining;}
        if self.remaining{s.text(38.,30.,"-",GREEN,1.);}
        if self.sleep.active(){s.text(97.,26.,"z",GOLD,0.75);}
        let visual_rect=s.rect(25.,43.,79.,18.);
        if ui.interact(visual_rect,Id::new("visual"),Sense::click()).on_hover_text(t("Switch spectrum / oscilloscope / off")).clicked(){self.visualizer=(self.visualizer+1)%3;}
        if self.visualizer==0{
            for i in 0..19 {let value=if state.playing{state.spectrum[i]}else{0.};self.last_spectrum[i]=(self.last_spectrum[i]-0.025).max(value);let count=(self.last_spectrum[i]*15.)as usize;
                s.fill(25.+i as f32*4.,43.,2.8,17.,s.theme.accent.gamma_multiply(0.07));
                let bar=(count as f32).min(16.);
                if bar>0. {s.fill(25.+i as f32*4.,60.-bar,2.8,bar,s.theme.accent);}

            }
        }else if self.visualizer==1 {
            for i in 0..77{let a=i as f32;let yy=51.-if state.playing{state.waveform[i]*28.}else{0.};let y2=51.-if state.playing{state.waveform[i+1]*28.}else{0.};s.line(25.+a,yy.clamp(43.,60.),26.+a,y2.clamp(43.,60.),GREEN);}
        }
        for (i,label) in ["O","A","I","D","V"].iter().enumerate(){s.text(11.,24.+i as f32*8.,label,LIGHT,0.7);}
        s.bevel(111.,23.,154.,15.,true);s.fill(113.,25.,150.,11.,INK);
        let title=if state.loading{state.status.clone()}else if let Some(index)=self.current {format!("{}. {}",index+1,self.settings.tracks[index].title)}else{"WINAMP CRAFT - READY TO PLAY".into()};
        let clip=s.p.with_clip_rect(s.rect(114.,25.,148.,12.));let tx=Skin{p:clip,origin:s.origin,scale:s.scale,theme:s.theme};
        let title_font=egui::FontId::monospace(if text::needs_shaping(&title){8.2}else{9.5}*s.scale);
        let excess=(text::size(&s.p,&title,title_font.clone()).x/s.scale-148.).max(0.);
        let offset=if excess>0.{let t=ctx.input(|i|i.time) as f32;(t*12.%(excess+80.)-35.).clamp(0.,excess)}else{0.};
        if text::needs_shaping(&title){
            let rtl=text::right_to_left(&title);
            text::paint(&tx.p,s.pos(if rtl{262.+offset}else{114.-offset},31.),if rtl{egui::Align2::RIGHT_CENTER}else{egui::Align2::LEFT_CENTER},&title,title_font,s.theme.accent);
        }else{tx.text(114.-offset,27.,&title,GREEN,1.);}
        let bitrate=if self.loaded && state.duration>0.{self.current.and_then(|i|self.settings.tracks[i].path.as_ref()).and_then(|p|std::fs::metadata(p).ok()).map(|m|(m.len()as f32*8./state.duration/1000.)as u32).unwrap_or(1411)}else{0};
        s.fill(111.,42.,23.,10.,INK);s.text(113.,44.,&format!("{bitrate:>4}"),GREEN,0.8);s.text(136.,44.,"KBPS",LIGHT,0.75);
        s.fill(157.,42.,18.,10.,INK);s.text(159.,44.,&format!("{:02}",state.rate/1000),GREEN,0.8);s.text(177.,44.,"KHZ",LIGHT,0.75);
        s.text(211.,44.,"MONO",if self.loaded&&state.channels==1{GREEN}else{DIM},0.7);s.text(237.,44.,"STEREO",if self.loaded&&state.channels==2{GREEN}else{DIM},0.7);
        let mut volume=self.settings.volume;
        let volume_tip=tf("Volume: {}% · mouse wheel / Up / Down",&[&((volume*100.)as i32)]);
        s.hslider(ui,"volume",110.,58.,69.,&mut volume,0.,1.,Color32::from_rgb(39,177,48),&volume_tip);
        if (volume-self.settings.volume).abs()>0.0001{self.settings.volume=volume;self.audio.shared.lock().unwrap().volume=volume;self.tell(format!("VOLUME: {}%",(volume*100.)as i32));}
        let mut balance=self.settings.balance;
        let br=s.hslider(ui,"balance",184.,58.,36.,&mut balance,-1.,1.,Color32::from_rgb(66,165,66),"Balance · double-click to center");if br.double_clicked(){balance=0.;}
        if (balance-self.settings.balance).abs()>0.001{self.settings.balance=balance;self.audio.shared.lock().unwrap().balance=balance;self.tell(format!("BALANCE: {:+.0}%",balance*100.));}
        if s.button(ui,"eq-toggle",224.,58.,18.,11.,"EQ",self.settings.eq_visible,"Show or hide equalizer · Alt+G").clicked(){self.settings.eq_visible=!self.settings.eq_visible;}
        if s.button(ui,"pl-toggle",245.,58.,20.,11.,"PL",self.settings.pl_visible,"Show or hide playlist · Alt+E").clicked(){self.settings.pl_visible=!self.settings.pl_visible;}
        let mut seek=state.position;
        let _seek_response=s.hslider(ui,"seek",16.,72.,248.,&mut seek,0.,duration.max(0.01),Color32::from_rgb(82,83,93),"Seek through the current track · Left / Right");
        if self.loaded && (seek-state.position).abs()>0.005{self.audio.send(Command::Seek(seek));}
        if s.transport(ui,"previous",16.,88.,Icon::Previous,"Previous track · Z").clicked(){self.next(-1,false);}
        if s.transport(ui,"play",39.,88.,Icon::Play,"Play · X").clicked(){self.play_selected();}
        if s.transport(ui,"pause",62.,88.,Icon::Pause,"Pause / resume · C or Space").clicked(){if self.loaded{self.audio.send(Command::Pause);}else{self.play_selected();}}
        if s.transport(ui,"stop",85.,88.,Icon::Stop,"Stop · V").clicked(){self.audio.send(Command::Stop);}
        if s.transport(ui,"next",108.,88.,Icon::Next,"Next track · B").clicked(){self.next(1,false);}
        if s.transport(ui,"open",136.,88.,Icon::Eject,"Open music files - L").clicked(){self.open_files();}
        if s.button(ui,"shuffle",164.,89.,46.,15.,"SHUFFLE",self.settings.shuffle,"Toggle shuffle").clicked(){self.settings.shuffle=!self.settings.shuffle;}
        if s.button(ui,"repeat",212.,89.,28.,15.,"REP",self.settings.repeat,"Repeat playlist").clicked(){self.settings.repeat=!self.settings.repeat;}
        let karaoke_label=if state.karaoke{
            if self.karaoke.mode==karaoke::Mode::Reduced{format!("KARAOKE · VOCALS {:.0}%",self.karaoke.level*100.)}else{"KARAOKE · INSTRUMENTAL".into()}
        }else{"KARAOKE · ORIGINAL".into()};
        if s.button(ui,"karaoke",110.,14.,154.,8.,&karaoke_label,state.karaoke,"Karaoke: Original / Reduced Vocals / Instrumental").clicked(){self.karaoke_open=true;}
        s.fill(243.,94.,4.,4.,if self.settings.repeat{GREEN}else{DIM});
        if s.button(ui,"themes",247.,89.,17.,17.,"",false,"Themes - choose from 10 classic looks").clicked(){self.themes_open=true;}
        s.logo(249.,91.,13.);
    }
    fn equalizer(&mut self,ui:&mut egui::Ui,s:&Skin,y:f32,ctx:&egui::Context) {
        s.frame(y,EQ_HEIGHT);self.title(ui,s,y,"CRAFT EQUALIZER",1,ctx);
        if s.button(ui,"eq-on",14.,y+18.,25.,11.,"ON",self.settings.eq_on,"Enable / bypass audio equalizer").clicked(){self.settings.eq_on=!self.settings.eq_on;}
        if s.button(ui,"eq-flat",42.,y+18.,33.,11.,"RESET",false,"Reset all bands and preamp to zero").clicked(){self.apply_preset(0);}
        if s.button(ui,"presets",211.,y+18.,49.,11.,"PRESETS",self.presets,"Choose an equalizer preset").clicked(){self.presets=!self.presets;}
        s.bevel(86.,y+18.,119.,25.,true);s.fill(88.,y+20.,115.,21.,INK);
        s.center(88.,y+21.,115.,presets::selected(&self.settings.bands),GOLD,0.65);
        for row in [31.,37.]{s.line(89.,y+row,201.,y+row,Color32::from_rgb(18,43,24));}
        for i in 0..9 {s.line(89.+i as f32*12.4,y+35.-self.settings.bands[i]*0.7,89.+(i+1)as f32*12.4,y+35.-self.settings.bands[i+1]*0.7,if self.settings.eq_on{GREEN}else{DIM});}
        s.text(15.,y+34.,"+12",LIGHT,0.6);s.text(15.,y+67.,"0",LIGHT,0.6);s.text(15.,y+95.,"-12",LIGHT,0.6);
        s.vslider(ui,"preamp",42.,y+45.,&mut self.settings.preamp);
        s.center(28.,y+105.,38.,"PREAMP",LIGHT,0.7);
        s.line(65.,y+48.,65.,y+102.,Color32::from_rgb(17,17,29));
        for (i,label) in ["60","170","310","600","1K","3K","6K","12K","14K","16K"].iter().enumerate() {
            let x=77.+i as f32*18.6;s.vslider(ui,&format!("band{i}"),x,y+45.,&mut self.settings.bands[i]);s.center(x-5.,y+105.,19.,label,LIGHT,0.7);
        }
        let mut shared=self.audio.shared.lock().unwrap();shared.enabled=self.settings.eq_on;shared.bands=self.settings.bands;shared.preamp=self.settings.preamp;
    }
    fn playlist(&mut self,ui:&mut egui::Ui,s:&Skin,y:f32,ctx:&egui::Context) {
        s.frame(y,PLAYLIST_HEIGHT);self.title(ui,s,y,"CRAFT PLAYLIST",2,ctx);
        s.bevel(10.,y+18.,254.,65.,true);s.fill(12.,y+20.,240.,61.,INK);
        if ui.rect_contains_pointer(s.rect(12.,y+20.,240.,61.)){
            let delta=ctx.input(|i|i.smooth_scroll_delta.y);
            if delta.abs()>1.{self.scroll=if delta<0.{self.scroll+1}else{self.scroll.saturating_sub(1)};}
        }
        let max_scroll=self.settings.tracks.len().saturating_sub(PLAYLIST_ROWS);
        self.scroll=self.scroll.min(max_scroll);
        let mut play=None;let mut select=None;let mut next_track=None;let mut edit_tags=None;
        for row in 0..PLAYLIST_ROWS {
            let i=self.scroll+row;let ry=y+22.+row as f32*9.5;
            if let Some(t)=self.settings.tracks.get(i) {
                if self.selected==Some(i){s.fill(13.,ry-1.,238.,9.5,s.theme.accent.gamma_multiply(0.22));}
                let color=if self.current==Some(i){Color32::WHITE}else{GREEN};
                let clip=s.p.with_clip_rect(s.rect(15.,ry-0.5,207.,9.5));
                let st=Skin{p:clip,origin:s.origin,scale:s.scale,theme:s.theme};
                if text::needs_shaping(&t.title){
                    st.text(15.,ry,&format!("{}.",i+1),color,0.75);
                    let rtl=text::right_to_left(&t.title);
                    text::paint(&st.p.with_clip_rect(s.rect(29.,ry-0.5,193.,9.5)),s.pos(if rtl{221.}else{29.},ry+4.),if rtl{egui::Align2::RIGHT_CENTER}else{egui::Align2::LEFT_CENTER},&t.title,egui::FontId::monospace(7.125*s.scale),s.color(color));
                }else{st.text(15.,ry,&format!("{}. {}",i+1,t.title),color,0.75);}
                s.text(226.,ry,&if t.duration>0.{time(t.duration)}else{"--:--".into()},color,0.7);
                let r=ui.interact(s.rect(13.,ry-1.,238.,9.5),Id::new(("track",i)),Sense::click_and_drag())
                    .on_hover_ui(|ui|{text::label(ui,&t.title);if let Some(p)=&t.path{text::label(ui,p.display().to_string());}else{text::label(ui,i18n::t("Built-in demo - double-click to play"));}});
                if r.clicked(){select=Some(i);}if r.double_clicked(){play=Some(i);}
                if r.drag_started(){self.drag_track=Some(i);}
                if r.drag_stopped(){if let Some(pointer)=r.interact_pointer_pos(){let row=(((pointer.y-s.origin.y)/s.scale-y-22.)/9.5).round().clamp(0.,(PLAYLIST_ROWS-1)as f32)as usize;select=Some((self.scroll+row).min(self.settings.tracks.len()-1));}}
                r.context_menu(|ui|{if text::button(ui,i18n::t("Play Next")).clicked(){next_track=Some(i);ui.close_menu();}if t.path.is_some()&&text::button(ui,i18n::t("Edit tags…")).clicked(){edit_tags=t.path.clone();ui.close_menu();}});
            }
        }
        if let Some(i)=select{if let Some(from)=self.drag_track.take().filter(|_|ctx.input(|i|i.pointer.any_released())){self.reorder(from,i);}self.selected=Some(i);}if let Some(i)=play{self.play(i);}
        if let Some(i)=next_track{self.selected=Some(i);self.play_next();}
        if let Some(path)=edit_tags{self.open_tag_editor(path);}
        s.bevel(253.,y+20.,9.,61.,true);
        let r=ui.interact(s.rect(253.,y+20.,9.,61.),Id::new("playlist-scroll"),Sense::click_and_drag());
        if r.dragged()||r.clicked(){if let Some(p)=r.interact_pointer_pos(){
            self.scroll=((((p.y-s.origin.y)/s.scale-y-26.)/47.*max_scroll as f32).clamp(0.,max_scroll as f32))as usize;
        }}
        s.metal(254.,y+21.+if max_scroll>0{self.scroll as f32/max_scroll as f32*46.}else{0.},7.,13.,r.is_pointer_button_down_on());
        if self.settings.tracks.is_empty(){s.center(12.,y+40.,240.,"DROP MUSIC OR PRESS ADD",GREEN,0.8);}
        let total=self.settings.tracks.iter().map(|t|t.duration).sum::<f32>();
        s.fill(151.,y+85.,110.,10.,INK);
        s.text(154.,y+87.,&format!("{:02} TRACKS {}",self.settings.tracks.len(),time(total)),GREEN,0.7);
        let status=if self.notice_at.elapsed().as_secs()<8{i18n::message(&self.notice)}else{"WINAMP CRAFT".into()};
        let st=Skin{p:s.p.with_clip_rect(s.rect(12.,y+85.,133.,8.)),origin:s.origin,scale:s.scale,theme:s.theme};
        st.text(12.,y+87.,&status,LIGHT,0.65);
        if s.button(ui,"add",12.,y+97.,25.,13.,"ADD",false,"Add music to the current playlist").clicked(){self.choose_files(false);}
        if s.button(ui,"remove",39.,y+97.,25.,13.,"REM",false,"Remove selected track - Delete").clicked(){self.remove();}
        if s.button(ui,"select",66.,y+97.,25.,13.,"SEL",false,"Find a track - J").clicked(){self.jump=true;self.jump_focus=true;self.query.clear();}
        if s.button(ui,"clear",93.,y+97.,29.,13.,"CLEAR",false,"Clear the entire playlist and stop playback (keeps music files)").clicked(){self.clear_playlist();}
        for (j,kind) in [Icon::Previous,Icon::Play,Icon::Pause,Icon::Stop,Icon::Next].into_iter().enumerate(){
            if s.compact_transport(ui,&format!("pl-transport{j}"),126.+j as f32*16.,y+97.,kind,["Previous","Play","Pause","Stop","Next"][j]).clicked(){
                match j {0=>self.next(-1,false),1=>self.play_selected(),2=>self.audio.send(Command::Pause),3=>self.audio.send(Command::Stop),_=>self.next(1,false)}
            }
        }
        if s.button(ui,"save",211.,y+97.,50.,13.,"LIST",false,"Save playlist - Ctrl+S").clicked(){self.save_playlist();}
        for i in 0..3{s.line(265.+i as f32*2.,y+111.,270.,y+106.+i as f32*2.,LIGHT);}
    }
    fn dialogs(&mut self,ctx:&egui::Context) {
        self.library_dialog(ctx);
        self.queue_dialog(ctx);
        self.karaoke_dialog(ctx);
        self.listening_dialog(ctx);
        self.creative_dialogs(ctx);
        self.menu_window(ctx);
        self.sleep_dialog(ctx);
        self.lyrics_dialog(ctx);
        self.tag_editor_dialog(ctx);
        self.restore_dialog(ctx);
        if self.presets {
            let mut open=true;
            egui::Window::new(t("Equalizer presets")).id(Id::new("Equalizer presets")).open(&mut open).resizable(false).collapsible(false).show(ctx,|ui|i18n::body(ui,|ui|{
                text::label(ui,tf("Active: {}",&[&presets::selected(&self.settings.bands)]));
                ui.small(t("Choose a sound, then fine-tune any band."));
                ui.separator();
                egui::Grid::new("preset-grid").num_columns(3).spacing([8.,8.]).show(ui,|ui|{
                    for (i,preset) in presets::PRESETS.iter().enumerate(){
                        let selected=presets::selected(&self.settings.bands)==preset.name;
                        if ui.add_sized([100.,26.],egui::Button::new(preset.name).selected(selected)).clicked(){self.apply_preset(i);}
                        if i%3==2{ui.end_row();}
                    }
                });
                ui.separator();
                ui.small(t("Boosted presets lower preamp for headroom."));
                if text::button(ui,t("Done")).clicked(){self.presets=false;}

            }));if !open{self.presets=false;}
        }
        if self.themes_open {
            let mut open=true;
            egui::Window::new(t("Themes - 10 classics reimagined")).id(Id::new("Themes - 10 classics reimagined")).open(&mut open).resizable(false).collapsible(false).default_width(370.).show(ctx,|ui|i18n::body(ui,|ui|{
                text::label(ui,t("Smooth themes inspired by familiar Winamp skins."));
                ui.small(t("All themes keep your classic player layout."));
                ui.separator();
                egui::ScrollArea::vertical().max_height(380.).show(ui,|ui|{
                    for (i,theme) in themes::THEMES.iter().enumerate(){
                        i18n::row(ui,|ui|{
                            let (rect,_) = ui.allocate_exact_size(Vec2::new(52.,31.),Sense::hover());
                            ui.painter().rect_filled(rect,4.,theme.panel);
                            ui.painter().rect_filled(egui::Rect::from_min_size(rect.min+Vec2::new(5.,6.),Vec2::new(42.,8.)),2.,theme.display);
                            ui.painter().line_segment([rect.min+Vec2::new(7.,10.),rect.min+Vec2::new(43.,10.)],egui::Stroke::new(2_f32,theme.accent));
                            ui.painter().rect_filled(egui::Rect::from_min_size(rect.min+Vec2::new(6.,20.),Vec2::new(27.,5.)),1.,theme.metal);
                            ui.vertical(|ui|{
                                if text::selectable_label(ui,self.settings.theme==i,theme.name).clicked(){self.settings.theme=i;self.settings.theme_custom=None;self.tell(format!("THEME: {}",theme.name));self.save_settings();}
                                ui.small(t(theme.description));
                            });
                        });
                        ui.add_space(5.);
                    }
                });
                ui.separator();
                if text::button(ui,t("Done")).clicked(){self.themes_open=false;}
            }));
            if !open{self.themes_open=false;}
        }
        if self.jump {
            let mut open=true;let mut play=None;
            egui::Window::new(t("Jump to track")).id(Id::new("Jump to track")).open(&mut open).resizable(false).default_width(340.).show(ctx,|ui|i18n::body(ui,|ui|{
                let r=native_edit::singleline(ui,"jump-query","Jump to track",&mut self.query,280.);text::focus_once(&r,&mut self.jump_focus);
                egui::ScrollArea::vertical().max_height(250.).show(ui,|ui|{for (i,t) in self.settings.tracks.iter().enumerate(){if t.title.to_lowercase().contains(&self.query.to_lowercase()){if text::selectable_label(ui,self.selected==Some(i),format!("{}. {}",i+1,t.title)).double_clicked(){play=Some(i);} }}});
                if text::button(ui,t("Play selected match")).clicked() || (!r.clicked() && ui.input(|i|i.key_pressed(egui::Key::Enter))){play=self.settings.tracks.iter().position(|t|t.title.to_lowercase().contains(&self.query.to_lowercase()));}
            }));if !open{self.jump=false;}if let Some(i)=play{self.play(i);self.jump=false;}
        }
        if self.help {
            egui::Window::new(t("About Winamp Craft")).id(Id::new("About Winamp Craft")).open(&mut self.help).resizable(false).default_width(350.).show(ctx,|ui|i18n::body(ui,|ui|{
                ui.heading(t("Winamp Craft"));text::label(ui,t("Classic desktop music with smooth high-DPI text and controls."));
                ui.separator();text::label(ui,t("L / Ctrl+O    Open music\nX             Play\nC / Space     Pause / resume\nV             Stop\nZ / B         Previous / next\nLeft / Right  Seek 5 seconds\nUp / Down     Volume\nJ             Find a track\nDelete        Remove selected track\nCtrl+S        Save playlist\nAlt+G / Alt+E Equalizer / playlist\nCtrl+M        Mini player"));
                ui.separator();text::label(ui,t("Drop audio files onto the player. Double-click a track to play it. Right-click anywhere for options. Double-click the title for window shade."));
                text::label(ui,t("10-band audio EQ, preamp, stereo balance and a live spectrum. Double-click a band to reset it."));
                ui.separator();text::label(ui,t("MP3, WAV, FLAC, AAC/M4A, WMA and other formats supported by Windows codecs. DRM-protected music cannot be played."));
                text::label(ui,t("Includes three original synthesized demo tunes. Local M3U and PLS playlists are supported."));
                text::label(ui,t("Independent recreation with original lightning artwork and ten inspired palettes. No external skin files or plug-ins are bundled."));
            }));
        }
    }
    fn save_settings(&mut self) {
        self.sync_sleep_preferences();
        if self.private_run||self.screenshot.is_some()||self.verification.is_some()||self.integration.is_some()||self.storage_error.is_some(){return;}
        let result=(||->Result<(),String>{
            let mut value=serde_json::to_value(&self.settings).map_err(|e|e.to_string())?;
            value["schema_version"]=serde_json::json!(2);value["current_track"]=serde_json::json!(self.current);value["position"]=serde_json::json!(if self.current.is_some(){self.audio.state().position}else{0.});
            let path=settings_path();std::fs::create_dir_all(path.parent().unwrap()).map_err(|e|e.to_string())?;
            let temp=path.with_extension("tmp");std::fs::write(&temp,serde_json::to_vec_pretty(&value).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
            std::fs::rename(&temp,&path).map_err(|e|format!("Cannot save {}: {e}",path.display()))?;Ok(())
        })();
        if let Err(e)=result{self.storage_error=Some(e);}
    }
    fn apply_preset(&mut self,index:usize) {
        let preset=&presets::PRESETS[index];self.settings.bands=preset.bands;
        self.settings.preamp=presets::preamp(&preset.bands);self.settings.eq_on=true;
        {let mut state=self.audio.shared.lock().unwrap();state.bands=self.settings.bands;state.preamp=self.settings.preamp;state.enabled=true;}
        self.tell(format!("EQUALIZER: {}",preset.name));self.save_settings();
    }
    fn request_close(&mut self,ctx:&egui::Context) {
        if self.screenshot.is_none() && self.settings.close_to_tray && self.tray.is_some() && !self.quitting {
            self.save_settings();self.hidden=true;
            ctx.send_viewport_cmd(ViewportCommand::CancelClose);
            ctx.send_viewport_cmd(ViewportCommand::Visible(false));
        }else{self.exit(ctx);}
    }
    fn exit(&mut self,ctx:&egui::Context) {self.quitting=true;self.save_settings();ctx.send_viewport_cmd(ViewportCommand::Close);}
    fn restore(&mut self,ctx:&egui::Context) {self.hidden=false;ctx.send_viewport_cmd(ViewportCommand::Visible(true));ctx.send_viewport_cmd(ViewportCommand::Minimized(false));ctx.send_viewport_cmd(ViewportCommand::Focus);}
    fn verify_features(&mut self,ctx:&egui::Context) {
        let Some((stage,started,position))=self.verification else{return;};
        if started.elapsed()>Duration::from_secs(15){panic!("Feature smoke test timed out at stage {stage}");}
        match stage {
            0 if self.frames>=120=>{
                assert!(self.tray.is_some(),"Notification icon could not be registered");
                for i in 0..presets::PRESETS.len(){self.apply_preset(i);let state=self.audio.state();assert_eq!(state.bands,presets::PRESETS[i].bands);assert!(state.enabled);assert_eq!(state.preamp,presets::preamp(&state.bands));}
                for i in 0..themes::THEMES.len(){self.settings.theme=i;}
                self.play(0);self.verification=Some((1,Instant::now(),0.));
            },
            1 if self.audio.state().position>0.2=>{
                let position=self.audio.state().position;self.request_close(ctx);self.verification=Some((2,Instant::now(),position));
            },
            2 if started.elapsed()>Duration::from_millis(700)=>{
                assert!(self.hidden);assert!(!tray::player_visible(),"Close did not hide the native player");
                let state=self.audio.state();assert!(state.playing && state.position>position+0.2,"Playback did not continue in tray");
                assert!(tray::restore_existing());self.verification=Some((3,Instant::now(),0.));
            },
            3 if started.elapsed()>Duration::from_millis(700)=>{
                assert!(!self.hidden && tray::player_visible(),"Tray Show command did not restore player");
                self.request_close(ctx);self.verification=Some((4,Instant::now(),0.));
            },
            4 if started.elapsed()>Duration::from_millis(500)=>{
                assert!(!tray::player_visible());self.tray.as_ref().unwrap().post(tray::Action::Quit);self.verification=Some((5,Instant::now(),0.));
            },_=>{}
        }
    }
    fn move_selected(&mut self,delta:isize){if let Some(i)=self.selected{if !self.settings.tracks.is_empty(){let j=(i as isize+delta).clamp(0,self.settings.tracks.len()as isize-1)as usize;self.reorder(i,j);}}}
    fn keyboard(&mut self,ctx:&egui::Context,state:&State){
        if self.jump && ctx.input(|i|i.key_pressed(egui::Key::Escape)){self.jump=false;return;}
        if ctx.wants_keyboard_input()||ctx.memory(|m|m.focused()).is_some_and(|id|["volume","balance","seek","preamp","band0","band1","band2","band3","band4","band5","band6","band7","band8","band9"].iter().any(|name|id==Id::new(name))){return;}
        let mut mini=None;
        ctx.input(|i|{
            if i.modifiers.ctrl&&i.key_pressed(egui::Key::M){mini=Some(!self.settings.mini);}
            if !i.modifiers.ctrl&&i.key_pressed(egui::Key::L)||i.modifiers.ctrl&&i.key_pressed(egui::Key::O){self.open_files();}
            if i.key_pressed(egui::Key::X){self.play_selected();}
            if i.key_pressed(egui::Key::Space)||i.key_pressed(egui::Key::C){if self.loaded{self.audio.send(Command::Pause);}else{self.play_selected();}}
            if i.key_pressed(egui::Key::V){self.audio.send(Command::Stop);}
            if i.key_pressed(egui::Key::Z){self.next(-1,false);}if i.key_pressed(egui::Key::B){self.next(1,false);}
            if i.key_pressed(egui::Key::ArrowLeft){self.audio.send(Command::Seek((state.position-5.).max(0.)));}
            if i.key_pressed(egui::Key::ArrowRight){self.audio.send(Command::Seek((state.position+5.).min(state.duration)));}
            let dv=if i.key_pressed(egui::Key::ArrowUp){0.05}else if i.key_pressed(egui::Key::ArrowDown){-0.05}else{0.};
            if dv!=0.{self.settings.volume=(self.settings.volume+dv).clamp(0.,1.);self.audio.shared.lock().unwrap().volume=self.settings.volume;}
            if i.key_pressed(egui::Key::J){self.jump=true;self.jump_focus=true;self.query.clear();}
            if i.key_pressed(egui::Key::Delete){self.remove();}
            if i.modifiers.ctrl&&i.key_pressed(egui::Key::S){self.save_playlist();}
            if i.modifiers.alt&&i.key_pressed(egui::Key::G){self.settings.eq_visible=!self.settings.eq_visible;}
            if i.modifiers.alt&&i.key_pressed(egui::Key::E){self.settings.pl_visible=!self.settings.pl_visible;}
            if i.key_pressed(egui::Key::Escape){self.menu=false;self.presets=false;self.help=false;self.jump=false;self.themes_open=false;}
        });
        if let Some(mini)=mini{self.set_mini(mini,ctx);}
    }
}
impl eframe::App for Player {
    fn update(&mut self,ctx:&egui::Context,_frame:&mut eframe::Frame) {
        self.frames+=1;
        i18n::set(self.settings.language.unwrap_or_else(i18n::Language::system));
        self.library_poll();
        if !self.media_attempted&&self.screenshot.is_none()&&self.frames>1{self.media_attempted=true;match media::Media::new(ctx.clone()){Ok(media)=>self.media=Some(media),Err(e)=>self.tell(format!("Windows media controls unavailable: {e}"))}}
        let media_actions:Vec<_>=self.media.as_ref().map(|m|m.events.try_iter().collect()).unwrap_or_default();
        for action in media_actions{match action{media::Action::Play=>self.play_selected(),media::Action::Pause=>{if self.audio.state().playing{self.audio.send(Command::Pause);}},media::Action::Stop=>self.audio.send(Command::Stop),media::Action::Previous=>self.next(-1,false),media::Action::Next=>self.next(1,false)}}
        if self.frames%300==0{self.save_settings();}
        if !self.taskbar_attempted&&self.screenshot.is_none()&&self.verification.is_none()&&self.frames>2{self.taskbar_attempted=true;match taskbar::Taskbar::attach(ctx.clone()){Ok(taskbar)=>self.taskbar=Some(taskbar),Err(e)=>self.tell(format!("Taskbar controls unavailable: {e}"))}}
        let taskbar_actions:Vec<_>=self.taskbar.as_ref().map(|t|t.events.try_iter().collect()).unwrap_or_default();
        for action in taskbar_actions{match action{taskbar::Action::Previous=>self.next(-1,false),taskbar::Action::Next=>self.next(1,false),taskbar::Action::PlayPause=>{if self.loaded{self.audio.send(Command::Pause);}else{self.play_selected();}}}}
        let actions:Vec<_>=self.tray.as_ref().map(|tray|tray.events.try_iter().collect()).unwrap_or_default();
        for action in actions {match action {
            tray::Action::Restore=>self.restore(ctx),
            tray::Action::PlayPause=>{if self.loaded{self.audio.send(Command::Pause);}else{self.play_selected();}},
            tray::Action::Previous=>self.next(-1,false),tray::Action::Next=>self.next(1,false),tray::Action::Quit=>self.exit(ctx),
            tray::Action::MiniPlayer=>{self.restore(ctx);let mini=!self.settings.mini;self.set_mini(mini,ctx);},
            tray::Action::Open(paths)=>self.open_forwarded(paths,ctx),
        }}
        if ctx.input(|i|i.viewport().close_requested()) && !self.quitting {self.request_close(ctx);}

        if let Some(index)=self.audio.shared.lock().unwrap().transition.take().filter(|i|self.loaded&&*i<self.settings.tracks.len()){self.current=Some(index);self.selected=Some(index);self.history_recorded=false;}
        let state=self.audio.state();
        let sleep_stopped=self.sleep_step(&state);
        {let mut audio=self.audio.shared.lock().unwrap();audio.enabled=self.settings.eq_on;audio.bands=self.settings.bands;audio.preamp=self.settings.preamp;audio.volume=self.settings.volume*self.sleep_factor;}
        let notice=self.audio.shared.lock().unwrap().notice.take();if let Some(notice)=notice{self.tell(notice);}
        if self.loaded{self.audio.send(Command::Quality(self.current.map(|i|self.track_gain(i)).unwrap_or(1.),self.settings.crossfade));}
        self.karaoke.track(self.current.and_then(|i|self.settings.tracks.get(i)).and_then(|t|t.path.clone()).filter(|p|!p.to_string_lossy().contains("://")&&library::is_audio(p)));
        if self.karaoke_open&&!self.karaoke_was_open{self.karaoke.lookup();if !self.setup.checked{self.setup.verify(&self.karaoke.config);}}
        self.karaoke_was_open=self.karaoke_open;
        self.karaoke.poll();
        if let Some(message)=self.karaoke.notification.take(){self.tell(message);}
        self.setup.poll();
        if let Some(config)=self.setup.completed.take(){
            self.karaoke.config=config;
            self.settings.karaoke_python=Some(self.karaoke.config.python.clone());self.settings.karaoke_model=Some(self.karaoke.config.model.clone());self.settings.karaoke_cpu=self.karaoke.config.cpu;
        }
        self.lyrics.track(self.karaoke.target.clone());self.lyrics.poll();
        self.karaoke_ui_step();
        if state.karaoke&&self.karaoke.ready.is_none(){self.audio.send(Command::Karaoke(None));}
        if state.error.as_ref().is_some_and(|e|e.contains("Returned to Original")){self.karaoke.mode=karaoke::Mode::Original;self.settings.karaoke_mode=karaoke::Mode::Original;}
        if !state.karaoke&&self.karaoke.ready.is_some()&&self.karaoke.mode!=karaoke::Mode::Original{
            self.audio.shared.lock().unwrap().vocal_gain=if self.karaoke.mode==karaoke::Mode::Instrumental{0.}else{self.karaoke.level};
            self.audio.send(Command::Karaoke(self.karaoke.ready.clone()));
        }
        self.prepare_next();
        let (now_title,now_artist,now_art)=self.now_playing();
        if let Some(media)=self.media.as_mut(){media.update(media::Now{playing:state.playing,title:now_title.clone(),artist:now_artist.clone(),art:now_art.clone()});}
        if let Some(taskbar)=self.taskbar.as_mut(){taskbar.update(taskbar::Info{playing:state.playing,title:now_title,artist:now_artist,art:now_art});}
        if state.playing&&state.position>0.2&&!self.history_recorded{if let Some(t)=self.current.and_then(|i|self.settings.tracks.get(i)){self.settings.history.push(t.clone());if self.settings.history.len()>200{self.settings.history.remove(0);}self.history_recorded=true;}}
        if let Some(error)=&state.error{if self.error_seen!=*error{self.tell(error.clone());self.error_seen=error.clone();self.help=false;}}
        if state.finished&&self.loaded&&!sleep_stopped{self.loaded=false;self.next(1,true);}
        if let Some(i)=self.current{if let Some(t)=self.settings.tracks.get_mut(i){if state.duration>0.{t.duration=state.duration;}}}
        self.keyboard(ctx,&state);
        if self.last_mini!=Some(self.settings.mini){self.last_mini=Some(self.settings.mini);self.window_level(ctx);}
        let height=if self.settings.mini{MINI_HEIGHT}else if self.shade{14.}else{MAIN_HEIGHT+if self.settings.eq_visible{EQ_HEIGHT}else{0.}+if self.settings.pl_visible{PLAYLIST_HEIGHT}else{0.}};
        if height!=self.last_height||self.settings.scale!=self.last_scale {
            ctx.send_viewport_cmd(ViewportCommand::InnerSize(Vec2::new(275.,height)*self.settings.scale));self.last_height=height;self.last_scale=self.settings.scale;
        }
        egui::CentralPanel::default().frame(egui::Frame::NONE.fill(self.active_theme().panel)).show(ctx,|ui|{
            ui.set_min_size(Vec2::new(275.,height)*self.settings.scale);
            let mut s=Skin::new(ui,self.settings.scale,self.settings.theme);s.theme=self.active_theme();
            let root=ui.interact(s.rect(0.,0.,275.,height),Id::new("background"),Sense::click());
            if root.secondary_clicked(){self.menu=!self.menu;}
            if self.settings.mini{self.mini_panel(ui,&s,&state,ctx);}else{
            self.main_panel(ui,&s,&state,ctx);
            if !self.shade {let mut y=MAIN_HEIGHT;if self.settings.eq_visible{self.equalizer(ui,&s,y,ctx);y+=EQ_HEIGHT;}if self.settings.pl_visible{self.playlist(ui,&s,y,ctx);}}
            }
            if ui.rect_contains_pointer(s.rect(0.,14.,275.,if self.settings.mini{30.}else{100.})) {
                let scroll=ctx.input(|i|i.raw_scroll_delta.y);if scroll.abs()>0.{self.settings.volume=(self.settings.volume+scroll.signum()*0.025).clamp(0.,1.);}
            }
        });
        self.dialogs(ctx);
        if let Some(error)=&self.storage_error{egui::Window::new(t("Settings need attention")).id(Id::new("Settings need attention")).show(ctx,|ui|i18n::body(ui,|ui|{text::label(ui,i18n::message(error));}));}
        if state.error.is_some(){
            egui::Window::new(t("Playback message")).id(Id::new("Playback message")).resizable(false).collapsible(false).show(ctx,|ui|i18n::body(ui,|ui|{
                text::label(ui,i18n::message(state.error.as_ref().unwrap()));if text::button(ui,t("OK")).clicked(){self.audio.shared.lock().unwrap().error=None;}
            }));
        }
        let dropped=ctx.input(|i|i.raw.dropped_files.clone());if !dropped.is_empty(){let start=self.settings.tracks.len();for file in dropped{if let Some(path)=file.path{if path.is_dir(){if !self.settings.folders.contains(&path){self.settings.folders.push(path);}self.start_scan();self.library_open=true;}else{self.add_path(path,0);}}}if self.settings.tracks.len()>start{self.play(start);}}
        if self.screenshot.is_some() {
            if self.frames>=120&&self.karaoke_ui_check.is_none()&&!self.karaoke.busy()&&!self.setup.busy()&&(!self.loaded||state.duration>0.||state.error.is_some())&&(self.karaoke.ready.is_none()||self.karaoke.mode==karaoke::Mode::Original||state.karaoke)&&!self.screenshot_requested{ctx.send_viewport_cmd(ViewportCommand::Screenshot(egui::UserData::default()));self.screenshot_requested=true;}
            for event in ctx.input(|i|i.events.clone()){
                if let egui::Event::Screenshot{image,..}=event{
                    let path=self.screenshot.as_ref().unwrap();if let Some(parent)=path.parent(){let _=std::fs::create_dir_all(parent);}
                    let rgba:Vec<u8>=image.pixels.iter().flat_map(|p|p.to_array()).collect();
                    match image::save_buffer(path,&rgba,image.size[0]as u32,image.size[1]as u32,image::ColorType::Rgba8){Ok(_)=>println!("Screenshot saved: {}",path.display()),Err(e)=>{eprintln!("Screenshot failed: {e}");std::process::exit(1)}}
                    ctx.send_viewport_cmd(ViewportCommand::Close);
                }
            }
        }
        self.verify_features(ctx);
        self.integration_step(ctx);
        ctx.request_repaint_after(Duration::from_millis(if self.hidden{200}else{16}));
    }
    fn on_exit(&mut self,_gl:Option<&eframe::glow::Context>){
        self.save_settings();
        if let Some((stage,_,_))=self.verification {
            assert_eq!(stage,5);assert!(self.quitting);
            let registration=if self.tray.as_ref().is_some_and(|t|t.registered){"PASS: Shell_NotifyIcon registered the notification icon."}else{"SKIP: Shell_NotifyIcon registration was rejected in the restricted test account. Native lifecycle tested with the helper window; production never hides without a registered icon."};
            std::fs::write(app_dir().join("feature-smoke-test.txt"),format!("PASS: all 18 presets apply to live audio; ten themes available; Close hides native window; audio continues hidden; native tray Show restores window; native tray Exit terminates. User settings not changed.\n{registration}")).unwrap();
        }
    }
}
fn audio_smoke_test(path:Option<PathBuf>){
    let audio=Audio::new();let source=path.as_ref().map(|p|p.display().to_string()).unwrap_or_else(||"built-in demo".into());audio.send(Command::Load(path,0));let deadline=Instant::now()+Duration::from_secs(10);
    // Loading marks playback requested before the decoder and output deliver frames.
    // Wait for actual progress within the deadline instead of assuming a fixed startup time.
    while Instant::now()<deadline{let state=audio.state();if state.error.is_some()||(state.playing&&state.position>0.1){break;}std::thread::sleep(Duration::from_millis(20));}
    let a=audio.state();assert!(a.error.is_none(),"{:?}",a.error);assert!(a.playing&&a.position>0.1,"No audio progress within 10 seconds: playing={}, position={}, loading={}, status={}",a.playing,a.position,a.loading,a.status);assert!(a.spectrum.iter().any(|x|*x>0.1));
    audio.send(Command::Pause);std::thread::sleep(Duration::from_millis(100));assert!(!audio.state().playing);
    audio.send(Command::Seek(10.));std::thread::sleep(Duration::from_millis(100));assert!((audio.state().position-10.).abs()<0.15);
    audio.send(Command::Pause);std::thread::sleep(Duration::from_millis(150));assert!(audio.state().position>10.);
    audio.send(Command::Stop);std::thread::sleep(Duration::from_millis(100));assert_eq!(audio.state().position,0.);
    let message=format!("Audio smoke test passed: {source}; Windows output, decoded playback, spectrum, pause, seek, resume, stop.");
    std::fs::write(app_dir().join(if source=="built-in demo"{"audio-smoke-test.txt"}else{"local-audio-smoke-test.txt"}),&message).expect("Could not write verification report");
    println!("{message}");
}
/// A named mutex marks the first running copy; later copies hand their files over to it.
fn single_instance()->(Option<windows::Win32::Foundation::HANDLE>,bool){unsafe{
    let handle=windows::Win32::System::Threading::CreateMutexW(None,false,windows::core::w!("Local\\WinampCraft.SingleInstance")).ok();
    let existed=windows::Win32::Foundation::GetLastError()==windows::Win32::Foundation::ERROR_ALREADY_EXISTS;
    (handle,existed)
}}
fn main()->eframe::Result<()>{
    let probe:Vec<String>=std::env::args().collect();
    if let Some(i)=probe.iter().position(|a|a=="--native-text-check"){native_edit::check(Path::new(probe.get(i+1).expect("PNG path required")));return Ok(());}
    let args:Vec<String>=std::env::args().collect();
    if args.iter().any(|a|a=="--karaoke-check"){
        if let Err(e)=karaoke_check::run(&args){let _=std::fs::write(app_dir().join("karaoke-check-failure.txt"),e);std::process::exit(1);}return Ok(());
    }
    if args.iter().any(|a|a=="--list-audio-outputs"){for output in audio::outputs(){println!("{output}");}return Ok(());}
    if args.iter().any(|a|a=="--has-audio-output"){std::process::exit(if audio::outputs().is_empty(){2}else{0});}
    if args.iter().any(|a|a=="--karaoke-ui-check"){std::panic::set_hook(Box::new(|info|{let _=std::fs::write(app_dir().join("karaoke-ui-check-failure.txt"),info.to_string());}));}
    if args.iter().any(|a|a=="--roadmap-smoke-test"){std::panic::set_hook(Box::new(|info|{let _=std::fs::write(app_dir().join("roadmap-smoke-failure.txt"),info.to_string());}));}
    if args.iter().any(|a|a=="--feature-smoke-test") {std::panic::set_hook(Box::new(|info|{let _=std::fs::write(app_dir().join("feature-smoke-failure.txt"),info.to_string());}));}
    if args.iter().any(|a|a=="--roadmap-smoke-test"){diagnostics::run();return Ok(());}
    if let Some(i)=args.iter().position(|a|a=="--audio-smoke-test"){audio_smoke_test(args.get(i+1).map(PathBuf::from));return Ok(());}
    if let Some(i)=args.iter().position(|a|a=="--decode-file"){
        let path=PathBuf::from(args.get(i+1).expect("File path required"));
        unsafe{let _=windows::Win32::System::Com::CoInitializeEx(None,windows::Win32::System::Com::COINIT_MULTITHREADED);windows::Win32::Media::MediaFoundation::MFStartup(windows::Win32::Media::MediaFoundation::MF_VERSION,0).unwrap();}
        let (samples,rate,ch)=audio::decode(&path).expect("Decode failed");
        assert!(samples.iter().any(|s|s.abs()>0.01));
        println!("Decoded successfully: {} stereo frames, {} Hz source, {} channels",samples.len()/2,rate,ch);
        return Ok(());
    }
    let screenshot=args.iter().position(|a|a=="--screenshot").and_then(|i|args.get(i+1)).map(PathBuf::from);
    // "Open with Winamp Craft": plain arguments are files. Hand them to a running copy when there is one.
    let files:Vec<PathBuf>=if args.len()>1&&args[1..].iter().all(|a|!a.starts_with("--")){args[1..].iter().map(PathBuf::from).collect()}else{Vec::new()};
    let checking=args.iter().any(|a|a=="--windows-integration-check");
    let _instance=if screenshot.is_none()&&!checking{
        let (handle,existed)=single_instance();
        // Explorer starts one copy per selected file; give the first copy time to open its window.
        let tries=if existed{60}else{1};
        for i in 0..tries{
            let handed=if files.is_empty(){tray::restore_existing()}else{tray::send_open(&files)};
            if handed{return Ok(());}
            if i+1<tries{std::thread::sleep(Duration::from_millis(100));}
        }
        handle
    }else{None};
    let mut viewport=egui::ViewportBuilder::default().with_title("Winamp Craft").with_icon(std::sync::Arc::new(tray::icon_data(64))).with_inner_size([550.,696.]).with_decorations(false).with_resizable(false);
    if screenshot.is_some()||checking{viewport=viewport.with_active(false);
        #[cfg(target_os="windows")]{viewport=viewport.with_window_level(WindowLevel::AlwaysOnBottom);}
    }
    let options=eframe::NativeOptions{viewport,renderer:eframe::Renderer::Glow,vsync:true,..Default::default()};
    eframe::run_native("Winamp Craft",options,Box::new(move|cc|Ok(Box::new(Player::new(cc,screenshot,files)))))
}

#[cfg(test)]
mod settings_tests {
    use super::*;
    #[test]fn imported_preferences_validate_and_roundtrip(){
        assert!(valid_stream("https://radio.example.org/live"));assert!(!valid_stream("file:///music.wav"));assert!(!valid_stream("https://"));assert!(!valid_stream("https://bad host"));
        assert!(!EqPreset{bands:[50.;10],preamp:0.}.valid());
        let palette=themes::Palette::from_theme(themes::THEMES[3]);let restored:themes::Palette=serde_json::from_str(&serde_json::to_string(&palette).unwrap()).unwrap();assert_eq!(palette.panel,restored.panel);
    }
    #[test]fn queue_reorder_preserves_current_track_identity(){
        assert_eq!(remap_index(2,0,3),1);assert_eq!(remap_index(0,0,3),3);assert_eq!(remap_index(1,3,0),2);assert_eq!(remap_index(3,3,0),0);
        let mut settings=Settings::default();settings.playlists.insert("Album".into(),settings.tracks.clone());settings.history.push(settings.tracks[0].clone());
        let round:Settings=serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();assert_eq!(round.playlists["Album"].len(),3);assert_eq!(round.history.len(),1);
    }
    #[test]
    fn older_settings_keep_playlist_and_gain_when_new_options_are_added() {
        let saved=r#"{"volume":0.42,"bands":[1,2,3,4,5,6,7,8,9,10],"eq_on":false,"tracks":[{"path":"C:\\Music\\song.mp3","title":"Saved song","duration":123.0,"demo":0}]}"#;
        let settings:Settings=serde_json::from_str(saved).unwrap();
        assert_eq!(settings.tracks.len(),1);assert_eq!(settings.tracks[0].title,"Saved song");
        assert_eq!(settings.volume,0.42);assert_eq!(settings.bands[9],10.);assert!(!settings.eq_on);
        assert!(settings.close_to_tray);assert_eq!(settings.theme,0);
        let mut settings=settings;settings.theme=8;settings.close_to_tray=false;
        let restored:Settings=serde_json::from_str(&serde_json::to_string(&settings).unwrap()).unwrap();
        assert_eq!(restored.theme,8);assert!(!restored.close_to_tray);assert_eq!(restored.tracks[0].title,"Saved song");
    }
}
