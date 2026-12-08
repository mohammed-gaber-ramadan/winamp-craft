//! Isolated, repeatable native-frame probe. Synthetic metadata is not a physical music benchmark.
use crate::*;
pub struct Check{pub path:PathBuf,queries:Vec<String>,issued:usize,pending:Option<Instant>,idle:Vec<f64>,scanning:Vec<f64>,scan_samples:usize,start:Instant,scan_started:bool}
pub fn initialize(player:&mut Player,path:PathBuf){
    let base=PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target").join("library-benchmark-fixture");
    player.settings.library=(0..50_000).map(|i|library::Entry{
        path:base.join(format!("أغاني/{i:05}.mp3")),title:if i%17==0{String::new()}else{format!("Song أغنية {i}")},
        artist:format!("Artist {}",i%101),album:format!("Album {}",i%501),album_artist:format!("Artist {}",i%101),disc:1+i%2,number:i%20,
        artwork:(i%4==0).then(||base.join("cover.png")),..Default::default()
    }).collect();
    player.collection.reset_search(&player.settings.library);player.library_open=true;
    let queries=(0..30).map(|i|match i%5{0=>format!("song {}",i*119),1=>format!("artist {}",i),2=>"أغنية".into(),3=>format!("album {}",i),_=>format!("{:05}.mp3",i*911)}).collect();
    player.collection.benchmark=Some(Check{path,queries,issued:0,pending:None,idle:Vec::new(),scanning:Vec::new(),scan_samples:0,start:Instant::now(),scan_started:false});
}
impl Player{
    pub(crate) fn library_bench_step(&mut self,ctx:&egui::Context){
        let Some(mut check)=self.collection.benchmark.take()else{return;};
        if let Some(start)=check.pending.take(){
            // The previous update submitted matching rows to egui; this next frame includes
            // scheduling and rendering time. It does not measure Windows compositor presentation.
            assert_eq!(self.collection.last_query,self.library_query);
            let elapsed=start.elapsed().as_secs_f64()*1000.;
            if check.issued<=30{check.idle.push(elapsed);}else{check.scanning.push(elapsed);if self.scan.is_some(){check.scan_samples+=1;}}
        }
        if check.issued>=60{
            let percentile=|mut samples:Vec<f64>|{samples.sort_by(f64::total_cmp);samples[28]};
            let idle=percentile(check.idle.clone());let scanning=percentile(check.scanning.clone());
            let report=serde_json::json!({
                "version":env!("CARGO_PKG_VERSION"),"tracks":50_000,"queries_per_phase":30,
                "idle_query_to_next_frame_p95_ms":idle,"scan_query_to_next_frame_p95_ms":scanning,
                "samples_with_scan_still_active":check.scan_samples,"elapsed_secs":check.start.elapsed().as_secs_f64(),
                "playback_progress_secs":self.audio.state().position,
                "probe_under_200ms":idle<=200.&&scanning<=200.,
                "scope":"Programmatic query injection through the actual native library view to the next frame. Synthetic metadata and missing paths; background worker reconciles filesystem misses. Excludes keyboard/native modal Apply, compositor presentation, 50k physical media/tag/artwork I/O and audible dropout assessment; full LIB-4 acceptance remains open."
            });
            if let Some(parent)=check.path.parent(){std::fs::create_dir_all(parent).unwrap();}
            std::fs::write(&check.path,serde_json::to_vec_pretty(&report).unwrap()).unwrap();
            ctx.request_repaint();return;
        }
        if self.frames<12{self.collection.benchmark=Some(check);return;}
        if !self.loaded{self.play(0);}
        if check.issued==0&&self.audio.state().position<0.2{assert!(check.start.elapsed()<Duration::from_secs(20),"Audio did not start during library benchmark");self.collection.benchmark=Some(check);return;}
        if check.issued>=30{
            // Keep the actual incremental scanner active for each scan-phase query.
            if self.scan.is_none(){
                self.scan=Some(collection::scan(vec![],vec![],self.settings.library.clone(),
                    PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/library-benchmark-fixture/art"),None,false));
            }check.scan_started=true;
        }
        self.library_query=check.queries[check.issued%30].clone();check.issued+=1;check.pending=Some(Instant::now());
        self.collection.benchmark=Some(check);
    }
}
