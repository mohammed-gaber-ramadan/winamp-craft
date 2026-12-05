pub struct Preset { pub name:&'static str, pub bands:[f32;10] }
pub const PRESETS: [Preset;18] = [
    Preset{name:"Flat",bands:[0.;10]},
    Preset{name:"Rock",bands:[4.,3.,1.,-1.,-2.,1.,3.,4.,4.,3.]},
    Preset{name:"Pop",bands:[-1.,1.,3.,4.,3.,0.,-1.,-1.,0.,1.]},
    Preset{name:"Jazz",bands:[3.,2.,0.,1.,-1.,-1.,0.,2.,3.,4.]},
    Preset{name:"Classical",bands:[3.,2.,1.,0.,-1.,-1.,0.,2.,3.,4.]},
    Preset{name:"Dance",bands:[5.,4.,2.,0.,1.,3.,4.,3.,1.,0.]},
    Preset{name:"Electronic",bands:[5.,4.,1.,-1.,-2.,1.,3.,4.,5.,4.]},
    Preset{name:"Hip-hop",bands:[6.,5.,3.,1.,-1.,-1.,1.,2.,2.,1.]},
    Preset{name:"Bass boost",bands:[7.,6.,4.,2.,0.,0.,0.,0.,0.,0.]},
    Preset{name:"Bass & treble",bands:[5.,4.,2.,0.,-2.,-2.,0.,2.,4.,5.]},
    Preset{name:"Treble boost",bands:[-2.,-2.,-1.,0.,1.,2.,4.,5.,6.,6.]},
    Preset{name:"Vocal",bands:[-3.,-2.,0.,3.,5.,4.,2.,0.,-2.,-3.]},
    Preset{name:"Acoustic",bands:[3.,2.,1.,2.,2.,1.,2.,3.,2.,1.]},
    Preset{name:"Live",bands:[-1.,0.,2.,3.,3.,2.,1.,2.,3.,2.]},
    Preset{name:"Full bass",bands:[8.,7.,5.,3.,1.,-1.,-2.,-2.,-2.,-2.]},
    Preset{name:"Headphones",bands:[2.,3.,2.,0.,-1.,1.,2.,3.,2.,1.]},
    Preset{name:"Soft",bands:[0.,0.,-1.,-2.,-2.,-1.,0.,1.,2.,2.]},
    Preset{name:"Speech",bands:[-6.,-4.,-2.,1.,4.,4.,2.,0.,-3.,-5.]},
];
pub fn preamp(bands:&[f32;10])->f32 { -bands.iter().copied().fold(0.,f32::max) }
pub fn selected(bands:&[f32;10])->&'static str { PRESETS.iter().find(|p| p.bands.iter().zip(bands).all(|(a,b)|(a-b).abs()<0.01)).map(|p|p.name).unwrap_or("Custom") }

