use eframe::egui;
use std::{cell::RefCell,path::PathBuf,sync::mpsc,thread};
use windows::{core::{w,PCWSTR},Win32::{Foundation::*,UI::{Shell::*,WindowsAndMessaging::*},System::{LibraryLoader::GetModuleHandleW,DataExchange::COPYDATASTRUCT}}};

pub const CALLBACK:u32=WM_APP+17;
#[derive(Clone,Debug,PartialEq)]
pub enum Action { Restore, PlayPause, Previous, Next, Quit, MiniPlayer, Open(Vec<PathBuf>) }
/// Marks WM_COPYDATA messages that carry files to open ("WCOP").
const OPEN_FILES:usize=0x57434F50;
thread_local! {
    static EVENTS:RefCell<Option<(mpsc::Sender<Action>,egui::Context)>>=const { RefCell::new(None) };
    static ICON:RefCell<NOTIFYICONDATAW>=RefCell::new(NOTIFYICONDATAW::default());
    static TASKBAR:RefCell<u32>=const { RefCell::new(0) };
}
fn command(id:usize) {match id {1=>emit(Action::Restore),2=>emit(Action::PlayPause),3=>emit(Action::Previous),4=>emit(Action::Next),5=>emit(Action::Quit),6=>emit(Action::MiniPlayer),_=>{}}}
fn emit(action:Action) { EVENTS.with(|s|if let Some((tx,ctx))=&*s.borrow(){let _=tx.send(action);ctx.request_repaint();}); }
unsafe extern "system" fn proc(hwnd:HWND,msg:u32,wp:WPARAM,lp:LPARAM)->LRESULT {
    // A panic must never cross into Windows (Rust would stop the whole program).
    std::panic::catch_unwind(||unsafe{handle(hwnd,msg,wp,lp)}).unwrap_or_else(|_|unsafe{DefWindowProcW(hwnd,msg,wp,lp)})
}
unsafe fn handle(hwnd:HWND,msg:u32,wp:WPARAM,lp:LPARAM)->LRESULT { unsafe {
    if msg==CALLBACK {
        match lp.0 as u32 {
            WM_LBUTTONUP=>emit(Action::Restore),
            WM_RBUTTONUP|WM_CONTEXTMENU=>{
                if let Ok(menu)=CreatePopupMenu(){
                    let item=|menu,id:usize,label:&str|{let text:Vec<u16>=crate::i18n::plain(label).encode_utf16().chain(Some(0)).collect();let _=AppendMenuW(menu,MF_STRING,id,PCWSTR(text.as_ptr()));};
                    for (id,label) in [(1,"Show Winamp Craft"),(6,"Mini player"),(2,"Play / Pause"),(3,"Previous track"),(4,"Next track")] { item(menu,id,label); }
                    let _=AppendMenuW(menu,MF_SEPARATOR,0,None);
                    item(menu,5,"Exit Winamp Craft");
                    let mut point=POINT::default();let _=GetCursorPos(&mut point);let _=SetForegroundWindow(hwnd);
                    let _=TrackPopupMenu(menu,TPM_RIGHTBUTTON,point.x,point.y,None,hwnd,None);
                    let _=PostMessageW(Some(hwnd),WM_NULL,WPARAM(0),LPARAM(0));let _=DestroyMenu(menu);
                }
            },_=>{}
        }
        return LRESULT(0);
    }
    if msg!=0 && TASKBAR.with(|t|*t.borrow()==msg) { ICON.with(|data|{let _=Shell_NotifyIconW(NIM_ADD,&*data.borrow());});return LRESULT(0); }
    // Windows does not schedule paint events for hidden windows. A low-rate
    // native tick lets the player advance its playlist and consume tray actions.
    if msg==WM_TIMER {
        if let Some(player)=crate::taskbar::main_window() {
            if !IsWindowVisible(player).as_bool() || IsIconic(player).as_bool(){let _=PostMessageW(Some(player),WM_PAINT,WPARAM(0),LPARAM(0));}
        }
        return LRESULT(0);
    }
    if msg==WM_COMMAND {command(wp.0 & 0xffff);return LRESULT(0);}
    if msg==WM_COPYDATA {
        let data=&*(lp.0 as *const COPYDATASTRUCT);
        if data.dwData==OPEN_FILES && !data.lpData.is_null() && data.cbData<=1<<20 {
            let units=std::slice::from_raw_parts(data.lpData as *const u16,data.cbData as usize/2);
            let paths:Vec<PathBuf>=String::from_utf16_lossy(units).split('\n').filter(|p|!p.is_empty()).map(PathBuf::from).collect();
            if !paths.is_empty(){emit(Action::Open(paths));}
            return LRESULT(1);
        }
        return LRESULT(0);
    }
    if msg==WM_CLOSE {let _=DestroyWindow(hwnd);return LRESULT(0);}
    if msg==WM_DESTROY {ICON.with(|data|{let _=Shell_NotifyIconW(NIM_DELETE,&*data.borrow());});PostQuitMessage(0);return LRESULT(0);}
    DefWindowProcW(hwnd,msg,wp,lp)
} }

pub struct Tray { pub registered:bool,hwnd:usize, pub events:mpsc::Receiver<Action>, worker:Option<thread::JoinHandle<()>> }
impl Tray {
    pub fn post(&self,action:Action) {unsafe{let id=match action{Action::Restore=>1,Action::PlayPause=>2,Action::Previous=>3,Action::Next=>4,Action::Quit=>5,Action::MiniPlayer=>6,Action::Open(_)=>return};let _=PostMessageW(Some(HWND(self.hwnd as *mut _)),WM_COMMAND,WPARAM(id),LPARAM(0));}}
    pub fn new(ctx:egui::Context,allow_unregistered_for_test:bool)->Result<Self,String> {
        let (tx,events)=mpsc::channel();let (ready_tx,ready_rx)=mpsc::sync_channel(1);
        let worker=thread::spawn(move||unsafe {
            EVENTS.with(|e|*e.borrow_mut()=Some((tx,ctx)));
            let result=(||->Result<(HWND,HICON,bool),String>{
                let instance=GetModuleHandleW(None).map_err(|e|format!("GetModuleHandle: {e}"))?;
                let class=WNDCLASSW{lpfnWndProc:Some(proc),hInstance:HINSTANCE(instance.0),lpszClassName:w!("WinampCraftTray"),..Default::default()};
                let registered=RegisterClassW(&class);if registered==0{return Err(format!("RegisterClass: {}",windows::core::Error::from_thread()));}
                let hwnd=CreateWindowExW(WINDOW_EX_STYLE::default(),w!("WinampCraftTray"),w!("Winamp Craft notification icon"),WS_OVERLAPPED,0,0,0,0,None,None,Some(HINSTANCE(instance.0)),None).map_err(|e|format!("CreateWindow: {e}"))?;
                let pixels=icon_data(32);let mut bgra=Vec::new();
                for row in pixels.rgba.chunks_exact(32*4).rev(){for p in row.chunks_exact(4){bgra.extend_from_slice(&[p[2],p[1],p[0],p[3]]);}}
                let icon=CreateIcon(None,32,32,1,32,[0u8;128].as_ptr(),bgra.as_ptr()).map_err(|e|format!("CreateIcon: {e}"))?;
                let mut data=NOTIFYICONDATAW{cbSize:std::mem::size_of::<NOTIFYICONDATAW>()as u32,hWnd:hwnd,uID:1,uFlags:NIF_MESSAGE|NIF_ICON|NIF_TIP,uCallbackMessage:CALLBACK,hIcon:icon,..Default::default()};
                let tip:Vec<u16>="Winamp Craft - click to open; right-click for controls".encode_utf16().collect();data.szTip[..tip.len()].copy_from_slice(&tip);
                let registered=Shell_NotifyIconW(NIM_ADD,&data).as_bool();
                if !registered && !allow_unregistered_for_test{let _=DestroyIcon(icon);let _=DestroyWindow(hwnd);return Err(format!("Shell_NotifyIcon: {}",windows::core::Error::from_thread()));}
                ICON.with(|s|*s.borrow_mut()=data);
                TASKBAR.with(|t|*t.borrow_mut()=RegisterWindowMessageW(w!("TaskbarCreated")));
                SetTimer(Some(hwnd),1,200,None);
                Ok((hwnd,icon,registered))
            })();
            match result {
                Ok((hwnd,icon,registered))=>{let _=ready_tx.send(Ok((hwnd.0 as usize,registered)));let mut msg=MSG::default();while GetMessageW(&mut msg,None,0,0).0>0{let _=TranslateMessage(&msg);DispatchMessageW(&msg);}let _=DestroyIcon(icon);},
                Err(error)=>{let _=ready_tx.send(Err(error.to_string()));}
            }
        });
        match ready_rx.recv() { Ok(Ok((hwnd,registered)))=>Ok(Self{registered,hwnd,events,worker:Some(worker)}),Ok(Err(e))=>Err(e),Err(e)=>Err(e.to_string()) }
    }
}
impl Drop for Tray { fn drop(&mut self){unsafe{let _=PostMessageW(Some(HWND(self.hwnd as *mut _)),WM_CLOSE,WPARAM(0),LPARAM(0));}if let Some(worker)=self.worker.take(){let _=worker.join();}} }

/// The app icon: a gold lightning bolt on a dark rounded tile (same drawing as build.rs).
pub fn icon_data(size:u32)->egui::IconData {
    let bolt=[(0.58,0.14),(0.27,0.53),(0.46,0.53),(0.34,0.87),(0.76,0.43),(0.56,0.43),(0.72,0.14)];
    let (margin,radius)=(0.04f32,0.2f32);
    let mut rgba=Vec::with_capacity((size*size*4) as usize);
    for y in 0..size {for x in 0..size {
        let (mut tile,mut gold)=(0u32,0u32);
        for sy in 0..4 {for sx in 0..4 {
            let px=(x as f32+(sx as f32+0.5)/4.)/size as f32;let py=(y as f32+(sy as f32+0.5)/4.)/size as f32;
            let cx=px.clamp(margin+radius,1.-margin-radius);let cy=py.clamp(margin+radius,1.-margin-radius);
            if (px-cx).powi(2)+(py-cy).powi(2)<=radius*radius&&(margin..=1.-margin).contains(&px)&&(margin..=1.-margin).contains(&py){
                tile+=1;
                let mut inside=false;let mut j=bolt.len()-1;
                for i in 0..bolt.len(){let (ax,ay)=bolt[i];let (bx,by)=bolt[j];if (ay>py)!=(by>py)&&px<(bx-ax)*(py-ay)/(by-ay)+ax{inside=!inside;}j=i;}
                if inside{gold+=1;}
            }
        }}
        let mix=if tile>0{gold as f32/tile as f32}else{0.};
        let c=|a:f32,b:f32|(a*(1.-mix)+b*mix) as u8;
        rgba.extend([c(37.,246.),c(37.,186.),c(56.,58.),(tile*255/16) as u8]);
    }}
    egui::IconData{rgba,width:size,height:size}
}

pub fn restore_existing()->bool { unsafe {
    if let Ok(hwnd)=FindWindowW(w!("WinampCraftTray"),w!("Winamp Craft notification icon")) {
        let _=PostMessageW(Some(hwnd),WM_COMMAND,WPARAM(1),LPARAM(0));true
    }else{false}
} }

/// Hand files to the Winamp Craft that is already running ("Open with" from File Explorer).
pub fn send_open(paths:&[PathBuf])->bool { unsafe {
    let Ok(hwnd)=FindWindowW(w!("WinampCraftTray"),w!("Winamp Craft notification icon")) else {return false};
    let text:Vec<u16>=paths.iter().map(|p|p.to_string_lossy().into_owned()).collect::<Vec<_>>().join("\n").encode_utf16().collect();
    let data=COPYDATASTRUCT{dwData:OPEN_FILES,cbData:(text.len()*2) as u32,lpData:text.as_ptr() as *mut _};
    let mut result=0usize;
    SendMessageTimeoutW(hwnd,WM_COPYDATA,WPARAM(0),LPARAM(&data as *const _ as isize),SMTO_ABORTIFHUNG,5000,Some(&mut result)).0!=0 && result==1
} }

// Native state queried by the application's opt-in lifecycle verification.
pub fn player_visible()->bool {unsafe{crate::taskbar::main_window().is_some_and(|hwnd|IsWindowVisible(hwnd).as_bool())}}

