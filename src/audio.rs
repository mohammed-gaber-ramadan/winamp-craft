use std::{path::PathBuf, sync::{Arc,Mutex,mpsc}, thread, time::Duration};
use windows::{core::PCWSTR, Win32::{Media::MediaFoundation::*, System::Com::*}};
pub const FREQS: [f32;10] = [60.,170.,310.,600.,1000.,3000.,6000.,12000.,14000.,16000.];
#[derive(Clone)]
pub struct State {
    pub playing: bool, pub loading: bool, pub finished: bool, pub position: f32, pub duration: f32,
    pub volume: f32, pub balance: f32, pub enabled: bool, pub preamp: f32, pub bands: [f32;10],
    pub spectrum: [f32;19], pub waveform: [f32;80], pub rate: u32, pub channels: u16, pub error: Option<String>,
}
impl Default for State { fn default()->Self { Self { playing:false,loading:false,finished:false,position:0.,duration:0.,volume:0.65,balance:0.,enabled:true,preamp:0.,bands:[0.;10],spectrum:[0.;19],waveform:[0.;80],rate:44100,channels:2,error:None } } }
pub enum Command { Load(Option<PathBuf>,usize), Pause, Stop, Seek(f32), Quit }
pub struct Audio { pub shared: Arc<Mutex<State>>, tx: mpsc::Sender<Command> }
impl Audio {
    pub fn new()->Self {
        let shared=Arc::new(Mutex::new(State::default()));
        let (tx,rx)=mpsc::channel(); let state=shared.clone();
        thread::spawn(move||worker(rx,state));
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
pub fn demo(index:usize)->Vec<f32> {
    let sr=44100.; let length=32.; let roots=[130.8128,146.8324,110.];
    let mut out=Vec::with_capacity((sr*length*2.) as usize);
    let notes=[0.,7.,12.,7.,3.,10.,15.,10.,5.,12.,17.,12.,3.,10.,15.,19.];
    for i in 0..(sr*length) as usize {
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
pub fn decode(path:&PathBuf)->Result<(Vec<f32>,u32,u16),String> {
    unsafe {
        let wide:Vec<u16>=path.to_string_lossy().encode_utf16().chain(Some(0)).collect();
        let reader=MFCreateSourceReaderFromURL(PCWSTR(wide.as_ptr()),None).map_err(|e|e.to_string())?;
        let stream=MF_SOURCE_READER_FIRST_AUDIO_STREAM.0 as u32;
        reader.SetStreamSelection(MF_SOURCE_READER_ALL_STREAMS.0 as u32,false).map_err(|e|e.to_string())?;
        reader.SetStreamSelection(stream,true).map_err(|e|e.to_string())?;
        let media=MFCreateMediaType().map_err(|e|e.to_string())?;
        media.SetGUID(&MF_MT_MAJOR_TYPE,&MFMediaType_Audio).map_err(|e|e.to_string())?;
        media.SetGUID(&MF_MT_SUBTYPE,&MFAudioFormat_PCM).map_err(|e|e.to_string())?;
        media.SetUINT32(&MF_MT_AUDIO_BITS_PER_SAMPLE,16).map_err(|e|e.to_string())?;
        reader.SetCurrentMediaType(stream,None,&media).map_err(|e|e.to_string())?;
        let format=reader.GetCurrentMediaType(stream).map_err(|e|e.to_string())?;
        let rate=format.GetUINT32(&MF_MT_AUDIO_SAMPLES_PER_SECOND).map_err(|e|e.to_string())?;
        let channels=format.GetUINT32(&MF_MT_AUDIO_NUM_CHANNELS).map_err(|e|e.to_string())? as usize;
        if rate==0 || channels==0 { return Err("Invalid audio format".into()); }
        let mut out=Vec::new();
        loop {
            let mut sample=None; let mut flags=0;
            reader.ReadSample(stream,0,None,Some(&mut flags),None,Some(&mut sample)).map_err(|e|e.to_string())?;
            if let Some(sample)=sample {
                let buffer=sample.ConvertToContiguousBuffer().map_err(|e|e.to_string())?;
                let mut ptr=std::ptr::null_mut(); let mut len=0;
                buffer.Lock(&mut ptr,None,Some(&mut len)).map_err(|e|e.to_string())?;
                let bytes=std::slice::from_raw_parts(ptr,len as usize);
                out.extend(bytes.chunks_exact(2).map(|b|i16::from_le_bytes([b[0],b[1]]) as f32/32768.));
                buffer.Unlock().map_err(|e|e.to_string())?;
            }
            if flags & MF_SOURCE_READERF_ENDOFSTREAM.0 as u32 != 0 { break; }
        }
        if out.is_empty() { return Err("This file contains no playable audio.".into()); }
        let frames=out.len()/channels;
        let dest_frames=(frames as f64*44100./rate as f64) as usize;
        let mut stereo=Vec::with_capacity(dest_frames*2);
        for n in 0..dest_frames {
            let source=n as f64*rate as f64/44100.;
            let a=(source as usize).min(frames-1); let b=(a+1).min(frames-1); let f=(source-a as f64) as f32;
            for ch in 0..2 { let c=ch.min(channels-1); stereo.push(out[a*channels+c]*(1.-f)+out[b*channels+c]*f); }
        }
        Ok((stereo,rate,channels as u16))
    }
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
}
struct Block { header:Box<Header>, data:Vec<i16>, queued:bool, end:usize }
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
fn worker(rx:mpsc::Receiver<Command>, shared:Arc<Mutex<State>>) {
    unsafe {
        let _=CoInitializeEx(None,COINIT_MULTITHREADED);
        if let Err(e)=MFStartup(MF_VERSION,MFSTARTUP_FULL) { shared.lock().unwrap().error=Some(format!("Audio initialization: {e}")); return; }
        let format=WaveFormat{tag:1,channels:2,rate:44100,byte_rate:176400,align:4,bits:16,extra:0};
        let mut device=0; let code=waveOutOpen(&mut device,u32::MAX,&format,0,0,0);
        if code!=0 { shared.lock().unwrap().error=Some(format!("Cannot open the audio output (code {code}). Check your Windows sound device.")); let _=MFShutdown(); CoUninitialize(); return; }
        let size=std::mem::size_of::<Header>() as u32;
        let mut blocks:Vec<Block>=(0..3).map(|_|{
            let mut data=vec![0i16;2048];
            let mut header=Box::new(Header{data:data.as_mut_ptr() as *mut u8,length:4096,recorded:0,user:0,flags:0,loops:0,next:std::ptr::null_mut(),reserved:0});
            waveOutPrepareHeader(device,&mut *header,size);
            Block{header,data,queued:false,end:0}
        }).collect();
        let mut samples=Vec::new(); let mut cursor=0; let mut filters=[Filter::default();10]; let mut was_playing=false;
        'outer:loop {
            while let Ok(cmd)=rx.try_recv() {
                match cmd {
                    Command::Quit=>break 'outer,
                    Command::Load(path,index)=>{
                        waveOutReset(device); for b in &mut blocks { b.queued=false; }
                        { let mut s=shared.lock().unwrap();s.loading=true;s.playing=false;s.finished=false;s.position=0.;s.error=None; }
                        let result=if let Some(p)=path { decode(&p) } else { Ok((demo(index),44100,2)) };
                        let mut s=shared.lock().unwrap();s.loading=false;
                        match result { Ok((data,rate,channels))=>{ samples=data;cursor=0;s.duration=samples.len() as f32/88200.;s.rate=rate;s.channels=channels;s.playing=true;filters=[Filter::default();10]; },
                        Err(e)=>{samples.clear();s.duration=0.;s.error=Some(format!("Could not open this track: {e}"));} }
                        was_playing=false; waveOutRestart(device);
                    }
                    Command::Pause=>{let mut s=shared.lock().unwrap();s.playing=!s.playing;s.finished=false;}
                    Command::Stop=>{waveOutReset(device);for b in &mut blocks {b.queued=false;}cursor=0;let mut s=shared.lock().unwrap();s.playing=false;s.finished=false;s.position=0.;s.spectrum=[0.;19];filters=[Filter::default();10];}
                    Command::Seek(pos)=>{waveOutReset(device);for b in &mut blocks {b.queued=false;}cursor=((pos.max(0.)*44100.) as usize*2).min(samples.len());shared.lock().unwrap().position=cursor as f32/88200.;filters=[Filter::default();10];}
                }
            }
            let state=shared.lock().unwrap().clone();
            if state.playing!=was_playing { if state.playing {waveOutRestart(device);}else{waveOutPause(device);} was_playing=state.playing; }
            if state.playing && !samples.is_empty() {
                for (i,filter) in filters.iter_mut().enumerate() {filter.configure(FREQS[i],if state.enabled{state.bands[i]}else{0.},44100.);}
                for block in &mut blocks {
                    let done=std::ptr::read_volatile(&block.header.flags)&1 != 0;
                    if block.queued && done { block.queued=false;shared.lock().unwrap().position=block.end as f32/88200.; }
                    if !block.queued && cursor<samples.len() {
                        let count=(samples.len()-cursor).min(2048);
                        let spec=spectrum(&samples[cursor..cursor+count]);
                        let preamp=if state.enabled {10f32.powf(state.preamp/20.)}else{1.};
                        for i in 0..count {
                            let ch=i%2;let mut x=samples[cursor+i];
                            if state.enabled {for f in &mut filters {x=f.run(x,ch);}}
                            let bal=if ch==0 {1.-state.balance.max(0.)}else{1.+state.balance.min(0.)};
                            block.data[i]=(x*preamp*state.volume*bal*32767.).clamp(-32767.,32767.) as i16;
                        }
                        block.header.length=(count*2) as u32;cursor+=count;block.end=cursor;
                        let result=waveOutWrite(device,&mut *block.header,size);
                        if result==0 {block.queued=true;let mut s=shared.lock().unwrap();s.spectrum=spec;for i in 0..80{s.waveform[i]=samples[(block.end-count+(i*count/80/2)*2).min(samples.len()-1)];}}
                        else {let mut s=shared.lock().unwrap();s.error=Some(format!("Audio output error {result}"));s.playing=false;}
                    }
                }
                if cursor>=samples.len() && blocks.iter().all(|b|!b.queued) {let mut s=shared.lock().unwrap();s.playing=false;s.finished=true;s.spectrum=[0.;19];}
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
    #[test] fn flat_filter_preserves_signal(){for freq in FREQS{let mut f=Filter::default();f.configure(freq,0.,44100.);for i in 0..500{let x=(i as f32*0.13).sin()*0.2;assert!((f.run(x,0)-x).abs()<0.00001);}}}
    #[test] fn boost_changes_sound(){let mut f=Filter::default();f.configure(1000.,6.,44100.);let mut sum=0.;for i in 0..4410{let x=(i as f32*std::f32::consts::TAU*1000./44100.).sin()*0.1;let y=f.run(x,0);if i>1000{sum+=y*y;}}assert!(sum>50. && sum<75.);}
    #[test] fn decoder_reads_generated_wav(){unsafe{let _=CoInitializeEx(None,COINIT_MULTITHREADED);MFStartup(MF_VERSION,MFSTARTUP_FULL).unwrap();}let path=std::env::current_dir().unwrap().join("test-tone.wav");let samples:Vec<i16>=(0..8820).map(|i|((i as f32*0.1).sin()*8000.)as i16).collect();let data_len=(samples.len()*2)as u32;let mut wav=Vec::new();wav.extend_from_slice(b"RIFF");wav.extend((36+data_len).to_le_bytes());wav.extend_from_slice(b"WAVEfmt ");wav.extend(16u32.to_le_bytes());wav.extend(1u16.to_le_bytes());wav.extend(2u16.to_le_bytes());wav.extend(44100u32.to_le_bytes());wav.extend(176400u32.to_le_bytes());wav.extend(4u16.to_le_bytes());wav.extend(16u16.to_le_bytes());wav.extend_from_slice(b"data");wav.extend(data_len.to_le_bytes());for s in samples{wav.extend(s.to_le_bytes());}std::fs::create_dir_all(path.parent().unwrap()).unwrap();std::fs::write(&path,wav).unwrap();let(decoded,rate,ch)=decode(&path).unwrap();assert_eq!(rate,44100);assert_eq!(ch,2);assert!(decoded.len()>=8800);assert!(decoded.iter().any(|s|s.abs()>0.2));unsafe{MFShutdown().unwrap();CoUninitialize();}}
}
