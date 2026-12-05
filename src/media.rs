//! Windows System Media Transport Controls (also routes hardware media keys).
use windows::{core::*,Foundation::TypedEventHandler,Media::*,Win32::{System::WinRT::*,UI::WindowsAndMessaging::*}};
use std::sync::mpsc;
#[derive(Clone,Copy)]pub enum Action{Play,Pause,Stop,Previous,Next}
pub struct Media{controls:SystemMediaTransportControls,token:i64,pub events:mpsc::Receiver<Action>,last:(bool,String)}
impl Media{
 pub fn new(ctx:eframe::egui::Context)->std::result::Result<Self,String>{unsafe{
  let _=RoInitialize(RO_INIT_SINGLETHREADED);
  let hwnd=FindWindowW(None,w!("Winamp Craft")).map_err(|e|e.to_string())?;
  let interop:ISystemMediaTransportControlsInterop=factory::<SystemMediaTransportControls,ISystemMediaTransportControlsInterop>().map_err(|e|e.to_string())?;
  let controls:SystemMediaTransportControls=interop.GetForWindow(hwnd).map_err(|e|e.to_string())?;
  controls.SetIsEnabled(true).map_err(|e|e.to_string())?;let _=controls.SetIsPlayEnabled(true);let _=controls.SetIsPauseEnabled(true);let _=controls.SetIsStopEnabled(true);let _=controls.SetIsPreviousEnabled(true);let _=controls.SetIsNextEnabled(true);
  let(tx,events)=mpsc::channel();
  let token=controls.ButtonPressed(&TypedEventHandler::<SystemMediaTransportControls,SystemMediaTransportControlsButtonPressedEventArgs>::new(move|_,args|{
   if let Some(args)=args.as_ref(){let action=match args.Button()?{SystemMediaTransportControlsButton::Play=>Some(Action::Play),SystemMediaTransportControlsButton::Pause=>Some(Action::Pause),SystemMediaTransportControlsButton::Stop=>Some(Action::Stop),SystemMediaTransportControlsButton::Previous=>Some(Action::Previous),SystemMediaTransportControlsButton::Next=>Some(Action::Next),_=>None};if let Some(action)=action{let _=tx.send(action);ctx.request_repaint();}}Ok(())
  })).map_err(|e|e.to_string())?;
  Ok(Self{controls,token,events,last:(false,String::new())})
 }}
 pub fn update(&mut self,playing:bool,title:String){if self.last==(playing,title.clone()){return;}let _=self.controls.SetPlaybackStatus(if playing{MediaPlaybackStatus::Playing}else{MediaPlaybackStatus::Paused});if let Ok(display)=self.controls.DisplayUpdater(){let _=display.SetType(MediaPlaybackType::Music);if let Ok(music)=display.MusicProperties(){let _=music.SetTitle(&HSTRING::from(&title));}let _=display.Update();}self.last=(playing,title);}
}
impl Drop for Media{fn drop(&mut self){let _=self.controls.RemoveButtonPressed(self.token);let _=self.controls.SetIsEnabled(false);}}
