//! Runtime discovery and transactional, cancellable per-user installation.
//! A failed GPU install never changes the active CPU installation or selection.
use crate::karaoke::Config;
use std::{fs, path::{Path,PathBuf}, process::{Command,Stdio}, sync::{Arc,atomic::{AtomicBool,Ordering},mpsc},thread,time::{Duration,Instant}};
use serde_json::Value;
pub fn user_root()->PathBuf {
    std::env::var_os("LOCALAPPDATA").map(PathBuf::from).unwrap_or_else(crate::app_dir).join("Winamp Craft/karaoke")
}
fn files(base:&Path)->bool { base.join("karaoke-runtime/Scripts/python.exe").is_file() && base.join("karaoke-models/955717e8.th").is_file() }
pub fn installed(gpu:bool)->Option<PathBuf> {
    let path=user_root().join(if gpu{"gpu.json"}else{"cpu.json"});
    let base:Option<PathBuf>=fs::read(path).ok().and_then(|bytes|serde_json::from_slice(&bytes).ok());
    base.filter(|p|files(p)).or_else(||{let base=user_root().join(if gpu{"manual-gpu"}else{"manual-cpu"});files(&base).then_some(base)})
}
/// Karaoke components already on this PC: (folder, made for NVIDIA GPU). A GPU set-up also
/// runs on the processor, so either kind means nothing has to be downloaded again.
pub fn existing()->Option<(PathBuf,bool)> { installed(false).map(|b|(b,false)).or_else(||installed(true).map(|b|(b,true))) }
pub fn discover()->PathBuf {
    if let Some((base,_))=existing(){return base;}
    let app=crate::app_dir();
    [app.clone(),app.join("target/debug"),PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("target/debug")]
        .into_iter().find(|p|files(p)).unwrap_or_else(||user_root().join("cpu"))
}
pub fn hidden(command:&mut Command) {
    use std::os::windows::process::CommandExt;
    command.creation_flags(0x08000000);
}
pub fn kill_tree(child:&mut std::process::Child) {
    let mut command=Command::new("taskkill.exe");
    command.args(["/PID",&child.id().to_string(),"/T","/F"]).stdout(Stdio::null()).stderr(Stdio::null());
    hidden(&mut command); let _=command.status(); let _=child.kill(); let _=child.wait();
}
enum Event { Status(String,Option<f32>), Done(Result<(Config,String,bool),String>) }
struct Job { cancel:Arc<AtomicBool>, rx:mpsc::Receiver<Event> }
pub struct Setup {
    pub message:String,
    pub details:String,
    pub progress:Option<f32>,
    pub verified:bool,
    pub gpu_ready:bool,
    pub device:Option<String>,
    pub checked:bool,
    device_rx:mpsc::Receiver<(Option<String>,bool)>,
    pub completed:Option<Config>,
    job:Option<Job>,
}
impl Default for Setup {
    fn default()->Self { let (tx,rx)=mpsc::channel(); thread::spawn(move||{let mut c=Command::new("nvidia-smi.exe");c.args(["--query-gpu=name","--format=csv,noheader"]);hidden(&mut c);let device=c.output().ok().filter(|o|o.status.success()).map(|o|String::from_utf8_lossy(&o.stdout).trim().to_owned()).filter(|s|!s.is_empty());let gpu_ready=installed(true).is_some_and(|base|{
        let mut command=Command::new(base.join("karaoke-runtime/Scripts/python.exe"));
        command.args(["-I","-c",include_str!("karaoke_verify.py")]).arg(base.join("karaoke-models/955717e8.th")).arg("--gpu");
        hidden(&mut command);command.output().is_ok_and(|o|o.status.success())
    });let _=tx.send((device,gpu_ready));}); Self{message:"Set up Karaoke to prepare local tracks.".into(),details:String::new(),progress:None,verified:false,gpu_ready:false,device:None,checked:false,device_rx:rx,completed:None,job:None} }
}
impl Drop for Setup { fn drop(&mut self){self.cancel();} }
impl Setup {
    pub fn busy(&self)->bool{self.job.is_some()}
    pub fn cancel(&mut self) {
        if let Some(job)=self.job.take(){job.cancel.store(true,Ordering::Relaxed);self.message="Setup canceled. Retry when ready; existing CPU installation is unchanged.".into();self.progress=None;}
    }
    pub fn verify(&mut self,config:&Config) {
        if !config.python.is_file()||!config.model.is_file(){
            self.cancel();self.checked=true;self.verified=false;self.completed=None;
            self.message="Set up Karaoke to prepare local tracks.".into();
            self.details="Runtime or model missing; choose Set up Karaoke or select a trusted installation under Advanced setup.".into();
            return;
        }
        self.launch(config.clone(),None);
    }
    pub fn install(&mut self,config:&Config,gpu:bool) { self.launch(config.clone(),Some(gpu)); }
    fn launch(&mut self,config:Config,install:Option<bool>) {
        self.cancel(); self.checked=true; self.completed=None; self.progress=None;
        if install.is_none(){self.verified=false;}
        self.message=if install.is_some(){"Starting Karaoke setup…"}else{"Checking runtime and model…"}.into();
        let (tx,rx)=mpsc::channel();
        let cancel=Arc::new(AtomicBool::new(false));let stop=cancel.clone();
        self.job=Some(Job{cancel,rx});
        thread::spawn(move||{
            let result=run(config,install,&stop,&tx);
            if !stop.load(Ordering::Relaxed){let _=tx.send(Event::Done(result));}
        });
    }
    pub fn poll(&mut self) {
        if let Ok((device,gpu_ready))=self.device_rx.try_recv(){if device.is_some(){self.device=device;}self.gpu_ready|=gpu_ready;}
        let events:Vec<_>=self.job.as_ref().map(|j|j.rx.try_iter().collect()).unwrap_or_default();
        for event in events {match event {
            Event::Status(message,progress)=>{self.message=message;self.progress=progress;},
            Event::Done(result)=>{
                self.job=None;self.progress=None;
                match result {Ok((config,message,gpu_ready))=>{if !config.cpu{self.gpu_ready=gpu_ready;}if gpu_ready {self.device=message.strip_prefix("Ready · ").map(str::to_owned).or(self.device.take());}self.verified=true;self.message=message;self.completed=Some(config);},Err(e)=>{self.details=e;self.message="Setup needs attention. Check your connection and available space, then retry. Existing CPU setup is unchanged.".into();}}
            }
        }}
    }
}
fn run(mut config:Config, install:Option<bool>,cancel:&AtomicBool,tx:&mpsc::Sender<Event>)->Result<(Config,String,bool),String>{
    let id=std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).unwrap_or_default().as_nanos();
    let root=if let Some(gpu)=install {user_root().join(format!("{}-{id}",if gpu{"gpu"}else{"cpu"}))}else{config.cache.join(format!("verify-{id}"))};
    fs::create_dir_all(&root).map_err(|e|e.to_string())?;
    let verify=root.join("verify.py");fs::write(&verify,include_str!("karaoke_verify.py")).map_err(|e|e.to_string())?;
    let log_path=root.join("setup.log");
    let log=fs::File::create(&log_path).map_err(|e|e.to_string())?;
    let mut command;
    if let Some(gpu)=install {
        let script=root.join("setup.ps1"); fs::write(&script,include_str!("../karaoke-setup.ps1")).map_err(|e|e.to_string())?;
        command=Command::new("powershell.exe");
        command.args(["-NoProfile","-ExecutionPolicy","Bypass","-File"]).arg(script)
            .arg("-Destination").arg(&root).arg("-VerifyScript").arg(&verify);
        if config.model.is_file(){command.arg("-SeedModel").arg(&config.model);}
        // Reuse a known Python 3.11 base if available. Never mutate the old runtime.
        if config.python.is_file(){command.arg("-PythonExe").arg(&config.python);}
        if gpu{command.arg("-Cuda");}
        config.python=root.join("karaoke-runtime/Scripts/python.exe");
        config.model=root.join("karaoke-models/955717e8.th");config.cpu=!gpu;
    }else{
        if !config.python.is_file()||!config.model.is_file(){return Err("Runtime or model missing; choose Set up Karaoke".into());}
        command=Command::new(&config.python);
        command.arg("-I").arg(&verify).arg(&config.model);
        if !config.cpu{command.arg("--gpu").arg("--allow-cpu");}
    }
    command.stdout(Stdio::from(log.try_clone().map_err(|e|e.to_string())?)).stderr(Stdio::from(log)).stdin(Stdio::null());
    hidden(&mut command);
    let mut child=command.spawn().map_err(|e|format!("Cannot start setup: {e}"))?;
    let start=Instant::now(); let mut last=String::new(); let mut verified_message=None; let mut gpu_ready=false;
    let status=loop{
        if cancel.load(Ordering::Relaxed){kill_tree(&mut child);return Err("Canceled".into());}
        // Only the bounded tail is needed, even during a verbose pip install.
        let output=tail(&log_path);
        for line in output.lines(){
            if let Ok(value)=serde_json::from_str::<Value>(line){
                if value["verified"].as_bool()==Some(true){verified_message=value["message"].as_str().map(str::to_owned);gpu_ready=value["cpu"].as_bool()==Some(false);}
            }
        }
        if let Some(line)=output.lines().rev().find(|line|line.starts_with('{')){
            if line!=last {last=line.to_owned();
                if let Ok(value)=serde_json::from_str::<Value>(line){
                    if let Some(message)=value["message"].as_str(){
                        let percent=value["percent"].as_f64().filter(|p|*p>=0.).map(|p|(p/100.).clamp(0.,1.) as f32);
                        let _=tx.send(Event::Status(message.into(),percent));
                    }
                }
            }
        }
        match child.try_wait(){Ok(Some(status))=>break status,Ok(None)=>{},Err(e)=>{kill_tree(&mut child);return Err(e.to_string());}}
        if start.elapsed()>Duration::from_secs(3600){kill_tree(&mut child);return Err("Setup timed out after one hour".into());}
        thread::sleep(Duration::from_millis(100));
    };
    // Read once more after process exit, so a fast verifier's final result cannot be missed.
    let output=tail(&log_path);
    for line in output.lines(){
        if let Ok(v)=serde_json::from_str::<Value>(line){if v["verified"].as_bool()==Some(true){verified_message=v["message"].as_str().map(str::to_owned);gpu_ready=v["cpu"].as_bool()==Some(false);}}
    }
    if !status.success(){return Err(output.chars().rev().take(1800).collect::<String>().chars().rev().collect());}
    let message=verified_message.ok_or("Runtime did not confirm model verification")?;
    if cancel.load(Ordering::Relaxed){return Err("Canceled".into());}
    if let Some(gpu)=install {
        let marker=user_root().join(if gpu{"gpu.json"}else{"cpu.json"});
        let pending=marker.with_extension(format!("{id}.tmp"));
        fs::write(&pending,serde_json::to_vec(&root).map_err(|e|e.to_string())?).map_err(|e|e.to_string())?;
        fs::rename(pending,marker).map_err(|e|e.to_string())?;
    }else{let _=fs::remove_dir_all(&root);}
    Ok((config,message,gpu_ready))
}
fn tail(path:&Path)->String {
    use std::io::{Read,Seek,SeekFrom};
    let Ok(mut file)=fs::File::open(path)else{return String::new()};
    let length=file.metadata().map(|m|m.len()).unwrap_or(0);
    let _=file.seek(SeekFrom::Start(length.saturating_sub(16000)));
    let mut bytes=Vec::new();let _=file.read_to_end(&mut bytes);String::from_utf8_lossy(&bytes).into_owned()
}
