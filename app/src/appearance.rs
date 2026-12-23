use eframe::egui::{self,Color32};
use std::cell::Cell;

// One active palette on the UI thread. Worker threads never change display settings.
thread_local! {static ACTIVE: Cell<usize> = const { Cell::new(0) };}
pub fn current()->&'static Palette { &PALETTES[ACTIVE.get()] }
pub struct Palette {
    pub id:&'static str, pub name:&'static str, pub light:bool,
    pub canvas:Color32,
    pub panel:Color32,
    pub panel_alt:Color32,
    pub surface:Color32,
    pub surface_hover:Color32,
    pub surface_active:Color32,
    pub border:Color32,
    pub border_soft:Color32,
    pub text:Color32,
    pub text_dim:Color32,
    pub muted:Color32,
    pub subtle:Color32,
    pub accent:Color32,
    pub accent_light:Color32,
    pub accent_dim:Color32,
    pub accent_text:Color32,
    pub green:Color32,
    pub amber:Color32,
    pub error:Color32,
    pub blue:Color32,
    pub purple:Color32,
    pub orange:Color32,
    pub teal_text:Color32,
    pub folder_open:Color32,
    pub folder_closed:Color32,
    pub code_text:Color32,
    pub code_key:Color32,
    pub code_typ:Color32,
    pub code_fun:Color32,
    pub code_num:Color32,
    pub code_str:Color32,
    pub code_com:Color32,
    pub code_pre:Color32,
}
const fn rgb(c:u32)->Color32{Color32::from_rgb((c>>16) as u8,(c>>8) as u8,c as u8)}
pub static PALETTES:[Palette;5]=[
    Palette{id:"ocean",name:"深海青 · 原版",light:false,
        canvas:rgb(0x0d1117), panel:rgb(0x0f141b), panel_alt:rgb(0x111720), surface:rgb(0x161d27),
        surface_hover:rgb(0x1d2734), surface_active:rgb(0x253142), border:rgb(0x222b38), border_soft:rgb(0x1a222d),
        text:rgb(0xe6edf3), text_dim:rgb(0xbac4cf), muted:rgb(0x8b98a6), subtle:rgb(0x79889b),
        accent:rgb(0x2dd4bf), accent_light:rgb(0x5eead4), accent_dim:rgb(0x14b8a6), accent_text:rgb(0x04211f),
        green:rgb(0x3fb950), amber:rgb(0xe3b341), error:rgb(0xf85149), blue:rgb(0x58a6ff),
        purple:rgb(0xbc8cff), orange:rgb(0xf0883e), teal_text:rgb(0x56d4dd), folder_open:rgb(0x3cc5b5),
        folder_closed:rgb(0x7d8da1), code_text:rgb(0xd4d4d4), code_key:rgb(0x569cd6), code_typ:rgb(0x4ec9b0),
        code_fun:rgb(0xdcdcaa), code_num:rgb(0xb5cea8), code_str:rgb(0xce9178), code_com:rgb(0x6a9955),
        code_pre:rgb(0xc586c0),
    },
    Palette{id:"sky",name:"晴空蓝 · 浅色",light:true,
        canvas:rgb(0xffffff), panel:rgb(0xf5f8fc), panel_alt:rgb(0xedf2fa), surface:rgb(0xe5edf8),
        surface_hover:rgb(0xd9e7fa), surface_active:rgb(0xc8dcf8), border:rgb(0xc1d0e4), border_soft:rgb(0xdce5f0),
        text:rgb(0x182c46), text_dim:rgb(0x304966), muted:rgb(0x506580), subtle:rgb(0x596c83),
        accent:rgb(0x155bbd), accent_light:rgb(0x114fa8), accent_dim:rgb(0x124894), accent_text:rgb(0xffffff),
        green:rgb(0x136633), amber:rgb(0x895000), error:rgb(0xba233c), blue:rgb(0x175bb0),
        purple:rgb(0x7041a8), orange:rgb(0x974617), teal_text:rgb(0x006872), folder_open:rgb(0x146bc1),
        folder_closed:rgb(0x566e8b), code_text:rgb(0x192f4d), code_key:rgb(0x7734a5), code_typ:rgb(0x006854),
        code_fun:rgb(0x124f9a), code_num:rgb(0x955000), code_str:rgb(0xa32e3e), code_com:rgb(0x516a54),
        code_pre:rgb(0x804280),
    },
    Palette{id:"paper",name:"暖纸棕 · 浅色",light:true,
        canvas:rgb(0xfffaf0), panel:rgb(0xf7f1e5), panel_alt:rgb(0xf0e9db), surface:rgb(0xebe2d0),
        surface_hover:rgb(0xe4d7c2), surface_active:rgb(0xd9c9af), border:rgb(0xcdbfa8), border_soft:rgb(0xe4dbca),
        text:rgb(0x332d24), text_dim:rgb(0x564b3d), muted:rgb(0x6f604c), subtle:rgb(0x73604e),
        accent:rgb(0x994522), accent_light:rgb(0x853619), accent_dim:rgb(0x783215), accent_text:rgb(0xfffaf0),
        green:rgb(0x39622e), amber:rgb(0x80500b), error:rgb(0xb42732), blue:rgb(0x245998),
        purple:rgb(0x773e92), orange:rgb(0x99461c), teal_text:rgb(0x006757), folder_open:rgb(0x9d4b27),
        folder_closed:rgb(0x806345), code_text:rgb(0x372d25), code_key:rgb(0x903527), code_typ:rgb(0x00665c),
        code_fun:rgb(0x254e88), code_num:rgb(0x81520f), code_str:rgb(0x784193), code_com:rgb(0x596a47),
        code_pre:rgb(0x733963),
    },
    Palette{id:"iris",name:"暮紫 · 深色",light:false,
        canvas:rgb(0x1d1b2c), panel:rgb(0x232135), panel_alt:rgb(0x28263d), surface:rgb(0x312f49),
        surface_hover:rgb(0x3c3858), surface_active:rgb(0x474066), border:rgb(0x524b70), border_soft:rgb(0x373451),
        text:rgb(0xeeebff), text_dim:rgb(0xd1cdea), muted:rgb(0xb5b0cf), subtle:rgb(0xa39ebe),
        accent:rgb(0xc5a5ff), accent_light:rgb(0xdac7ff), accent_dim:rgb(0xb595f5), accent_text:rgb(0x221638),
        green:rgb(0x92d9ac), amber:rgb(0xf8cb80), error:rgb(0xff879f), blue:rgb(0x87bcff),
        purple:rgb(0xd3a7ff), orange:rgb(0xf5a478), teal_text:rgb(0x81deda), folder_open:rgb(0xc0a6ff),
        folder_closed:rgb(0xa59bd0), code_text:rgb(0xe2dffd), code_key:rgb(0xcbabff), code_typ:rgb(0x87e3cf),
        code_fun:rgb(0x91baff), code_num:rgb(0xf9ba86), code_str:rgb(0xafe3a5), code_com:rgb(0xa19bbd),
        code_pre:rgb(0xf096b8),
    },
    Palette{id:"contrast",name:"黑金 · 高对比",light:false,
        canvas:rgb(0x000000), panel:rgb(0x080808), panel_alt:rgb(0x111111), surface:rgb(0x1c1c1c),
        surface_hover:rgb(0x2c2c2c), surface_active:rgb(0x424242), border:rgb(0x969696), border_soft:rgb(0x565656),
        text:rgb(0xffffff), text_dim:rgb(0xf3f3f3), muted:rgb(0xdcdcdc), subtle:rgb(0xc6c6c6),
        accent:rgb(0xffdb42), accent_light:rgb(0xffe989), accent_dim:rgb(0xf4c800), accent_text:rgb(0x080808),
        green:rgb(0x83ff99), amber:rgb(0xffdb69), error:rgb(0xff8888), blue:rgb(0x78caff),
        purple:rgb(0xe6acff), orange:rgb(0xffb067), teal_text:rgb(0x71f5ff), folder_open:rgb(0xffdb42),
        folder_closed:rgb(0xe5e5e5), code_text:rgb(0xffffff), code_key:rgb(0x86cdff), code_typ:rgb(0x64ffec),
        code_fun:rgb(0xffdf59), code_num:rgb(0xffb687), code_str:rgb(0xd1ffa0), code_com:rgb(0xc4ced9),
        code_pre:rgb(0xeca7ff),
    },
];
fn index(id:&str)->usize{PALETTES.iter().position(|p|p.id==id.trim()).unwrap_or(0)}
fn apply(ctx:&egui::Context,i:usize){
    ACTIVE.set(i);
    crate::theme::install_theme(ctx);
    ctx.request_repaint();
}
pub fn restore(ctx:&egui::Context){
    let id=crate::portable::base().ok().and_then(|base|std::fs::read_to_string(base.join(".appearance")).ok()).unwrap_or_default();
    apply(ctx,index(&id));
}
pub fn menu(ui:&mut egui::Ui){
    let rows=PALETTES.iter().map(|p|(p.name,[p.canvas,p.panel_alt,p.text,p.accent,p.code_key,p.code_str])).collect::<Vec<_>>();
    if let Some(i)=crate::style_picker::picker(ui,ACTIVE.get(),&rows){
        ui.close_menu();
        let ctx=ui.ctx().clone();
        ctx.data_mut(|d|d.insert_temp(egui::Id::new("theme_request"),i));
        ctx.request_repaint();
    }
}
pub fn poll(ctx:&egui::Context)->Option<String>{
    let i=ctx.data_mut(|d|d.remove_temp::<usize>(egui::Id::new("theme_request")))?;
    apply(ctx,i);
    let p=current();
    #[cfg(not(test))]
    if let Err(e)=crate::portable::base().and_then(|dir|std::fs::write(dir.join(".appearance"),p.id).map_err(|e|e.to_string())){
        return Some(format!("已切换为{}，但无法保存偏好。{}",p.name,e))
    }
    Some(format!("外观主题 · {}",p.name))
}

#[cfg(test)]
mod tests {
    use super::*;
    fn contrast(a:Color32,b:Color32)->f32{
        let linear=|v:u8|{let c=v as f32/255.;if c<=0.04045{c/12.92}else{((c+0.055)/1.055).powf(2.4)}};
        let lum=|c:Color32|0.2126*linear(c.r())+0.7152*linear(c.g())+0.0722*linear(c.b())+0.05;
        let x=lum(a);let y=lum(b);x.max(y)/x.min(y)
    }
    #[test]
    fn switch_and_check_palettes(){
        let ctx=egui::Context::default();
        assert_eq!(index("bad-id"),0);
        for (i,p) in PALETTES.iter().enumerate(){
            assert_eq!(index(p.id),i);
            ctx.data_mut(|d|d.insert_temp(egui::Id::new("theme_request"),i));
            assert!(poll(&ctx).unwrap().contains(p.name));
            assert_eq!(ctx.style().visuals.dark_mode,!p.light);
            assert_eq!(ctx.style().visuals.panel_fill,p.panel);
            assert!(contrast(p.text,p.panel)>7.0 && contrast(p.accent_text,p.accent)>4.5,"{}",p.id);
            for c in [p.code_text,p.code_typ,p.code_key,p.code_fun,p.code_num,p.code_str,p.code_com,p.code_pre]{
                assert!(contrast(c,p.canvas)>=4.5,"{} {:?}",p.id,c);
            }
            let job=crate::highlight::layout("int main(void) { return 42; } // hello",&egui::FontId::monospace(15.));
            assert!(job.sections.iter().any(|x|x.format.color==p.code_com));
        }
        apply(&ctx,0);
    }
}

#[cfg(test)]
#[test]
fn click_each_theme(){
    let ctx=egui::Context::default();
    apply(&ctx,0);
    let frame=|events:Vec<egui::Event>|ctx.run(egui::RawInput{events, screen_rect:Some(egui::Rect::from_min_size(egui::Pos2::ZERO,egui::vec2(800.,600.))),..Default::default()},|ctx|{
        poll(ctx);
        egui::CentralPanel::default().show(ctx,|ui|{menu(ui);});
    });
    for i in [1,2,3,4,0]{
        for _ in 0..4{frame(vec![]);}
        let out=frame(vec![]);
        let pos=out.shapes.iter().find_map(|sh| if let egui::Shape::Text(t)=&sh.shape{
            if t.galley.text()==PALETTES[i].name{Some(t.pos+t.galley.size()/2.)}else{None}
        }else{None}).unwrap();
        frame(vec![egui::Event::PointerMoved(pos)]);
        for pressed in [true,false]{
            frame(vec![egui::Event::PointerButton{pos,button:egui::PointerButton::Primary,pressed,modifiers:Default::default()}]);
        }
        frame(vec![]);
        assert_eq!(current().id,PALETTES[i].id);
    }
}
