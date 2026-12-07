//! Windows System Media Transport Controls: the media flyout, lock screen and hardware media keys.
use windows::{core::*,Foundation::TypedEventHandler,Media::*,Storage::{StorageFile,Streams::RandomAccessStreamReference},Win32::System::WinRT::*};
use std::{path::PathBuf,sync::mpsc};
#[derive(Clone,Copy,Debug,PartialEq)]pub enum Action{Play,Pause,Stop,Previous,Next}
#[derive(Clone,Default,PartialEq)]
pub struct Now{pub playing:bool,pub title:String,pub artist:String,pub art:Option<PathBuf>}
pub struct Media{controls:SystemMediaTransportControls,token:i64,pub events:mpsc::Receiver<Action>,last:Option<Now>}
impl Media{
 pub fn new(ctx:eframe::egui::Context)->std::result::Result<Self,String>{unsafe{
  let _=RoInitialize(RO_INIT_SINGLETHREADED);
  let hwnd=crate::taskbar::main_window().ok_or("player window not found")?;
  let interop:ISystemMediaTransportControlsInterop=factory::<SystemMediaTransportControls,ISystemMediaTransportControlsInterop>().map_err(|e|e.to_string())?;
  let controls:SystemMediaTransportControls=interop.GetForWindow(hwnd).map_err(|e|e.to_string())?;
  controls.SetIsEnabled(true).map_err(|e|e.to_string())?;let _=controls.SetIsPlayEnabled(true);let _=controls.SetIsPauseEnabled(true);let _=controls.SetIsStopEnabled(true);let _=controls.SetIsPreviousEnabled(true);let _=controls.SetIsNextEnabled(true);
  let(tx,events)=mpsc::channel();
  let token=controls.ButtonPressed(&TypedEventHandler::<SystemMediaTransportControls,SystemMediaTransportControlsButtonPressedEventArgs>::new(move|_,args|{
   if let Some(args)=args.as_ref(){let action=match args.Button()?{SystemMediaTransportControlsButton::Play=>Some(Action::Play),SystemMediaTransportControlsButton::Pause=>Some(Action::Pause),SystemMediaTransportControlsButton::Stop=>Some(Action::Stop),SystemMediaTransportControlsButton::Previous=>Some(Action::Previous),SystemMediaTransportControlsButton::Next=>Some(Action::Next),_=>None};if let Some(action)=action{let _=tx.send(action);ctx.request_repaint();}}Ok(())
  })).map_err(|e|e.to_string())?;
  Ok(Self{controls,token,events,last:None})
 }}
 pub fn update(&mut self,now:Now){
  if self.last.as_ref()==Some(&now){return;}
  let _=self.controls.SetPlaybackStatus(if now.playing{MediaPlaybackStatus::Playing}else{MediaPlaybackStatus::Paused});
  let details_changed=self.last.as_ref().is_none_or(|l|l.title!=now.title||l.artist!=now.artist||l.art!=now.art);
  if details_changed{if let Ok(display)=self.controls.DisplayUpdater(){
   let _=display.SetType(MediaPlaybackType::Music);
   if let Ok(music)=display.MusicProperties(){let _=music.SetTitle(&HSTRING::from(&now.title));let _=music.SetArtist(&HSTRING::from(&now.artist));}
   // Cover art for the Windows media flyout; a missing picture simply leaves it blank.
   let thumbnail=now.art.as_ref().filter(|p|p.is_file()).and_then(|p|StorageFile::GetFileFromPathAsync(&HSTRING::from(p.as_os_str())).ok()).and_then(|op|op.join().ok()).and_then(|file|RandomAccessStreamReference::CreateFromFile(&file).ok());
   let _=display.SetThumbnail(thumbnail.as_ref());
   let _=display.Update();
  }}
  self.last=Some(now);
 }
}
impl Drop for Media{fn drop(&mut self){let _=self.controls.RemoveButtonPressed(self.token);let _=self.controls.SetIsEnabled(false);}}
