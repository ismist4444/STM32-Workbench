use std::fmt::Write as _;

fn pin_name(i: usize) -> Option<&'static str> {
    crate::pins::NAMES.get(i).copied()
}

fn find_pin(name: &str) -> Option<usize> {
    crate::pins::NAMES.iter().position(|n| *n == name)
}

fn pin_mode(m: &[u8], name: &str) -> Option<u8> {
    let i = find_pin(name)?;
    m.get(i).copied()
}

fn pin_loc(name: &str) -> Option<(u8, u8)> {
    let b = name.as_bytes();
    if b.len() < 3 || b[0] != b'P' {
        return None;
    }
    let port = b[1];
    if port != b'A' && port != b'B' && port != b'C' {
        return None;
    }
    let mut val: u16 = 0;
    for &c in &b[2..] {
        if !(b'0'..=b'9').contains(&c) {
            return None;
        }
        val = val * 10 + (c - b'0') as u16;
        if val > 15 {
            return None;
        }
    }
    Some((port, val as u8))
}

pub fn role(i: usize, n: u8) -> Option<String> {
    let name=pin_name(i)?;
    if n==27{return role(i,10).map(|v|v.replace("ADC1","ADC2"))}
    if n>=19{
        let id=name.get(2..)?.parse::<u8>().ok()?;
        let key=match (n,name){
            (19,"PA8"|"PA9"|"PA10"|"PA11")=>format!("TIM1_CH{}",id-7),
            (20,"PA0"|"PA1"|"PA2"|"PA3")=>format!("TIM5_CH{}",id+1),
            (21,"PC6"|"PC7"|"PC8"|"PC9")=>format!("TIM8_CH{}",id-5),
            (22,"PC10")=>"UART4_TX".into(),(22,"PC11")=>"UART4_RX".into(),
            (23,"PC12")=>"UART5_TX".into(),(23,"PD2")=>"UART5_RX".into(),
            (24,"PB13")=>"SPI2_SCK".into(),(24,"PB14")=>"SPI2_MISO".into(),(24,"PB15")=>"SPI2_MOSI".into(),
            (25,"PB10")=>"I2C2_SCL".into(),(25,"PB11")=>"I2C2_SDA".into(),
            (26,"PA4"|"PA5")=>format!("DAC_OUT{}",id-3),
            (28,"PA0"|"PA1"|"PA2"|"PA3")=>format!("ADC3_IN{id}"),
            (28,"PC0"|"PC1"|"PC2"|"PC3")=>format!("ADC3_IN{}",id+10),
            (28,"PF6"|"PF7"|"PF8"|"PF9"|"PF10")=>format!("ADC3_IN{}",id-2),
            _=>return None
        };
        return Some(key)
    }
    let (port, pin) = pin_loc(name)?;
    let out = match port {
        b'A' => match (n, pin) {
            (10, 0..=7) => format!("ADC1_IN{}", pin),
            (11, 0..=3) => format!("TIM2_CH{}", pin + 1),
            (12, 6) => "TIM3_CH1".to_string(),
            (12, 7) => "TIM3_CH2".to_string(),
            (14, 9) => "USART1_TX".to_string(),
            (14, 10) => "USART1_RX".to_string(),
            (15, 2) => "USART2_TX".to_string(),
            (15, 3) => "USART2_RX".to_string(),
            (17, 5) => "SPI1_SCK".to_string(),
            (17, 6) => "SPI1_MISO".to_string(),
            (17, 7) => "SPI1_MOSI".to_string(),
            _ => return None,
        },
        b'C' if n==10 && pin<=5 =>format!("ADC1_IN{}",10+pin),
        b'B' => match (n, pin) {
            (10, 0) => "ADC1_IN8".to_string(),
            (10, 1) => "ADC1_IN9".to_string(),
            (12, 0) => "TIM3_CH3".to_string(),
            (12, 1) => "TIM3_CH4".to_string(),
            (13, 6) => "TIM4_CH1".to_string(),
            (13, 7) => "TIM4_CH2".to_string(),
            (13, 8) => "TIM4_CH3".to_string(),
            (13, 9) => "TIM4_CH4".to_string(),
            (16, 10) => "USART3_TX".to_string(),
            (16, 11) => "USART3_RX".to_string(),
            (18, 6) => "I2C1_SCL".to_string(),
            (18, 7) => "I2C1_SDA".to_string(),
            _ => return None,
        },
        _ => return None,
    };
    Some(out)
}

pub fn nibble(i: usize, n: u8) -> u32 {
    if matches!(n,10|26..=28) {
        return 0;
    }
    if matches!(n,18|25) {
        return 0xF;
    }
    if let Some(r) = role(i, n) {
        if r.ends_with("_RX") || r.ends_with("_MISO") {
            return 4;
        }
        return 0xB;
    }
    match n {
        11..=17 => 0xB,
        _ => 4,
    }
}

pub fn validate(m: &[u8]) -> Result<(), String> {
    for i in 0..m.len() {
        let n = m[i];
        if n > 28 {
            return Err(format!(
                "pin {}: unsupported mode id {}",
                pin_name(i).unwrap_or("?"),
                n
            ));
        }
        if n >= 10 && role(i, n).is_none() {
            return Err(format!(
                "pin {}: mode {} is not available on default-unmapped STM32F103",
                pin_name(i).unwrap_or("?"),
                n
            ));
        }
    }

    for (n,k) in [(10,1),(27,2),(28,3)]{
        if m.iter().filter(|&&v|v==n).count()>1{return Err(format!("ADC{k} 一次仅支持一个通道"))}
    }
    for n in [17,18,24,25]{
        if m.contains(&n){
            for name in crate::pins::bus(n){
                if pin_mode(m,name)!=Some(n){return Err(format!("总线缺少 {name}"))}
            }
        }
    }
    Ok(())
}

fn channels_for(m: &[u8], mode: u8) -> [bool; 4] {
    let mut ch = [false; 4];
    for i in 0..m.len() {
        if m[i] == mode {
            if let Some(r) = role(i, mode) {
                if let Some(&c) = r.as_bytes().last() {
                    if (b'1'..=b'4').contains(&c) {
                        ch[(c - b'1') as usize] = true;
                    }
                }
            }
        }
    }
    ch
}

fn usart_flags(m: &[u8], mode: u8) -> (bool, bool) {
    let mut te = false;
    let mut re = false;
    for i in 0..m.len() {
        if m[i] == mode {
            if let Some(r) = role(i, mode) {
                if r.ends_with("_TX") {
                    te = true;
                }
                if r.ends_with("_RX") {
                    re = true;
                }
            }
        }
    }
    (te, re)
}

fn adc_channel(m: &[u8],mode:u8) -> Option<u32> {
    for i in 0..m.len() {
        if m[i] == mode {
            if let Some(r) = role(i, mode) {
                if let Some(s) = r.split_once("_IN").map(|v|v.1) {
                    if let Ok(ch) = s.parse::<u32>() {
                        return Some(ch);
                    }
                }
            }
        }
    }
    None
}

pub fn generate(
    m: &[u8],
    baud: u32,
    hz: u32,
    duty: u32,
) -> Result<String, String> {
    validate(m)?;

    let adc_used = m.iter().any(|&x| x == 10);
    let tim2_used = m.iter().any(|&x| x == 11);
    let tim3_used = m.iter().any(|&x| x == 12);
    let tim4_used = m.iter().any(|&x| x == 13);
    let usart1_used = m.iter().any(|&x| x == 14);
    let usart2_used = m.iter().any(|&x| x == 15);
    let usart3_used = m.iter().any(|&x| x == 16);
    let spi1_used = m.iter().any(|&x| x == 17);
    let i2c1_used = m.iter().any(|&x| x == 18);

    let any_tim = tim2_used || tim3_used || tim4_used || m.iter().any(|v|matches!(v,19..=21));
    let any_usart = usart1_used || usart2_used || usart3_used || m.contains(&22) || m.contains(&23);

    if any_tim {
        if hz == 0 || hz > 20_000 {
            return Err(format!("PWM frequency {} Hz is outside 1..=20000", hz));
        }
        if duty > 100 {
            return Err(format!("PWM duty {}% is outside 0..=100", duty));
        }
    }

    if any_usart {
        if baud < 1_200 || baud > 460_800 {
            return Err(format!("USART baud {} is outside 1200..=460800", baud));
        }
    }

    let mut psc = 0u32;
    let mut arr = 0u32;
    let mut ccr = 0u32;

    if any_tim {
        let timer_clk = 8_000_000u64;
        let hz64 = hz as u64;
        let total = (timer_clk + hz64 / 2) / hz64;
        let max_arr_div = 65_535u64;
        let psc_div = ((total + max_arr_div - 1) / max_arr_div).max(1);
        psc = (psc_div - 1) as u32;
        let arr_div = ((total + psc_div / 2) / psc_div).clamp(1, max_arr_div);
        arr = (arr_div - 1) as u32;
        ccr = ((duty as u64 * arr_div + 50) / 100).min(65_535) as u32;
    }

    let mut brr = 0u32;
    if any_usart {
        brr = ((8_000_000u64 + (baud as u64) / 2) / (baud as u64)) as u32;
    }

    let mut out = String::new();

    let mut apb2 = Vec::<&str>::new();
    if adc_used {
        apb2.push("RCC_APB2ENR_ADC1EN");
    }
    if spi1_used {
        apb2.push("RCC_APB2ENR_SPI1EN");
    }
    if usart1_used {
        apb2.push("RCC_APB2ENR_USART1EN");
    }
    for (n,bit) in [(19,"RCC_APB2ENR_TIM1EN"),(21,"RCC_APB2ENR_TIM8EN"),(27,"RCC_APB2ENR_ADC2EN"),(28,"RCC_APB2ENR_ADC3EN")]{
        if m.contains(&n){apb2.push(bit);}
    }
    if !apb2.is_empty() {
        writeln!(&mut out, "RCC->APB2ENR |= {};", apb2.join(" | ")).unwrap();
        writeln!(&mut out, "(void)RCC->APB2ENR;").unwrap();
    }

    let mut apb1 = Vec::<&str>::new();
    if tim2_used {
        apb1.push("RCC_APB1ENR_TIM2EN");
    }
    if tim3_used {
        apb1.push("RCC_APB1ENR_TIM3EN");
    }
    if tim4_used {
        apb1.push("RCC_APB1ENR_TIM4EN");
    }
    if usart2_used {
        apb1.push("RCC_APB1ENR_USART2EN");
    }
    if usart3_used {
        apb1.push("RCC_APB1ENR_USART3EN");
    }
    if i2c1_used {
        apb1.push("RCC_APB1ENR_I2C1EN");
    }
    for (n,bit) in [(20,"RCC_APB1ENR_TIM5EN"),(22,"RCC_APB1ENR_UART4EN"),(23,"RCC_APB1ENR_UART5EN"),(24,"RCC_APB1ENR_SPI2EN"),(25,"RCC_APB1ENR_I2C2EN"),(26,"RCC_APB1ENR_DACEN")]{
        if m.contains(&n){apb1.push(bit);}
    }
    if !apb1.is_empty() {
        writeln!(&mut out, "RCC->APB1ENR |= {};", apb1.join(" | ")).unwrap();
        writeln!(&mut out, "(void)RCC->APB1ENR;").unwrap();
    }

    for (mode,adc) in [(10,"ADC1"),(27,"ADC2"),(28,"ADC3")]{
        if !m.contains(&mode){continue}
        let start=out.len();
        let ch = adc_channel(m,mode).ok_or_else(|| "ADC1 channel is not selected".to_string())?;
        writeln!(&mut out, "ADC1->CR1 = 0u;").unwrap();
        writeln!(&mut out, "ADC1->CR2 = 0u;").unwrap();
        writeln!(&mut out, "ADC1->SQR1 = 0u;").unwrap();
        writeln!(&mut out, "ADC1->SQR2 = 0u;").unwrap();
        writeln!(&mut out, "ADC1->SQR3 = {}u;", ch).unwrap();
        writeln!(&mut out, "ADC1->SMPR{} = 5u << {}u;",if ch<10{2}else{1},3*(ch%10)).unwrap();
        writeln!(&mut out, "ADC1->CR2 = ADC_CR2_ADON;").unwrap();
        out.push_str("{\n");
        writeln!(&mut out, "    volatile uint32_t wb_adc_wait = 0u;").unwrap();
        out.push_str("    while (wb_adc_wait < 1000u) { wb_adc_wait++; }\n");
        out.push_str("}\n");
        writeln!(&mut out, "ADC1->CR2 |= ADC_CR2_RSTCAL;").unwrap();
        out.push_str("{\n");
        writeln!(&mut out, "    volatile uint32_t wb_adc_wait = 0u;").unwrap();
        out.push_str("    while (((ADC1->CR2 & ADC_CR2_RSTCAL) != 0u) && (wb_adc_wait < 100000u)) { wb_adc_wait++; }\n    if (wb_adc_wait == 100000u) return;\n");
        out.push_str("}\n");
        writeln!(&mut out, "ADC1->CR2 |= ADC_CR2_CAL;").unwrap();
        out.push_str("{\n");
        writeln!(&mut out, "    volatile uint32_t wb_adc_wait = 0u;").unwrap();
        out.push_str("    while (((ADC1->CR2 & ADC_CR2_CAL) != 0u) && (wb_adc_wait < 100000u)) { wb_adc_wait++; }\n    if (wb_adc_wait == 100000u) return;\n");
        out.push_str("}\n");
        writeln!(&mut out, "ADC1->CR2 = (ADC1->CR2 & ~ADC_CR2_EXTSEL) | 0x000E0000u;").unwrap();
        writeln!(&mut out, "ADC1->CR2 &= ~ADC_CR2_CONT;").unwrap();
        writeln!(&mut out, "ADC1->CR2 |= ADC_CR2_EXTTRIG;").unwrap();
        writeln!(&mut out, "ADC1->CR2 |= ADC_CR2_SWSTART;").unwrap();
        writeln!(&mut out, "(void)ADC1->CR2;").unwrap();
        writeln!(&mut out, "(void)ADC1->SQR3;").unwrap();
        let block=out.split_off(start);
        out.push_str(&block.replace("ADC1->",&format!("{adc}->")));
    }
    for (name,ch) in [("PA4",1),("PA5",2)]{
        if pin_mode(m,name)==Some(26){
            writeln!(&mut out,"DAC->DHR12R{ch} = 0u;\nDAC->CR |= DAC_CR_EN{ch};").unwrap();
        }
    }
    if any_tim {
        for (used, tim, mode) in [
            (tim2_used, "TIM2", 11u8),
            (tim3_used, "TIM3", 12u8),
            (tim4_used, "TIM4", 13u8),
            (m.contains(&19),"TIM1",19),(m.contains(&20),"TIM5",20),(m.contains(&21),"TIM8",21),
        ] {
            if !used {
                continue;
            }
            let ch = channels_for(m, mode);
            writeln!(&mut out, "{}->PSC = {}u;", tim, psc).unwrap();
            writeln!(&mut out, "{}->ARR = {}u;", tim, arr).unwrap();
            for c in 0..4 {
                if ch[c] {
                    writeln!(&mut out, "{}->CCR{} = {}u;", tim, c + 1, ccr).unwrap();
                }
            }

            let mut ccmr1_parts: Vec<&str> = Vec::new();
            if ch[0] {
                ccmr1_parts.push("TIM_CCMR1_OC1M_1");
                ccmr1_parts.push("TIM_CCMR1_OC1M_2");
                ccmr1_parts.push("TIM_CCMR1_OC1PE");
            }
            if ch[1] {
                ccmr1_parts.push("TIM_CCMR1_OC2M_1");
                ccmr1_parts.push("TIM_CCMR1_OC2M_2");
                ccmr1_parts.push("TIM_CCMR1_OC2PE");
            }
            let ccmr1_expr = if ccmr1_parts.is_empty() {
                "0u".to_string()
            } else {
                ccmr1_parts.join(" | ")
            };

            let mut ccmr2_parts: Vec<&str> = Vec::new();
            if ch[2] {
                ccmr2_parts.push("TIM_CCMR2_OC3M_1");
                ccmr2_parts.push("TIM_CCMR2_OC3M_2");
                ccmr2_parts.push("TIM_CCMR2_OC3PE");
            }
            if ch[3] {
                ccmr2_parts.push("TIM_CCMR2_OC4M_1");
                ccmr2_parts.push("TIM_CCMR2_OC4M_2");
                ccmr2_parts.push("TIM_CCMR2_OC4PE");
            }
            let ccmr2_expr = if ccmr2_parts.is_empty() {
                "0u".to_string()
            } else {
                ccmr2_parts.join(" | ")
            };

            let mut ccer_parts: Vec<&str> = Vec::new();
            if ch[0] {
                ccer_parts.push("TIM_CCER_CC1E");
            }
            if ch[1] {
                ccer_parts.push("TIM_CCER_CC2E");
            }
            if ch[2] {
                ccer_parts.push("TIM_CCER_CC3E");
            }
            if ch[3] {
                ccer_parts.push("TIM_CCER_CC4E");
            }
            let ccer_expr = if ccer_parts.is_empty() {
                "0u".to_string()
            } else {
                ccer_parts.join(" | ")
            };

            writeln!(&mut out, "{}->CCMR1 = {};", tim, ccmr1_expr).unwrap();
            writeln!(&mut out, "{}->CCMR2 = {};", tim, ccmr2_expr).unwrap();
            writeln!(&mut out, "{}->CCER = {};", tim, ccer_expr).unwrap();
            writeln!(&mut out, "{}->CR1 = TIM_CR1_ARPE;", tim).unwrap();
            writeln!(&mut out, "{}->EGR = TIM_EGR_UG;", tim).unwrap();
            if matches!(mode,19|21){writeln!(&mut out,"{tim}->BDTR |= TIM_BDTR_MOE;").unwrap();}
            writeln!(&mut out, "{}->CR1 |= TIM_CR1_CEN;", tim).unwrap();
            writeln!(&mut out, "(void){}->CR1;", tim).unwrap();
        }
    }

    for (used, usart, mode) in [
        (usart1_used, "USART1", 14u8),
        (usart2_used, "USART2", 15u8),
        (usart3_used, "USART3", 16u8),
        (m.contains(&22),"UART4",22),(m.contains(&23),"UART5",23),
    ] {
        if !used {
            continue;
        }
        let (te, re) = usart_flags(m, mode);
        let mut cr1_parts: Vec<&str> = vec!["USART_CR1_UE"];
        if te {
            cr1_parts.push("USART_CR1_TE");
        }
        if re {
            cr1_parts.push("USART_CR1_RE");
        }
        let cr1_expr = cr1_parts.join(" | ");

        writeln!(&mut out, "{}->CR1 = 0u;", usart).unwrap();
        writeln!(&mut out, "{}->CR2 = 0u;", usart).unwrap();
        writeln!(&mut out, "{}->CR3 = 0u;", usart).unwrap();
        writeln!(&mut out, "{}->BRR = {}u;", usart, brr).unwrap();
        writeln!(&mut out, "{}->CR1 = ({});", usart, cr1_expr).unwrap();
        writeln!(&mut out, "(void){}->CR1;", usart).unwrap();
    }

    for (used,dev) in [(spi1_used,"SPI1"),(m.contains(&24),"SPI2")]{
        if !used{continue}
        writeln!(&mut out, "{dev}->CR1 = 0u;").unwrap();
        writeln!(&mut out, "{dev}->CR2 = 0u;").unwrap();
        writeln!(
            &mut out,
            "{dev}->CR1 = (SPI_CR1_MSTR | SPI_CR1_SSM | SPI_CR1_SSI | SPI_CR1_BR_1);"
        )
        .unwrap();
        writeln!(&mut out, "{dev}->CR1 |= SPI_CR1_SPE;").unwrap();
        writeln!(&mut out, "(void){dev}->CR1;").unwrap();
    }

    for (used,dev) in [(i2c1_used,"I2C1"),(m.contains(&25),"I2C2")]{
        if !used{continue}
        writeln!(&mut out, "{dev}->CR1 = 0u;").unwrap();
        writeln!(
            &mut out,
            "{dev}->CR2 = ({dev}->CR2 & ~I2C_CR2_FREQ) | 8u;"
        )
        .unwrap();
        writeln!(&mut out, "{dev}->CCR = 40u;").unwrap();
        writeln!(&mut out, "{dev}->TRISE = 9u;").unwrap();
        writeln!(&mut out, "{dev}->CR1 = I2C_CR1_PE;").unwrap();
        writeln!(&mut out, "(void){dev}->CR1;").unwrap();
        writeln!(&mut out, "(void){dev}->CCR;").unwrap();
    }

    Ok(out)
}
