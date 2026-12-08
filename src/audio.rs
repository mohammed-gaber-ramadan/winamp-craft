use std::{path::PathBuf, sync::{Arc,Mutex,mpsc}, thread, time::Duration};
use windows::{Win32::{Media::MediaFoundation::*, System::Com::*}};
pub const FREQS: [f32;10] = [60.,170.,310.,600.,1000.,3000.,6000.,12000.,14000.,16000.];
#[derive(Clone)]
pub struct State {
    pub karaoke: bool, pub vocal_gain:f32, pub playing: bool, pub loading: bool, pub finished: bool, pub position: f32, pub duration: f32,
    pub status:String,pub transition:Option<usize>, pub volume: f32, pub balance: f32, pub enabled: bool, pub preamp: f32, pub bands: [f32;10],
    pub spectrum: [f32;19], pub waveform: [f32;80], pub rate: u32, pub channels: u16, pub error: Option<String>,
    /// A calm status message (not an error), such as the sound moving to new headphones.
    pub notice: Option<String>,
}
impl Default for State { fn default()->Self { Self { karaoke:false,vocal_gain:0.5,playing:false,loading:false,finished:false,position:0.,duration:0.,status:String::new(),transition:None,volume:0.65,balance:0.,enabled:true,preamp:0.,bands:[0.;10],spectrum:[0.;19],waveform:[0.;80],rate:44100,channels:2,error:None,notice:None } } }
pub enum Command { Karaoke(Option<crate::karaoke::Stems>), Load(Option<PathBuf>,usize), Restore(Option<PathBuf>,usize,f32,bool), Pause, Stop, Unload, Seek(f32), Output(String), Prepare(Option<crate::mixer::Next>), Quality(f32,f32), Quit }
pub struct Audio { pub shared: Arc<Mutex<State>>, tx: mpsc::Sender<Command> }
impl Audio {
    pub fn new()->Self {
        Self::with_output(|device,id,format|unsafe{waveOutOpen(device,id,format,0,0,0)})
    }
    fn with_output(open:impl FnMut(&mut usize,u32,&WaveFormat)->u32+Send+'static)->Self {
        let shared=Arc::new(Mutex::new(State::default()));
        let (tx,rx)=mpsc::channel(); let state=shared.clone();
        thread::spawn(move||worker(rx,state,open));
        Self { shared,tx }
    }
    pub fn send(&self, command: Command) { let _=self.tx.send(command); }
    pub fn state(&self)->State { self.shared.lock().unwrap().clone() }
}
impl Drop for Audio { fn drop(&mut self) { self.send(Command::Quit); } }
#[derive(Clone,Copy,Default)]
struct Filter { b:[f32;3],a:[f32;2],z:[[f32;2];2] }
impl Filter {
    fn configure(&mut self,f:f32,g:f32,rate:f32) {
        let a=10f32.powf(g/40.); let w=2.*std::f32::consts::PI*f.min(rate*0.45)/rate;
        let alpha=w.sin()/2.; let a0=1.+alpha/a;
        self.b=[(1.+alpha*a)/a0,-2.*w.cos()/a0,(1.-alpha*a)/a0]; self.a=[-2.*w.cos()/a0,(1.-alpha/a)/a0];
    }
    fn run(&mut self,x:f32,c:usize)->f32 {
        let y=self.b[0]*x+self.z[c][0]; self.z[c][0]=self.b[1]*x-self.a[0]*y+self.z[c][1]; self.z[c][1]=self.b[2]*x-self.a[1]*y; y
    }
}
pub fn demo_chunk(index:usize,start:usize,frames:usize)->Vec<f32> {
    let sr=44100.; let length=32.; let roots=[130.8128,146.8324,110.];
    let mut out=Vec::with_capacity(frames*2);
    let notes=[0.,7.,12.,7.,3.,10.,15.,10.,5.,12.,17.,12.,3.,10.,15.,19.];
    for i in start..(start+frames).min((sr*length)as usize) {
        let t=i as f32/sr; let beat=t*2.; let step=beat.floor() as usize; let phase=beat.fract();
        let root=roots[index%3]; let f=root*2f32.powf(notes[step%16]/12.);
        let env=(-phase*5.).exp(); let tau=std::f32::consts::TAU;
        let pad=(tau*root*0.5*t).sin()*0.055+(tau*root*0.75*t).sin()*0.035;
        let melody=((tau*f*t).sin()+0.18*(tau*f*2.*t).sin())*env*0.12;
        let kick=if step%2==0 { (tau*(46.*t+9.*(1.-(-phase*20.).exp()))).sin()*(-phase*18.).exp()*0.16 } else { 0. };
        let fade=(t/0.15).min(1.)*((length-t)/0.8).min(1.);
        let left=(pad+melody+kick)*fade; let right=(pad+melody*0.9+(tau*f*1.002*t).sin()*env*0.025+kick)*fade;
        out.extend_from_slice(&[left,right]);
    } out
}
/// Capped diagnostic decode; playback uses the bounded streaming reader.
pub fn decode(path:&PathBuf)->Result<(Vec<f32>,u32,u16),String>{
 let mut d=crate::stream::Decoder::open(path,0.)?;let mut data=Vec::new();
 while !d.eof&&data.len()<88200*5{data.extend(d.packet()?);}
 if data.is_empty(){return Err("No playable audio".into());}Ok((data,44100,2))
}
#[repr(C,packed(1))]
struct WaveFormat { tag:u16, channels:u16, rate:u32, byte_rate:u32, align:u16, bits:u16, extra:u16 }
#[repr(C)]
struct Header { data:*mut u8, length:u32, recorded:u32, user:usize, flags:u32, loops:u32, next:*mut Header, reserved:usize }
#[link(name="winmm")]
unsafe extern "system" {
    fn waveOutOpen(out:*mut usize,id:u32,format:*const WaveFormat,callback:usize,instance:usize,flags:u32)->u32;
    fn waveOutPrepareHeader(out:usize,h:*mut Header,size:u32)->u32;
    fn waveOutUnprepareHeader(out:usize,h:*mut Header,size:u32)->u32;
    fn waveOutWrite(out:usize,h:*mut Header,size:u32)->u32;
    fn waveOutReset(out:usize)->u32;
    fn waveOutPause(out:usize)->u32;
    fn waveOutRestart(out:usize)->u32;
    fn waveOutClose(out:usize)->u32;
    fn waveOutGetNumDevs()->u32;
    fn waveOutGetDevCapsW(id:usize,caps:*mut WaveCaps,size:u32)->u32;
}
#[repr(C)]
struct WaveCaps{manufacturer:u16,product:u16,version:u32,name:[u16;32],formats:u32,channels:u16,reserved:u16,support:u32}
pub fn outputs()->Vec<String>{unsafe{(0..waveOutGetNumDevs()).filter_map(|i|{let mut c:WaveCaps=std::mem::zeroed();if waveOutGetDevCapsW(i as usize,&mut c,std::mem::size_of::<WaveCaps>()as u32)==0{Some(String::from_utf16_lossy(&c.name[..c.name.iter().position(|n|*n==0).unwrap_or(32)]))}else{None}}).collect()}}
/// The Windows default playback device: (id, friendly name). The id changes when the person
/// switches between speakers and headphones, even when no device is added or removed.
pub fn default_output()->Option<(String,String)>{unsafe{
 use windows::Win32::{Media::Audio::*,Foundation::PROPERTYKEY,System::Com::StructuredStorage::PropVariantToStringAlloc};
 let enumerator:IMMDeviceEnumerator=CoCreateInstance(&MMDeviceEnumerator,None,CLSCTX_ALL).ok()?;
 let device=enumerator.GetDefaultAudioEndpoint(eRender,eConsole).ok()?;
 let raw=device.GetId().ok()?;let id=raw.to_string().unwrap_or_default();CoTaskMemFree(Some(raw.0 as _));
 // PKEY_Device_FriendlyName
 let key=PROPERTYKEY{fmtid:windows::core::GUID::from_u128(0xa45c254e_df1c_4efd_8020_67d146a850e0),pid:14};
 let name=device.OpenPropertyStore(STGM_READ).ok().and_then(|store|store.GetValue(&key).ok()).and_then(|v|PropVariantToStringAlloc(&v).ok()).map(|p|{let s=p.to_string().unwrap_or_default();CoTaskMemFree(Some(p.0 as _));s}).unwrap_or_default();
 Some((id,name))
}}
fn output_id(name:&str)->u32{outputs().iter().position(|n|n==name).map(|i|i as u32).unwrap_or(u32::MAX)}
unsafe fn reopen(device:&mut usize,blocks:&mut[Block],format:&WaveFormat,id:u32,open:&mut impl FnMut(&mut usize,u32,&WaveFormat)->u32)->bool{
 let size=std::mem::size_of::<Header>()as u32;waveOutReset(*device);for b in blocks.iter_mut(){waveOutUnprepareHeader(*device,&mut*b.header,size);b.queued=false;}waveOutClose(*device);*device=0;
 if open(device,id,format)!=0{*device=0;return false;}for b in blocks{b.header.flags=0;waveOutPrepareHeader(*device,&mut*b.header,size);}true
}
struct Block { header:Box<Header>, data:Vec<i16>, queued:bool, end:usize,serial:u64 }
fn spectrum(samples:&[f32])->[f32;19] {
    let mut bins=[0.;19];
    for (i,bin) in bins.iter_mut().enumerate() {
        let freq=55.*(18000f32/55.).powf(i as f32/18.);
        let c=2.*(std::f32::consts::TAU*freq/44100.).cos();
        let (mut q1,mut q2)=(0.,0.);
        for n in 0..512 { let x=samples.get(n*2).copied().unwrap_or(0.)*(0.5-0.5*(std::f32::consts::TAU*n as f32/511.).cos()); let q=x+c*q1-q2; q2=q1;q1=q; }
        let m=(q1*q1+q2*q2-c*q1*q2).max(0.).sqrt()/128.;
        *bin=((m.max(0.0001).log10()+3.5)/3.5).clamp(0.,1.);
    } bins
}
fn worker(rx:mpsc::Receiver<Command>, shared:Arc<Mutex<State>>,mut open:impl FnMut(&mut usize,u32,&WaveFormat)->u32) {
    unsafe {
        let _=CoInitializeEx(None,COINIT_MULTITHREADED);
        if let Err(e)=MFStartup(MF_VERSION,MFSTARTUP_FULL) { shared.lock().unwrap().error=Some(format!("Audio initialization: {e}")); return; }
        let format=WaveFormat{tag:1,channels:2,rate:44100,byte_rate:176400,align:4,bits:16,extra:0};
        let mut device=0; let code=open(&mut device,u32::MAX,&format);
        if code!=0 { device=0; shared.lock().unwrap().error=Some(format!("Cannot open the audio output (code {code}). Connect speakers or headphones; Winamp Craft will retry.")); }
        let size=std::mem::size_of::<Header>() as u32;
        let mut blocks:Vec<Block>=(0..3).map(|_|{
            let mut data=vec![0i16;2048];
            let mut header=Box::new(Header{data:data.as_mut_ptr() as *mut u8,length:4096,recorded:0,user:0,flags:0,loops:0,next:std::ptr::null_mut(),reserved:0});
            if device!=0 { waveOutPrepareHeader(device,&mut *header,size); }
            Block{header,data,queued:false,end:0,serial:0}
        }).collect();

        let mut stems:Option<crate::karaoke::Stems>=None;let mut source:Option<crate::mixer::Mixer>=None;let mut location=None;let mut demo_index=0;
        let mut filters=[Filter::default();10];let mut was_playing=false;let mut output=String::new();let mut serial=0u64;let mut gain=1.;let mut crossfade=0.;let mut device_check=std::time::Instant::now();let mut known_outputs=outputs();let mut known_default=default_output();let mut recover=device==0;
        'outer:loop {
            let mut commands:Vec<_>=rx.try_iter().collect();
            if let Some(last)=commands.iter().rposition(|c|matches!(c,Command::Seek(_))){commands=commands.into_iter().enumerate().filter(|(i,c)|!matches!(c,Command::Seek(_))||*i==last).map(|(_,c)|c).collect();}
            for cmd in commands {
                let restore=match &cmd {Command::Load(p,i)=>Some((p.clone(),*i,0.,true)),Command::Restore(p,i,pos,play)=>Some((p.clone(),*i,*pos,*play)),_=>None};
                if let Some((p,i,pos,play))=restore{
                    waveOutReset(device);for b in &mut blocks{b.queued=false;}
                    serial+=1;stems=None;source.take();location=p;demo_index=i;source=Some(crate::mixer::Mixer::new(location.clone(),i,pos));if let Some(src)=source.as_mut(){src.gain=gain;src.crossfade=crossfade;}
                    let mut s=shared.lock().unwrap();s.karaoke=false;s.loading=true;s.playing=play;s.finished=false;s.position=pos;s.duration=0.;s.error=None;s.transition=None;filters=[Filter::default();10];
                    continue;
                }
                match cmd{
                    Command::Quit=>break 'outer,
                    Command::Karaoke(next)=>{
                        if next.as_ref().is_some_and(|s|location.as_ref()!=Some(&s.source))||next==stems{continue;}
                        if source.is_some(){
                            let position=shared.lock().unwrap().position;
                            waveOutReset(device);for b in &mut blocks{b.queued=false;}serial+=1;
                            stems=next;source.take();
                            source=Some(if let Some(stems)=&stems{crate::mixer::Mixer::stems(stems,position)}else{crate::mixer::Mixer::new(location.clone(),demo_index,position)});
                            let mut state=shared.lock().unwrap();state.karaoke=stems.is_some();state.loading=true;state.finished=false;state.error=None;
                            filters=[Filter::default();10];
                        }
                    },
                    Command::Unload=>{
                        waveOutReset(device);for b in &mut blocks{b.queued=false;}
                        serial+=1;stems=None;source.take();location=None;filters=[Filter::default();10];
                        let mut s=shared.lock().unwrap();
                        s.karaoke=false;s.playing=false;s.loading=false;s.finished=false;s.position=0.;s.duration=0.;
                        s.status.clear();s.transition=None;s.error=None;s.spectrum=[0.;19];s.waveform=[0.;80];
                    },
                    Command::Prepare(next)=>{if let Some(src)=source.as_mut(){src.prepare(next);}},
                    Command::Quality(g,c)=>{gain=g;crossfade=c;if let Some(src)=source.as_mut(){src.gain=g;src.crossfade=c;}},
                    Command::Output(name)=>{let position=shared.lock().unwrap().position;output=name;let selected_missing=!output.is_empty()&&!outputs().contains(&output);if selected_missing||!reopen(&mut device,&mut blocks,&format,output_id(&output),&mut open){output.clear();recover=!reopen(&mut device,&mut blocks,&format,u32::MAX,&mut open);let mut s=shared.lock().unwrap();s.error=Some(if recover{"No audio output is available. Connect speakers or headphones; Winamp Craft will retry."}else{"Selected output unavailable; using the Windows default output."}.into());if recover{s.playing=false;}}else{recover=false;}if source.is_some(){source.take();source=Some(if let Some(stems)=&stems{crate::mixer::Mixer::stems(stems,position)}else{crate::mixer::Mixer::new(location.clone(),demo_index,position)});}was_playing=false;},
                    Command::Pause=>{if source.is_some(){let mut s=shared.lock().unwrap();s.playing=!s.playing;s.finished=false;}}
                    Command::Stop|Command::Seek(_)=>{
                        let pos=if let Command::Seek(pos)=cmd{pos.max(0.)}else{0.};
                        if source.is_some(){
                            waveOutReset(device);for b in &mut blocks{b.queued=false;}
                            source.take();source=Some(if let Some(stems)=&stems{crate::mixer::Mixer::stems(stems,pos)}else{crate::mixer::Mixer::new(location.clone(),demo_index,pos)});
                            let mut s=shared.lock().unwrap();s.position=pos;s.loading=true;s.finished=false;if matches!(cmd,Command::Stop){s.playing=false;}s.spectrum=[0.;19];filters=[Filter::default();10];
                        }
                    }
                    _=>{}
                }
            }
            let before_pump_playing=shared.lock().unwrap().playing;
            if let Some(src)=source.as_mut(){src.gain=gain;src.crossfade=crossfade;src.vocal_gain=shared.lock().unwrap().vocal_gain;src.pump();let mut s=shared.lock().unwrap();s.status=src.status.clone();s.duration=src.duration;s.loading=src.current.pending.is_empty()&&!src.current.eof;if let Some(e)=src.error.take(){s.error=Some(e);if src.current.eof&&src.current.pending.is_empty(){s.playing=false;}}}
            if stems.is_some()&&shared.lock().unwrap().error.is_some(){
                let position=shared.lock().unwrap().position;
                waveOutReset(device);for b in &mut blocks{b.queued=false;}serial+=1;stems=None;
                source=Some(crate::mixer::Mixer::new(location.clone(),demo_index,position));
                let mut state=shared.lock().unwrap();state.karaoke=false;state.loading=true;state.finished=false;state.playing=before_pump_playing;
                state.error=Some(format!("Karaoke unavailable. Returned to Original. {}",state.error.take().unwrap_or_default()));
            }
            if device_check.elapsed()>Duration::from_secs(1){device_check=std::time::Instant::now();let now_outputs=outputs();let now_default=default_output();
                // Following Windows' default: reopen when the default device or the device list changes
                // (headphones plugged in, speakers chosen in the Windows sound flyout).
                let default_moved=output.is_empty()&&now_default.as_ref().map(|d|&d.0)!=known_default.as_ref().map(|d|&d.0);
                let changed=output.is_empty()&&(now_outputs!=known_outputs||default_moved);let removed=!output.is_empty()&&!now_outputs.contains(&output);known_outputs=now_outputs;known_default=now_default.clone();
                if recover||changed||removed{let was_error=recover||removed;output.clear();let position=shared.lock().unwrap().position;let ok=reopen(&mut device,&mut blocks,&format,u32::MAX,&mut open);recover=!ok;if ok&&source.is_some(){source.take();source=Some(if let Some(stems)=&stems{crate::mixer::Mixer::stems(stems,position)}else{crate::mixer::Mixer::new(location.clone(),demo_index,position)});}let mut state=shared.lock().unwrap();
                    if !ok{state.error=Some("No audio output is available. Connect speakers or headphones and select an output.".into());state.playing=false;}
                    else if was_error{state.error=None;state.notice=Some(if removed{"Selected output removed. Switched to the Windows default output."}else{"Audio output restored. Press Play to resume."}.into());}
                    else{state.notice=Some(format!("Sound output: {}",now_default.map(|d|d.1).filter(|n|!n.is_empty()).unwrap_or_else(||"Windows default".into())));}
                    was_playing=false;}}
            let state=shared.lock().unwrap().clone();
            if state.playing!=was_playing{if state.playing{waveOutRestart(device);}else{waveOutPause(device);}was_playing=state.playing;}
            if state.playing && device!=0 {
                for(i,f)in filters.iter_mut().enumerate(){f.configure(FREQS[i],if state.enabled{state.bands[i]}else{0.},44100.);}
                for block in &mut blocks{
                    let done=std::ptr::read_volatile(&block.header.flags)&1!=0;
                    if block.queued&&done{block.queued=false;if block.serial==serial{shared.lock().unwrap().position=block.end as f32/88200.;}}
                    if !block.queued{
                        let Some(src)=source.as_mut()else{continue};
                        let samples=src.render(2048);let count=samples.len();if count==0{continue;}
                        if let Some(next)=src.transition.take(){serial+=1;stems=None;location=next.path;demo_index=next.demo;gain=next.gain;let mut state=shared.lock().unwrap();state.transition=Some(next.id);state.duration=src.duration;state.position=src.position as f32/44100.;}
                        let cursor=src.position*2;block.serial=serial;
                        let spec=spectrum(&samples);let preamp=if state.enabled{10f32.powf(state.preamp/20.)}else{1.};
                        for i in 0..count{let ch=i%2;let mut x=samples[i];if state.enabled{for f in &mut filters{x=f.run(x,ch);}}let bal=if ch==0{1.-state.balance.max(0.)}else{1.+state.balance.min(0.)};block.data[i]=(x*preamp*state.volume*bal*32767.).clamp(-32767.,32767.)as i16;}
                        block.header.length=(count*2)as u32;block.end=cursor;
                        let result=waveOutWrite(device,&mut *block.header,size);
                        let mut s=shared.lock().unwrap();if result==0{block.queued=true;s.spectrum=spec;for i in 0..80{s.waveform[i]=samples[(i*count/80/2)*2];}}else{s.error=Some(format!("Audio output unavailable ({result}). Attempting the Windows default output."));recover=true;}
                    }
                }
                if source.as_ref().is_some_and(|s|s.ended())&&blocks.iter().all(|b|!b.queued){let mut s=shared.lock().unwrap();s.playing=false;s.finished=true;s.spectrum=[0.;19];}
            }
            thread::sleep(Duration::from_millis(3));
        }
        waveOutReset(device);for b in &mut blocks {waveOutUnprepareHeader(device,&mut *b.header,size);}waveOutClose(device);
        let _=MFShutdown();CoUninitialize();
    }
}
#[cfg(test)]
mod tests {
    use super::*;
    fn wait_for(mut condition:impl FnMut()->bool){let until=std::time::Instant::now()+Duration::from_secs(6);while !condition(){assert!(std::time::Instant::now()<until,"output recovery deadline");thread::sleep(Duration::from_millis(20));}}
    #[test] fn output_recovers_after_startup_and_runtime_open_failures(){
        use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
        let unavailable = Arc::new(AtomicBool::new(true));
        let attempts = Arc::new(AtomicUsize::new(0));
        let flag = unavailable.clone();
        let open_attempts = attempts.clone();
        let audio = Audio::with_output(move |device, id, format| {
            open_attempts.fetch_add(1, Ordering::SeqCst);
            if flag.load(Ordering::SeqCst) {
                *device = 0;
                2
            } else {
                unsafe { waveOutOpen(device, id, format, 0, 0, 0) }
            }
        });
        audio.shared.lock().unwrap().volume=0.;
        wait_for(||audio.state().error.is_some());
        audio.send(Command::Restore(None,0,4.,false));
        wait_for(|| {
            let state = audio.state();
            attempts.load(Ordering::SeqCst) >= 2
                && (state.position - 4.).abs() < 0.05
                && state.error.as_deref().is_some_and(|error| error.contains("No audio output"))
        });
        let state = audio.state();
        assert!(!state.playing);
        assert!((state.position - 4.).abs() < 0.05);
        if outputs().is_empty() {
            println!("SKIP: audio recovery after reconnect requires a Windows audio output");
            return;
        }
        unavailable.store(false,Ordering::SeqCst);
        wait_for(||audio.state().notice.is_some());
        assert!(!audio.state().playing);assert!((audio.state().position-4.).abs()<0.05);
        audio.send(Command::Pause);wait_for(||audio.state().position>4.2);
        unavailable.store(true,Ordering::SeqCst);audio.send(Command::Output(String::new()));
        wait_for(||audio.state().error.as_deref().is_some_and(|e|e.contains("No audio output")));
        assert!(!audio.state().playing);let mark=audio.state().position;
        audio.shared.lock().unwrap().notice=None;
        unavailable.store(false,Ordering::SeqCst);
        wait_for(||audio.state().notice.is_some());
        assert!((audio.state().position-mark).abs()<0.05);
        audio.send(Command::Pause);wait_for(||audio.state().position>mark+0.2);
        audio.send(Command::Output("Winamp Craft deliberately missing output".into()));
        wait_for(||audio.state().error.as_deref().is_some_and(|e|e.contains("Selected output unavailable")));
        assert!(audio.state().playing);
    }
    #[test] fn flat_filter_preserves_signal(){for freq in FREQS{let mut f=Filter::default();f.configure(freq,0.,44100.);for i in 0..500{let x=(i as f32*0.13).sin()*0.2;assert!((f.run(x,0)-x).abs()<0.00001);}}}
    #[test] fn boost_changes_sound(){let mut f=Filter::default();f.configure(1000.,6.,44100.);let mut sum=0.;for i in 0..4410{let x=(i as f32*std::f32::consts::TAU*1000./44100.).sin()*0.1;let y=f.run(x,0);if i>1000{sum+=y*y;}}assert!(sum>50. && sum<75.);}
    #[test] fn decoder_reads_generated_wav(){unsafe{let _=CoInitializeEx(None,COINIT_MULTITHREADED);MFStartup(MF_VERSION,MFSTARTUP_FULL).unwrap();}let path=std::env::current_dir().unwrap().join("test-tone.wav");let samples:Vec<i16>=(0..8820).map(|i|((i as f32*0.1).sin()*8000.)as i16).collect();let data_len=(samples.len()*2)as u32;let mut wav=Vec::new();wav.extend_from_slice(b"RIFF");wav.extend((36+data_len).to_le_bytes());wav.extend_from_slice(b"WAVEfmt ");wav.extend(16u32.to_le_bytes());wav.extend(1u16.to_le_bytes());wav.extend(2u16.to_le_bytes());wav.extend(44100u32.to_le_bytes());wav.extend(176400u32.to_le_bytes());wav.extend(4u16.to_le_bytes());wav.extend(16u16.to_le_bytes());wav.extend_from_slice(b"data");wav.extend(data_len.to_le_bytes());for s in samples{wav.extend(s.to_le_bytes());}std::fs::create_dir_all(path.parent().unwrap()).unwrap();std::fs::write(&path,wav).unwrap();let(decoded,rate,ch)=decode(&path).unwrap();assert_eq!(rate,44100);assert_eq!(ch,2);assert!(decoded.len()>=8800);assert!(decoded.iter().any(|s|s.abs()>0.2));unsafe{MFShutdown().unwrap();CoUninitialize();}}
}
