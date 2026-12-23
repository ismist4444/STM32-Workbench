pub const NAMES: [&str; 128] = [
    "VBAT", "PC13", "PC14", "PC15", "OSC_IN", "OSC_OUT", "NRST", "VSSA",
    "VDDA", "PA0", "PA1", "PA2", "PA3", "PA4", "PA5", "PA6",
    "PA7", "PB0", "PB1", "PB2", "PB10", "PB11", "VSS", "VDD",
    "PB12", "PB13", "PB14", "PB15", "PA8", "PA9", "PA10", "PA11",
    "PA12", "PA13", "VSS", "VDD", "PA14", "PA15", "PB3", "PB4",
    "PB5", "PB6", "PB7", "BOOT0", "PB8", "PB9", "VSS", "VDD",
    "PC0", "PC1", "PC2", "PC3", "PC4", "PC5", "PC6", "PC7",
    "PC8", "PC9", "PC10", "PC11", "PC12", "PD0", "PD1", "PD2",
    "PD3", "PD4", "PD5", "PD6", "PD7", "PD8", "PD9", "PD10",
    "PD11", "PD12", "PD13", "PD14", "PD15", "PE0", "PE1", "PE2",
    "PE3", "PE4", "PE5", "PE6", "PE7", "PE8", "PE9", "PE10",
    "PE11", "PE12", "PE13", "PE14", "PE15", "PF0", "PF1", "PF2",
    "PF3", "PF4", "PF5", "PF6", "PF7", "PF8", "PF9", "PF10",
    "PF11", "PF12", "PF13", "PF14", "PF15", "PG0", "PG1", "PG2",
    "PG3", "PG4", "PG5", "PG6", "PG7", "PG8", "PG9", "PG10",
    "PG11", "PG12", "PG13", "PG14", "PG15", "VREF-", "VREF+", "NC",
];

pub const MODES: [&str; 10] = [
    "默认",
    "浮空输入",
    "上拉输入",
    "下拉输入",
    "推挽输出低",
    "推挽输出高",
    "开漏输出低",
    "开漏输出高",
    "模拟输入",
    "USART1（仅 PA9 TX / PA10 RX）",
];

#[derive(Clone, Copy, PartialEq, Eq)]
enum Port {
    A,
    B,
    C,D,E,F,G,
}

fn pin_info(i: usize) -> Option<(Port, u8)> {
    let name = *NAMES.get(i)?;
    let bytes = name.as_bytes();
    if bytes.len() < 3 || bytes[0] != b'P' {
        return None;
    }
    let port = match bytes[1] {
        b'A' => Port::A,
        b'B' => Port::B,
        b'C' => Port::C,b'D'=>Port::D,b'E'=>Port::E,b'F'=>Port::F,b'G'=>Port::G,
        _ => return None,
    };
    let pin = name[2..].parse::<u8>().ok()?;
    if pin < 16 {
        Some((port, pin))
    } else {
        None
    }
}

pub fn locked(i: usize) -> bool {
    match pin_info(i) {
        Some((Port::A, pin)) => pin > 12,
        Some((Port::B, pin)) => !(pin == 0 || pin == 1 || pin >= 5),
        Some((Port::C, 0..=13)) | Some((Port::D|Port::E|Port::F|Port::G,_)) => false,
        _ => true,
    }
}

#[derive(Clone,Copy,Debug,Eq,PartialEq)]
pub struct Options {pub baud:u32,pub hz:u32,pub duty:u32}
impl Default for Options{fn default()->Self{Self{baud:115200,hz:1000,duty:50}}}
impl Options{
    pub fn validate(self)->Result<(),String>{
        if !(1200..=460800).contains(&self.baud)||!(1..=20000).contains(&self.hz)||self.duty>100{return Err("波特率、频率或占空比超出范围".into())}
        Ok(())
    }
}
pub fn label(i:usize,n:u8)->String{
    if n==9{return "USART1 · 仅引脚复用".into()}
    if n<10{return MODES[n as usize].into()}
    crate::peripheral::role(i,n).unwrap_or_else(||"无效引脚".into())
}
pub fn mode_allowed_for_pin(i: usize, mode: u8) -> bool {
    if i >= NAMES.len() || mode>28 {
        return false;
    }
    if locked(i) {
        return mode == 0;
    }
    if mode>=10{return crate::peripheral::role(i,mode).is_some()}
    let (port, pin) = match pin_info(i) {
        Some(v) => v,
        None => return mode == 0,
    };
    if mode == 5 && port == Port::C && pin == 13 {
        return false;
    }
    if mode == 9 && !(port == Port::A && (pin == 9 || pin == 10)) {
        return false;
    }
    true
}

pub fn validate(m: &[u8]) -> Result<(), String> {
    for (i, &mode) in m.iter().enumerate() {
        if mode>28 {
            return Err(format!(
                "第 {} 脚 {}：模式 {} 无效，允许范围为 0~28。",
                i + 1,
                NAMES[i],
                mode
            ));
        }

        if locked(i) {
            if mode != 0 {
                return Err(format!(
                    "第 {} 脚 {}：保留引脚不可配置，必须保持默认模式 0。",
                    i + 1,
                    NAMES[i]
                ));
            }
            continue;
        }

        if mode>=10 && !mode_allowed_for_pin(i,mode){return Err(format!("{} 不支持该外设",NAMES[i]))}
        let (port, pin) = pin_info(i).ok_or_else(|| {
            format!("第 {} 脚 {}：无法识别的 GPIO 引脚。", i + 1, NAMES[i])
        })?;

        if mode == 5 && port == Port::C && pin == 13 {
            return Err("PC13：禁止推挽输出高，PC13 位于备份域，不能作为高电平拉电流源。"
                .to_owned());
        }

        if mode == 9 && !(port == Port::A && (pin == 9 || pin == 10)) {
            return Err(format!(
                "第 {} 脚 {}：USART1 模式仅允许用于 PA9（TX）或 PA10（RX）。",
                i + 1,
                NAMES[i]
            ));
        }
    }

    crate::peripheral::validate(m)
}

#[derive(Clone, Copy, Default)]
struct PortCfg {
    used: bool,
    crl_mask: u32,
    crl_val: u32,
    crh_mask: u32,
    crh_val: u32,
    bsrr_set: u32,
    bsrr_reset: u32,
}

fn nibble_exprs(mask: u32, val: u32) -> (String, String) {
    let mut masks = Vec::new();
    let mut vals = Vec::new();
    let mut shift = 0u32;
    while shift < 32 {
        let nibble_mask = 0x0Fu32 << shift;
        if mask & nibble_mask != 0 {
            masks.push(format!("(0x0FU << {}U)", shift));
            vals.push(format!(
                "(0x{:X}U << {}U)",
                (val >> shift) & 0xF,
                shift
            ));
        }
        shift += 4;
    }
    (masks.join(" | "), vals.join(" | "))
}

pub fn generate(m: &[u8],opt:Options) -> Result<String, String> {
    validate(m)?;
    opt.validate()?;

    let mut cfgs = [PortCfg::default(); 7];

    for (i, &mode) in m.iter().enumerate() {
        if mode == 0 {
            continue;
        }

        let (port, pin) = pin_info(i).ok_or_else(|| {
            format!("第 {} 脚 {}：无法生成配置。", i + 1, NAMES[i])
        })?;
        let slot = match port {
            Port::A => 0,
            Port::B => 1,
            Port::C => 2,Port::D=>3,Port::E=>4,Port::F=>5,Port::G=>6,
        };

        let nibble: u32 = match mode {
            1 => 0x4,
            2 => 0x8,
            3 => 0x8,
            4 => 0x2,
            5 => 0x2,
            6 => 0x6,
            7 => 0x6,
            8 => 0x0,
            9 => {
                if pin == 9 {
                    0xA
                } else {
                    0x4
                }
            }
            10..=28=>crate::peripheral::nibble(i,mode),
            _ => return Err(format!("第 {} 脚 {}：模式无效。", i + 1, NAMES[i])),
        };

        let preload: Option<bool> = match mode {
            2 => Some(true),
            3 => Some(false),
            4 => Some(false),
            5 => Some(true),
            6 => Some(false),
            7 => Some(true),
            9 if pin == 9 => Some(true),
            18|25=>Some(true),
            _ => None,
        };

        let cfg = &mut cfgs[slot];
        cfg.used = true;

        if let Some(high) = preload {
            if high {
                cfg.bsrr_set |= 1u32 << pin;
            } else {
                cfg.bsrr_reset |= 1u32 << pin;
            }
        }

        let nibble = nibble & 0xF;
        if pin < 8 {
            let shift = (pin as u32) * 4;
            let mask = 0x0Fu32 << shift;
            cfg.crl_mask |= mask;
            cfg.crl_val = (cfg.crl_val & !mask) | (nibble << shift);
        } else {
            let shift = ((pin - 8) as u32) * 4;
            let mask = 0x0Fu32 << shift;
            cfg.crh_mask |= mask;
            cfg.crh_val = (cfg.crh_val & !mask) | (nibble << shift);
        }
    }

    let letters = ["A", "B", "C","D","E","F","G"];
    let mut clock_bits: Vec<&str> = Vec::new();
    for (idx, cfg) in cfgs.iter().enumerate() {
        if cfg.used {
            clock_bits.push(match idx {
                0 => "RCC_APB2ENR_IOPAEN",
                1 => "RCC_APB2ENR_IOPBEN",
                2 => "RCC_APB2ENR_IOPCEN",3=>"RCC_APB2ENR_IOPDEN",4=>"RCC_APB2ENR_IOPEEN",5=>"RCC_APB2ENR_IOPFEN",_=>"RCC_APB2ENR_IOPGEN",
            });
        }
    }

    let mut out = String::new();
    out.push_str("#include \"stm32f1xx.h\"\n\n");
    out.push_str("void wb_gpio_init(void)\n{\n");

    if clock_bits.is_empty() {
        out.push_str("    /* 所有可选引脚均为默认模式，保持复位状态，不修改 GPIO。 */\n");
        out.push_str("}\n");
        return Ok(out);
    }

    let mask_expr = clock_bits.join(" | ");
    out.push_str(&format!("    RCC->APB2ENR |= ({});\n", mask_expr));
    out.push_str(&format!(
        "    if ((RCC->APB2ENR & ({})) != ({}))\n",
        mask_expr, mask_expr
    ));
    out.push_str("    {\n");
    out.push_str("        /* APB2 时钟使能回读失败，停止配置。 */\n");
    out.push_str("        return;\n");
    out.push_str("    }\n");

    for (idx, cfg) in cfgs.iter().enumerate() {
        let bsrr = cfg.bsrr_set | (cfg.bsrr_reset << 16);
        if bsrr != 0 {
            out.push_str(&format!(
                "    /* GPIO{} 电平预置：先写 BSRR，再切换模式。 */\n",
                letters[idx]
            ));
            out.push_str(&format!(
                "    GPIO{}->BSRR = 0x{:08X}U;\n",
                letters[idx], bsrr
            ));
        }
    }

    for (idx, cfg) in cfgs.iter().enumerate() {
        let letter = letters[idx];

        if cfg.crl_mask != 0 {
            let (mask_expr, val_expr) = nibble_exprs(cfg.crl_mask, cfg.crl_val);
            out.push_str("    {\n");
            out.push_str(&format!("        uint32_t crl = GPIO{}->CRL;\n", letter));
            out.push_str(&format!(
                "        crl = (crl & ~({})) | ({});\n",
                mask_expr, val_expr
            ));
            out.push_str(&format!("        GPIO{}->CRL = crl;\n", letter));
            out.push_str("    }\n");
        }

        if cfg.crh_mask != 0 {
            let (mask_expr, val_expr) = nibble_exprs(cfg.crh_mask, cfg.crh_val);
            out.push_str("    {\n");
            out.push_str(&format!("        uint32_t crh = GPIO{}->CRH;\n", letter));
            out.push_str(&format!(
                "        crh = (crh & ~({})) | ({});\n",
                mask_expr, val_expr
            ));
            out.push_str(&format!("        GPIO{}->CRH = crh;\n", letter));
            out.push_str("    }\n");
        }
    }

    if m.iter().any(|&n|n>=10){
        out.push_str("\n    /* 外设初始化，假定 PCLK1、PCLK2 和定时器时钟均为 8 MHz */\n");
        for line in crate::peripheral::generate(m,opt.baud,opt.hz,opt.duty)?.lines(){
            out.push_str("    ");out.push_str(line);out.push('\n');
        }
    }
    out.push_str("}\n");
    Ok(out)
}

#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reserved_and_mux(){
        for i in 0..48 {for n in 0..=10{
            let mut m=[0;48];m[i]=n;
            assert_eq!(mode_allowed_for_pin(i,n),validate(&m).is_ok());
        }}
        assert!(locked(33)&&locked(36)&&locked(43));
        assert!(!mode_allowed_for_pin(1,5));
        assert!(!mode_allowed_for_pin(9,9));
    }
    #[test]
    fn generated_levels(){
        let mut m=[0;48];m[9]=5;m[10]=4;m[29]=9;m[30]=9;
        let c=generate(&m,Default::default()).unwrap();
        assert!(c.contains("GPIOA->BSRR = 0x00020201U"));
        assert!(c.find("GPIOA->BSRR").unwrap()<c.find("GPIOA->CRL").unwrap());
        assert!(c.contains("0xAU << 4U") && c.contains("0x4U << 8U"));
        assert!(!c.contains("GPIOB->") && !c.contains("USART1EN"));
    }
}

pub fn bus(n:u8)->&'static [&'static str]{
    match n{
        14=>&["PA9","PA10"],15=>&["PA2","PA3"],16=>&["PB10","PB11"],
        17=>&["PA5","PA6","PA7"],18=>&["PB6","PB7"],
        22=>&["PC10","PC11"],23=>&["PC12","PD2"],
        24=>&["PB13","PB14","PB15"],25=>&["PB10","PB11"],_=>&[]
    }
}
pub fn supported(package:u32,n:u8)->bool{
    !matches!(n,20..=23|26|28)||matches!(package,64|144)
}
pub fn groups(package:u32)->Vec<(String,u8,Vec<usize>)>{
    let mut items=Vec::new();
    let names=physical(package);
    for mode in [14,15,16,22,23,17,24,18,25,26,19,11,12,13,20,21,10,27,28]{
        if !supported(package,mode){continue}
        let group=bus(mode);
        if !group.is_empty(){
            if group.iter().all(|name|names.contains(name)){
                let ids:Vec<_>=group.iter().map(|name|logical(name)).collect();
                let title=label(ids[0],mode).split('_').next().unwrap().to_string();
                items.push((title,mode,ids));
            }
        }else{
            let mut rows:Vec<_>=names.iter().map(|name|logical(name)).filter(|&i|mode_allowed_for_pin(i,mode))
                .map(|i|(label(i,mode),mode,vec![i])).collect();
            rows.sort_by_key(|(s,_,_)|s.rsplit_once("_IN").and_then(|(_,v)|v.parse::<u8>().ok()).unwrap_or_else(||*s.as_bytes().last().unwrap()));
            items.extend(rows);
        }
    }
    items
}
pub fn assign(m:&mut [u8],n:u8,group:&[usize])->Result<(),String>{
    for &i in group{
        if i>=m.len() || !mode_allowed_for_pin(i,n){return Err("引脚不支持所选外设".into())}
        if m[i]!=0 && m[i]!=n{return Err(format!("{} 已分配给 {}，请先释放",NAMES[i],label(i,m[i])))}
    }
    if matches!(n,10|27|28) && m.iter().enumerate().any(|(i,&v)| v==n && !group.contains(&i)){return Err("该 ADC 仅支持单通道，请先释放原通道".into())}
    for &i in group{m[i]=n;}
    Ok(())
}

#[cfg(test)]
mod verify_peripherals {
 use super::*;
 #[test]
 fn pwm_uart_adc(){
    let mut m=[0;48];m[9]=10;m[15]=12;m[29]=14;m[30]=14;
    let s=generate(&m,Options{baud:9600,hz:500,duty:35}).unwrap();
    for v in ["TIM3->ARR = 15999u","TIM3->CCR1 = 5600u","USART1->BRR = 833u","ADC1->SQR3 = 0u"]{assert!(s.contains(v),"{v}");}
    for (hz,duty) in [(1,100),(20000,0),(125,50)]{
        let s=generate(&m,Options{baud:115200,hz,duty}).unwrap();
        let reg=|n:&str| s.split(&format!("TIM3->{n} = ")).nth(1).unwrap().split('u').next().unwrap().parse::<u32>().unwrap();
        assert!(reg("PSC")<=65535 && reg("ARR")<=65535 && reg("CCR1")<=65535);
        assert!((8_000_000./((reg("PSC")+1)*(reg("ARR")+1)) as f64-hz as f64).abs()<0.1);
        assert_eq!(reg("CCR1"),((reg("ARR")+1)*duty+50)/100);
    }
    m[10]=10;
    assert!(validate(&m).is_err());
 }
 #[test]
 fn all_alternate_functions(){
    let mut counts=[0;9];
    for i in 0..48{for n in 10..=18{
        if mode_allowed_for_pin(i,n){counts[(n-10) as usize]+=1;assert!(!locked(i));}
    }}
    assert_eq!(counts,[10,4,4,4,2,2,2,3,2]);
    let mut m=[0;48];m[41]=18;
    assert!(validate(&m).is_err());
    m[42]=18;assert!(validate(&m).is_ok());
 }
}

// ST DS5792 Rev 13, Table 5. Physical order, pin 1 first.
const L64:[&str;64]=[
    "VBAT", "PC13", "PC14", "PC15", "OSC_IN", "OSC_OUT", "NRST", "PC0",
    "PC1", "PC2", "PC3", "VSSA", "VDDA", "PA0", "PA1", "PA2",
    "PA3", "VSS", "VDD", "PA4", "PA5", "PA6", "PA7", "PC4",
    "PC5", "PB0", "PB1", "PB2", "PB10", "PB11", "VSS", "VDD",
    "PB12", "PB13", "PB14", "PB15", "PC6", "PC7", "PC8", "PC9",
    "PA8", "PA9", "PA10", "PA11", "PA12", "PA13", "VSS", "VDD",
    "PA14", "PA15", "PC10", "PC11", "PC12", "PD2", "PB3", "PB4",
    "PB5", "PB6", "PB7", "BOOT0", "PB8", "PB9", "VSS", "VDD",
];
const L144:[&str;144]=[
    "PE2", "PE3", "PE4", "PE5", "PE6", "VBAT", "PC13", "PC14",
    "PC15", "PF0", "PF1", "PF2", "PF3", "PF4", "PF5", "VSS",
    "VDD", "PF6", "PF7", "PF8", "PF9", "PF10", "OSC_IN", "OSC_OUT",
    "NRST", "PC0", "PC1", "PC2", "PC3", "VSSA", "VREF-", "VREF+",
    "VDDA", "PA0", "PA1", "PA2", "PA3", "VSS", "VDD", "PA4",
    "PA5", "PA6", "PA7", "PC4", "PC5", "PB0", "PB1", "PB2",
    "PF11", "PF12", "VSS", "VDD", "PF13", "PF14", "PF15", "PG0",
    "PG1", "PE7", "PE8", "PE9", "VSS", "VDD", "PE10", "PE11",
    "PE12", "PE13", "PE14", "PE15", "PB10", "PB11", "VSS", "VDD",
    "PB12", "PB13", "PB14", "PB15", "PD8", "PD9", "PD10", "PD11",
    "PD12", "PD13", "VSS", "VDD", "PD14", "PD15", "PG2", "PG3",
    "PG4", "PG5", "PG6", "PG7", "PG8", "VSS", "VDD", "PC6",
    "PC7", "PC8", "PC9", "PA8", "PA9", "PA10", "PA11", "PA12",
    "PA13", "NC", "VSS", "VDD", "PA14", "PA15", "PC10", "PC11",
    "PC12", "PD0", "PD1", "PD2", "PD3", "PD4", "PD5", "VSS",
    "VDD", "PD6", "PD7", "PG9", "PG10", "PG11", "PG12", "PG13",
    "PG14", "VSS", "VDD", "PG15", "PB3", "PB4", "PB5", "PB6",
    "PB7", "BOOT0", "PB8", "PB9", "PE0", "PE1", "VSS", "VDD",
];

pub fn physical(package:u32)->&'static [&'static str]{
    match package{48=>&NAMES[..48],64=>&L64,144=>&L144,_=>&[]}
}
pub fn logical(name:&str)->usize{NAMES.iter().position(|n|*n==name).expect("pin catalog")}
pub fn missing(m:&[u8],package:u32)->Vec<usize>{
    let names=physical(package);
    (0..m.len()).filter(|&i|m[i]!=0&&(!names.contains(&NAMES[i])||!supported(package,m[i]))).collect()
}
pub fn decode(s:&str,package:u32)->Result<[u8;128],String>{
    let names=physical(package);
    if !s.is_ascii()||s.len()!=names.len()||names.is_empty(){return Err("引脚配置长度与封装不匹配".into())}
    let mut m=[0;128];
    for (name,c) in names.iter().zip(s.chars()){
        let i=logical(name);
        let n=c.to_digit(29).ok_or("无效引脚模式")? as u8;
        if !supported(package,n){return Err("当前型号不支持该外设".into())}
        if n!=0 && locked(i){return Err(format!("{} 是保留引脚",name))}
        m[i]=n;
    }
    validate(&m)?;
    Ok(m)
}
pub fn encode(m:&[u8],package:u32)->String{
    physical(package).iter().map(|name|char::from_digit(m[logical(name)] as u32,29).unwrap()).collect()
}

#[test]
fn package_roundtrip(){
    for (pkg,tx,rx) in [(48,30,31),(64,42,43),(144,101,102)]{
        let names=physical(pkg);
        assert_eq!(names.len(),pkg as usize);
        assert_eq!(names[tx-1],"PA9");assert_eq!(names[rx-1],"PA10");
        let mut m=[0;128];
        for &name in names{
            let i=logical(name);
            if !locked(i){assert_eq!(m[i],0);m[i]=2;}
        }
        let encoded=encode(&m,pkg);
        assert_eq!(decode(&encoded,pkg).unwrap(),m);
        assert!(missing(&m,pkg).is_empty());
        assert!(decode(&encoded,if pkg==48{64}else{48}).is_err());
    }
    assert_eq!(physical(144)[105],"NC");
    assert_eq!(physical(64)[53],"PD2");
    let mut m=[0;128];
    assign(&mut m,14,&[29,30]).unwrap();
    m[logical("PG15")]=4;
    assert_eq!(missing(&m,64),vec![logical("PG15")]);
    assert!(missing(&m,144).is_empty());
    for pin in 0..6{
        let mut m=[0;128];let i=logical(&format!("PC{pin}"));
        assign(&mut m,10,&[i]).unwrap();
        assert!(assign(&mut m,10,&[9]).is_err());
        let c=generate(&m,Default::default()).unwrap();
        assert!(c.contains(&format!("ADC1->SMPR1 = 5u << {}u",pin*3)));
        assert!(c.contains(&format!("ADC1->SQR3 = {}u",pin+10)));
    }
}
