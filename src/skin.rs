use eframe::egui::{self,Color32,Pos2,Rect,Vec2,Stroke,Response,Sense,Id};
pub const BG: Color32=Color32::from_rgb(37,37,56);
pub const LIGHT: Color32=Color32::from_rgb(143,146,161);
pub const GREEN: Color32=Color32::from_rgb(0,255,0);
pub const DIM: Color32=Color32::from_rgb(0,67,19);
pub const INK: Color32=Color32::from_rgb(0,0,0);
pub const GOLD: Color32=Color32::from_rgb(205,191,123);
// Default Classic palette and panel geometry; later skins can reuse the controls.
pub const MAIN_HEIGHT:f32=116.;
pub const EQ_HEIGHT:f32=116.;
pub const PLAYLIST_HEIGHT:f32=116.;
pub const PLAYLIST_ROWS:usize=6;
#[derive(Clone,Copy)]
pub enum Icon { Previous, Play, Pause, Stop, Next, Eject, Minimize, Shade, Unshade, Close, Mini, Full }
pub struct Skin { pub p:egui::Painter,pub origin:Pos2,pub scale:f32,pub theme:crate::themes::Theme }
impl Skin {
    pub fn new(ui:&egui::Ui,scale:f32,theme:usize)->Self {Self{p:ui.painter().clone(),origin:ui.min_rect().min,scale,theme:crate::themes::theme(theme)}}
    pub fn color(&self,c:Color32)->Color32 { if c==BG{self.theme.panel}else if c==LIGHT{self.theme.text}else if c==GREEN{self.theme.accent}else if c==GOLD{self.theme.gold}else if c==INK{self.theme.display}else if c==DIM{self.theme.accent.gamma_multiply(0.25)}else{c} }
    pub fn pos(&self,x:f32,y:f32)->Pos2 {self.origin+Vec2::new(x,y)*self.scale}
    pub fn rect(&self,x:f32,y:f32,w:f32,h:f32)->Rect {Rect::from_min_size(self.pos(x,y),Vec2::new(w,h)*self.scale)}
    pub fn fill(&self,x:f32,y:f32,w:f32,h:f32,c:Color32){self.p.rect_filled(self.rect(x,y,w,h),self.scale.min(w*self.scale/3.).min(h*self.scale/3.),self.color(c));}
    pub fn line(&self,x:f32,y:f32,x2:f32,y2:f32,c:Color32){self.p.line_segment([self.pos(x,y),self.pos(x2,y2)],Stroke::new(self.scale*0.65,self.color(c)));}
    pub fn bevel(&self,x:f32,y:f32,w:f32,h:f32,down:bool) {
        let rect=self.rect(x,y,w,h);
        self.p.rect_filled(rect,2.*self.scale,if down{self.theme.display}else{self.theme.panel});
        self.p.rect_stroke(rect,2.*self.scale,Stroke::new(self.scale*0.65,if down{self.theme.text.gamma_multiply(0.45)}else{self.theme.text.gamma_multiply(0.65)}),egui::StrokeKind::Inside);
    }
    pub fn frame(&self,y:f32,h:f32) {
        self.fill(0.,y,275.,h,BG);self.bevel(0.,y,275.,h,false);
        self.line(2.,y+2.,272.,y+2.,Color32::from_rgb(74,76,94));
        self.line(2.,y+2.,2.,y+h-3.,Color32::from_rgb(74,76,94));
        self.line(272.,y+2.,272.,y+h-3.,Color32::from_rgb(12,12,24));
    }
    pub fn metal(&self,x:f32,y:f32,w:f32,h:f32,down:bool) {
        let rect=self.rect(x,y,w,h);
        let base=self.theme.metal;
        // Classic raised silver keys, rasterized at the current display density.
        self.p.rect_filled(rect,0.6*self.scale,base.gamma_multiply(if down{0.75}else{1.}));
        let (hi,lo)=if down{(Color32::from_black_alpha(150),Color32::from_white_alpha(100))}else{(Color32::from_white_alpha(225),Color32::from_black_alpha(160))};
        self.p.rect_stroke(rect,0.6*self.scale,Stroke::new(self.scale*0.65,lo),egui::StrokeKind::Inside);
        self.line(x+0.5,y+0.5,x+w-0.5,y+0.5,hi);
        self.line(x+0.5,y+0.5,x+0.5,y+h-0.5,hi);
        if !down{self.line(x+1.5,y+1.5,x+w-1.5,y+1.5,Color32::from_white_alpha(65));}
    }
    pub fn text(&self,x:f32,y:f32,t:&str,c:Color32,size:f32) {
        crate::text::paint(&self.p,self.pos(x,y-0.7*size),egui::Align2::LEFT_TOP,t,egui::FontId::monospace(9.5*size*self.scale),self.color(c));
    }
    pub fn center(&self,x:f32,y:f32,w:f32,t:&str,c:Color32,size:f32){
        crate::text::paint(&self.p,self.pos(x+w/2.,y-0.7*size),egui::Align2::CENTER_TOP,t,egui::FontId::monospace(9.5*size*self.scale),self.color(c));
    }
    pub fn logo(&self,x:f32,y:f32,size:f32) {
        let points=[(0.58,0.),(0.12,0.54),(0.43,0.54),(0.26,1.),(0.9,0.38),(0.57,0.38),(0.8,0.)];
        // Concave lightning silhouette triangulated for a clean, antialiased edge.
        for indices in [[0,1,2],[0,2,5],[0,5,6],[2,3,4],[2,4,5]] {
            self.p.add(egui::Shape::convex_polygon(indices.iter().map(|&i|self.pos(x+points[i].0*size,y+points[i].1*size)).collect(),self.theme.gold,Stroke::NONE));
        }
    }
    pub fn button(&self,ui:&egui::Ui,id:&str,x:f32,y:f32,w:f32,h:f32,label:&str,lit:bool,tip:&str)->Response {
        let response=ui.interact(self.rect(x,y,w,h),Id::new(id),Sense::click());
        response.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,true,tip));
        let down=response.is_pointer_button_down_on();
        self.control_face(x,y,w,h,down,response.hovered(),lit);
        // Fit labels inside the face and center their actual font metrics.
        let font_size=9.0_f32.min(h-3.).min((w-4.)/(label.chars().count().max(1)as f32*0.61));
        let offset=if down{0.5}else{0.};
        crate::text::paint(&self.p,self.pos(x+w/2.+offset,y+h/2.+offset),egui::Align2::CENTER_CENTER,label,egui::FontId::monospace(font_size*self.scale),if lit{self.theme.accent}else{self.theme.text});
        self.focus(&response,x,y,w,h);
        response.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(crate::i18n::t(tip))
    }
    fn control_face(&self,x:f32,y:f32,w:f32,h:f32,down:bool,hover:bool,lit:bool) {
        let rect=self.rect(x,y,w,h);
        let face=if down{self.theme.display}else if hover{self.theme.panel.lerp_to_gamma(self.theme.text,0.16)}else{self.theme.panel};
        self.p.rect_filled(rect,0.6*self.scale,face);
        self.p.rect_stroke(rect,0.6*self.scale,Stroke::new(0.55*self.scale,self.theme.text.gamma_multiply(0.55)),egui::StrokeKind::Inside);
        let (top,bottom)=if down{(Color32::from_black_alpha(160),Color32::from_white_alpha(40))}else{(Color32::from_white_alpha(55),Color32::from_black_alpha(160))};
        self.line(x+1.,y+0.8,x+w-1.,y+0.8,top);
        self.line(x+0.8,y+1.,x+0.8,y+h-1.,top);
        self.line(x+1.,y+h-0.8,x+w-1.,y+h-0.8,bottom);
        if lit{self.line(x+2.,y+h-1.5,x+w-2.,y+h-1.5,self.theme.accent.gamma_multiply(0.45));}
    }
    fn focus(&self,r:&Response,x:f32,y:f32,w:f32,h:f32) {
        if r.has_focus(){self.p.rect_stroke(self.rect(x+1.,y+1.,w-2.,h-2.),0.,Stroke::new(self.scale*0.65,self.theme.gold),egui::StrokeKind::Inside);}
    }
    // One vector alphabet for the titlebar and both transport rows.
    // Icons never depend on a font's <, [], X or | glyph shapes.
    pub fn icon(&self,x:f32,y:f32,w:f32,h:f32,kind:Icon,color:Color32) {
        let pos=|a:f32,b:f32|self.pos(x+a*w/16.,y+b*h/16.);
        let bar=|a:f32,b:f32,c:f32,d:f32|{self.p.rect_filled(Rect::from_min_max(pos(a,b),pos(c,d)),0.,color);};
        let line=|a:f32,b:f32,c:f32,d:f32|{self.p.line_segment([pos(a,b),pos(c,d)],Stroke::new(self.scale*0.8,color));};
        let triangle=|points:[(f32,f32);3]|{self.p.add(egui::Shape::convex_polygon(points.iter().map(|&(a,b)|pos(a,b)).collect(),color,Stroke::NONE));};
        match kind {
            Icon::Previous=>{bar(1.,2.,3.5,14.);triangle([(14.,2.),(14.,14.),(5.,8.)]);}
            Icon::Play=>triangle([(3.,1.),(3.,15.),(15.,8.)]),
            Icon::Pause=>{bar(3.,2.,6.5,14.);bar(10.,2.,13.5,14.);}
            Icon::Stop=>bar(2.5,2.5,13.5,13.5),
            Icon::Next=>{triangle([(2.,2.),(2.,14.),(11.,8.)]);bar(12.5,2.,15.,14.);}
            Icon::Eject=>{triangle([(1.,10.),(15.,10.),(8.,1.)]);bar(1.,12.5,15.,15.);}
            Icon::Minimize=>bar(1.,12.,15.,14.5),
            Icon::Shade=>{line(1.,2.,15.,2.);line(1.,2.,1.,14.);line(15.,2.,15.,14.);line(1.,14.,15.,14.);bar(2.,3.,14.,6.);}
            Icon::Unshade=>{line(1.,4.,15.,4.);line(1.,4.,1.,12.);line(15.,4.,15.,12.);line(1.,12.,15.,12.);}
            Icon::Close=>{line(2.,2.,14.,14.);line(14.,2.,2.,14.);}
            Icon::Mini=>{line(1.,2.,15.,2.);line(1.,2.,1.,14.);line(15.,2.,15.,14.);line(1.,14.,15.,14.);bar(7.,8.,14.,13.);}
            Icon::Full=>{line(1.,2.,15.,2.);line(1.,2.,1.,14.);line(15.,2.,15.,14.);line(1.,14.,15.,14.);bar(2.,3.,14.,5.5);line(5.,11.,11.,11.);line(8.,8.,8.,13.5);}
        }
    }
    pub fn window_button(&self,ui:&egui::Ui,id:&str,x:f32,y:f32,kind:Icon,tip:&str)->Response {
        let r=ui.interact(self.rect(x,y,9.,9.),Id::new(id),Sense::click());
        r.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,true,tip));
        let down=r.is_pointer_button_down_on();
        self.control_face(x,y,9.,9.,down,r.hovered(),false);
        let shift=if down{0.4}else{0.};
        self.icon(x+2.+shift,y+2.+shift,5.,5.,kind,self.theme.text);
        self.focus(&r,x,y,9.,9.);
        r.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(crate::i18n::t(tip))
    }
    pub fn hslider(&self,ui:&egui::Ui,id:&str,x:f32,y:f32,w:f32,value:&mut f32,min:f32,max:f32,color:Color32,tip:&str)->Response {
        let thumb=if id=="seek"{29.}else{14.};let r=ui.interact(self.rect(x,y,w,10.),Id::new(id),Sense::click_and_drag());
        if (r.dragged()||r.clicked()) && r.interact_pointer_pos().is_some(){let px=(r.interact_pointer_pos().unwrap().x-self.origin.x)/self.scale;*value=(min+(px-x-thumb/2.)/(w-thumb)*(max-min)).clamp(min,max);}
        if r.has_focus(){ui.input(|i|{let step=(max-min)/100.;if i.key_pressed(egui::Key::ArrowLeft){*value=(*value-step).max(min);}if i.key_pressed(egui::Key::ArrowRight){*value=(*value+step).min(max);}if i.key_pressed(egui::Key::Home){*value=min;}if i.key_pressed(egui::Key::End){*value=max;}});}
        r.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Slider,true,format!("{tip}: {value:.1}")));
        self.focus(&r,x,y,w,10.);
        self.bevel(x,y+2.,w,5.,true);self.fill(x+2.,y+3.,w-4.,2.,Color32::from_rgb(9,13,12));
        let fraction=(*value-min)/(max-min);
        self.fill(x+2.,y+3.,(w-4.)*fraction,2.,color);
        let sx=x+fraction*(w-thumb);
        self.metal(sx,y,thumb,10.,r.is_pointer_button_down_on());self.fill(sx+2.,y+2.,thumb-4.,6.,GOLD);
        for i in 0..3{self.line(sx+thumb/2.-3.+i as f32*3.,y+3.,sx+thumb/2.-3.+i as f32*3.,y+6.,Color32::from_rgb(83,80,59));}
        r.on_hover_text(crate::i18n::t(tip))
    }
    pub fn vslider(&self,ui:&egui::Ui,id:&str,x:f32,y:f32,value:&mut f32)->Response {
        let r=ui.interact(self.rect(x-3.,y,15.,55.),Id::new(id),Sense::click_and_drag());
        if r.double_clicked(){*value=0.;}
        if (r.dragged()||r.clicked()) && !r.double_clicked(){if let Some(pos)=r.interact_pointer_pos(){let py=(pos.y-self.origin.y)/self.scale;*value=(12.-(py-y-4.)/45.*24.).clamp(-12.,12.);}}
        if r.has_focus(){ui.input(|i|{if i.key_pressed(egui::Key::ArrowUp){*value=(*value+0.5).min(12.);}if i.key_pressed(egui::Key::ArrowDown){*value=(*value-0.5).max(-12.);}});}
        r.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Slider,true,format!("{id}: {value:+.1} dB")));
        self.focus(&r,x-3.,y,15.,55.);
        self.bevel(x,y+2.,8.,51.,true);
        self.line(x+4.,y+5.,x+4.,y+49.,self.theme.accent.gamma_multiply(0.5));
        self.line(x-1.,y+27.,x+9.,y+27.,self.theme.text.gamma_multiply(0.45));
        let sy=y+4.+(12.-*value)/24.*43.;
        self.bevel(x-2.,sy,12.,7.,false);self.fill(x,sy+2.,8.,3.,GOLD);self.line(x,sy+3.,x+7.,sy+3.,Color32::from_rgb(94,84,53));
        r.on_hover_text(format!("{value:+.1} dB · Double-click to reset"))
    }
    pub fn seven(&self,x:f32,y:f32,text:&str) {
        crate::text::paint(&self.p,self.pos(x,y-3.),egui::Align2::LEFT_TOP,text,egui::FontId::monospace(17.*self.scale),self.theme.accent);
    }
    pub fn triangle(&self,x:f32,y:f32,w:f32,h:f32,right:bool,color:Color32){
        let points=if right{vec![self.pos(x,y),self.pos(x,y+h),self.pos(x+w,y+h/2.)]}else{vec![self.pos(x+w,y),self.pos(x+w,y+h),self.pos(x,y+h/2.)]};
        self.p.add(egui::Shape::convex_polygon(points,self.color(color),Stroke::NONE));
    }
    pub fn transport(&self,ui:&egui::Ui,id:&str,x:f32,y:f32,kind:Icon,tip:&str)->Response {
        self.transport_button(ui,id,x,y,22.,18.,kind,false,tip)
    }
    pub fn compact_transport(&self,ui:&egui::Ui,id:&str,x:f32,y:f32,kind:Icon,tip:&str)->Response {
        self.transport_button(ui,id,x,y,15.,13.,kind,true,tip)
    }
    fn transport_button(&self,ui:&egui::Ui,id:&str,x:f32,y:f32,w:f32,h:f32,kind:Icon,compact:bool,tip:&str)->Response {
        let r=ui.interact(self.rect(x,y,w,h),Id::new(id),Sense::click());
        r.widget_info(||egui::WidgetInfo::labeled(egui::WidgetType::Button,true,tip));
        let down=r.is_pointer_button_down_on();
        if compact{self.control_face(x,y,w,h,down,r.hovered(),false);}else{
            self.metal(x,y,w,h,down);
            if r.hovered()&&!down{self.p.rect_filled(self.rect(x+1.,y+1.,w-2.,h-2.),0.,Color32::from_white_alpha(22));}
        }
        let size=if compact{7.}else{11.};
        let offset=if down{0.6}else{0.};
        let color=if compact{self.theme.text}else{self.theme.display};
        self.icon(x+(w-size)/2.+offset,y+(h-size)/2.+offset,size,size,kind,color);
        self.focus(&r,x,y,w,h);
        r.on_hover_cursor(egui::CursorIcon::PointingHand).on_hover_text(crate::i18n::t(tip))
    }
}
