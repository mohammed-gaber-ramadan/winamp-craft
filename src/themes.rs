use eframe::egui::Color32;
#[derive(Clone, Copy)]
pub struct Theme { pub name: &'static str, pub description: &'static str, pub panel: Color32, pub text: Color32, pub accent: Color32, pub gold: Color32, pub display: Color32, pub metal: Color32 }
const fn rgb(r:u8,g:u8,b:u8)->Color32 { Color32::from_rgb(r,g,b) }
// Smooth interpretations of familiar skins, sharing the classic layout.
pub const THEMES: [Theme;10] = [
    Theme{name:"Winamp Classic",description:"Navy / silver / green",panel:rgb(37,37,56),text:rgb(174,179,197),accent:rgb(78,244,108),gold:rgb(226,203,125),display:rgb(7,13,17),metal:rgb(180,184,203)},
    Theme{name:"Winamp Modern",description:"Brushed silver / blue",panel:rgb(51,61,77),text:rgb(198,209,224),accent:rgb(105,202,255),gold:rgb(213,226,241),display:rgb(9,20,32),metal:rgb(188,203,218)},
    Theme{name:"Bento",description:"Charcoal / warm orange",panel:rgb(43,43,45),text:rgb(199,198,193),accent:rgb(255,171,66),gold:rgb(255,196,108),display:rgb(16,15,13),metal:rgb(172,169,162)},
    Theme{name:"Big Bento",description:"Deep graphite / amber",panel:rgb(30,33,38),text:rgb(196,204,214),accent:rgb(255,195,69),gold:rgb(247,152,65),display:rgb(9,12,16),metal:rgb(145,157,172)},
    Theme{name:"MMD3",description:"Futuristic steel / electric blue",panel:rgb(32,44,60),text:rgb(176,204,226),accent:rgb(66,220,255),gold:rgb(115,190,245),display:rgb(3,14,24),metal:rgb(139,175,200)},
    Theme{name:"Multipass",description:"Industrial olive / lime",panel:rgb(46,51,43),text:rgb(197,205,180),accent:rgb(196,239,96),gold:rgb(220,193,116),display:rgb(13,18,8),metal:rgb(171,181,145)},
    Theme{name:"Nucleo NLog",description:"Deep violet / lavender",panel:rgb(42,34,58),text:rgb(207,192,226),accent:rgb(198,158,255),gold:rgb(228,192,255),display:rgb(14,8,23),metal:rgb(183,163,203)},
    Theme{name:"Spirit",description:"Ocean blue / cool aqua",panel:rgb(21,51,62),text:rgb(174,217,224),accent:rgb(97,244,223),gold:rgb(144,223,240),display:rgb(4,20,26),metal:rgb(138,191,201)},
    Theme{name:"Quinto Black CT",description:"Piano black / white",panel:rgb(24,24,27),text:rgb(183,185,193),accent:rgb(236,239,247),gold:rgb(194,200,214),display:rgb(5,5,7),metal:rgb(146,149,160)},
    Theme{name:"Fusion AMPdeck",description:"Retro blue / gold",panel:rgb(27,37,71),text:rgb(177,193,231),accent:rgb(123,204,255),gold:rgb(241,193,98),display:rgb(6,12,29),metal:rgb(161,176,213)},
];
pub fn theme(index:usize)->Theme { THEMES[index.min(THEMES.len()-1)] }

#[derive(Clone,serde::Serialize,serde::Deserialize)]
pub struct Palette{pub name:String,pub panel:[u8;3],pub text:[u8;3],pub accent:[u8;3],pub gold:[u8;3],pub display:[u8;3],pub metal:[u8;3]}
impl Palette{
 pub fn from_theme(theme:Theme)->Self{Self{name:"My theme".into(),panel:theme.panel.to_array()[..3].try_into().unwrap(),text:theme.text.to_array()[..3].try_into().unwrap(),accent:theme.accent.to_array()[..3].try_into().unwrap(),gold:theme.gold.to_array()[..3].try_into().unwrap(),display:theme.display.to_array()[..3].try_into().unwrap(),metal:theme.metal.to_array()[..3].try_into().unwrap()}}
 pub fn theme(&self)->Theme{let color=|a:[u8;3]|Color32::from_rgb(a[0],a[1],a[2]);Theme{name:"Custom",description:"Your original palette",panel:color(self.panel),text:color(self.text),accent:color(self.accent),gold:color(self.gold),display:color(self.display),metal:color(self.metal)}}
}
