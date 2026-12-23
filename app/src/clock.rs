use eframe::egui;

const MHZ: u32 = 1_000_000;
const AHB: [u32; 9] = [1, 2, 4, 8, 16, 64, 128, 256, 512];
const APB: [u32; 5] = [1, 2, 4, 8, 16];
const ADC: [u32; 4] = [2, 4, 6, 8];

#[derive(Default)]
pub struct Clock {
    pub visible: bool, hse: bool, pll: bool, mul: u8, ahb: u8, apb1: u8, apb2: u8, adc: u8,
}

#[derive(Clone, Copy)]
struct Calc {
    sys: u32, hclk: u32, pclk1: u32, pclk2: u32, adc: u32, t1: u32, t2: u32, flash: u8, w: [bool; 5],
}

impl Clock {
    fn mult(&self) -> u32 { self.mul.min(14) as u32 + 2 }
    fn div(ds: &[u32], i: u8) -> u32 { ds[(i as usize).min(ds.len() - 1)] }
    fn reset8(&mut self) {
        self.hse = false; self.pll = false; self.mul = 0; self.ahb = 0; self.apb1 = 0; self.apb2 = 0; self.adc = 0;
    }
    fn set72(&mut self) {
        self.hse = true; self.pll = true; self.mul = 7; self.ahb = 0; self.apb1 = 1; self.apb2 = 0; self.adc = 2;
    }
    fn calc(&self) -> Calc {
        let ahb = Self::div(&AHB, self.ahb);
        let apb1 = Self::div(&APB, self.apb1);
        let apb2 = Self::div(&APB, self.apb2);
        let adc = Self::div(&ADC, self.adc);
        let pll = (if self.hse { 8*MHZ } else { 4*MHZ }) * self.mult();
        let sys = if self.pll { pll } else { 8*MHZ };
        let hclk = sys / ahb;
        let pclk1 = hclk / apb1;
        let pclk2 = hclk / apb2;
        let ad = pclk2 / adc;
        let t1 = if apb1 == 1 { pclk1 } else { pclk1 * 2 };
        let t2 = if apb2 == 1 { pclk2 } else { pclk2 * 2 };
        let flash = if sys <= 24 * MHZ { 0 } else if sys <= 48 * MHZ { 1 } else { 2 };
        Calc {
            sys, hclk, pclk1, pclk2, adc: ad, t1, t2, flash,
            w: [self.pll && pll > 72 * MHZ, hclk > 72 * MHZ, pclk1 > 36 * MHZ, pclk2 > 72 * MHZ, ad > 14 * MHZ],
        }
    }
    fn fmt(hz: u32) -> String {
        if hz<1000000{return format!("{hz} Hz")}
        let q = hz / MHZ; let r = (hz % MHZ) / 1_000;
        if r == 0 { format!("{q}MHz") } else { format!("{q}.{r:03}MHz") }
    }
    fn combo(ui: &mut egui::Ui, name: &str, v: &mut u8, ds: &[u32]) {
        egui::ComboBox::from_label(name).width(68.).selected_text(format!("/{}", Self::div(ds, *v))).show_ui(ui, |ui| {
            for (i, d) in ds.iter().enumerate() { ui.selectable_value(v, i as u8, format!("/{d}")); }
        });
    }
    pub fn show(&mut self, ctx: &egui::Context) {
        if !self.visible{return}
        let mut open = self.visible;
        egui::Window::new("STM32F103 时钟树计算（离线）").open(&mut open).frame(crate::surfaces::frame()).default_width(610.).show(ctx, |ui| {
            crate::surfaces::setup(ui);
            ui.label("离线计算，仅显示结果，不写入或修改任何芯片/工程配置");
            ui.horizontal_wrapped(|ui| {
                ui.selectable_value(&mut self.hse, false, "HSI 8MHz");
                ui.selectable_value(&mut self.hse, true, "HSE 8MHz");
                ui.checkbox(&mut self.pll, "PLL");
                if self.pll {
                    egui::ComboBox::from_label("倍频").selected_text(format!("x{}", self.mult())).show_ui(ui, |ui| {
                        for i in 0..=14 { ui.selectable_value(&mut self.mul, i, format!("x{}", i as u32 + 2)); }
                    });
                }
            });
            ui.horizontal_wrapped(|ui| {
                Self::combo(ui, "AHB", &mut self.ahb, &AHB);
                Self::combo(ui, "APB1", &mut self.apb1, &APB);
                Self::combo(ui, "APB2", &mut self.apb2, &APB);
                Self::combo(ui, "ADC", &mut self.adc, &ADC);
            });
            ui.horizontal_wrapped(|ui| {
                if ui.button("一键 72MHz HSE").clicked() { self.set72(); }
                if ui.button("复位 8MHz").clicked() { self.reset8(); }
            });
            let c = self.calc();
            let src = if self.hse { "HSE 8MHz" } else if self.pll { "HSI/2 4MHz" } else { "HSI 8MHz" };
            ui.separator();
            ui.label(if self.pll { format!("{src} → PLL x{} → SYSCLK {}", self.mult(), Self::fmt(c.sys)) } else { format!("{src} → SYSCLK {}", Self::fmt(c.sys)) });
            ui.label(format!("SYSCLK {} → AHB /{} → HCLK {}", Self::fmt(c.sys), Self::div(&AHB, self.ahb), Self::fmt(c.hclk)));
            ui.label(format!("HCLK {} → APB1 /{} → PCLK1 {} → APB1 定时器 {}", Self::fmt(c.hclk), Self::div(&APB, self.apb1), Self::fmt(c.pclk1), Self::fmt(c.t1)));
            ui.label(format!("HCLK {} → APB2 /{} → PCLK2 {} → APB2 定时器 {}", Self::fmt(c.hclk), Self::div(&APB, self.apb2), Self::fmt(c.pclk2), Self::fmt(c.t2)));
            ui.label(format!("PCLK2 {} → ADC /{} → ADCCLK {}", Self::fmt(c.pclk2), Self::div(&ADC, self.adc), Self::fmt(c.adc)));
            ui.label(format!("FLASH 等待周期: {} WS（SYSCLK {}）", c.flash, Self::fmt(c.sys)));
            for (bad, msg) in c.w.iter().zip(["PLL > 72MHz", "AHB > 72MHz", "APB1 > 36MHz", "APB2 > 72MHz", "ADC > 14MHz"].iter()) {
                if *bad { ui.colored_label(crate::theme::palette().error, format!("警告: {msg}")); }
            }
        });
        self.visible = open;
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    fn eq(got: Calc, hz: [u32; 5], timers: [u32; 2], flash: u8) {
        assert_eq!([got.sys, got.hclk, got.pclk1, got.pclk2, got.adc], hz);
        assert_eq!([got.t1, got.t2], timers);
        assert_eq!(got.flash, flash);
    }
    #[test]
    fn hse72_and_reset8() {
        let mut c = Clock::default();
        c.set72(); let r = c.calc();
        eq(r, [72*MHZ, 72*MHZ, 36*MHZ, 72*MHZ, 12*MHZ], [72*MHZ, 72*MHZ], 2);
        assert!(r.w.iter().all(|b| !*b));
        c.reset8(); let r = c.calc();
        eq(r, [8*MHZ, 8*MHZ, 8*MHZ, 8*MHZ, 4*MHZ], [8*MHZ, 8*MHZ], 0);
    }
    #[test]
    fn hsi_pll_and_warnings() {
        let mut c = Clock::default();
        c.pll = true; c.mul = 14; c.apb1 = 1; c.adc = 2; let r = c.calc();
        assert_eq!(r.sys, 64*MHZ); assert!(r.w.iter().all(|b| !*b));
        c.hse = true; c.apb1 = 1; c.adc = 0; let r = c.calc();
        assert_eq!(r.sys, 128*MHZ); assert!(r.w.iter().all(|b| *b));
    }
}