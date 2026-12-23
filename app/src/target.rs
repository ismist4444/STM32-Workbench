pub const CHIPS: [&str; 4] = [
    "STM32F103C8T6",
    "STM32F103CBT6",
    "STM32F103RCT6",
    "STM32F103ZET6",
];

pub const PROBES: [&str; 2] = ["ST-Link", "CMSIS-DAP"];

#[derive(Clone, Copy, Debug)]
pub struct Chip {
    pub name: &'static str,
    pub flash: u32,
    pub ram: u32,
    pub package: u32,
    pub define: &'static str,
    pub id: u32,
}

pub fn chip(name: &str) -> Result<Chip, String> {
    match name {
        "STM32F103C8T6" => Ok(Chip {
            name: "STM32F103C8T6",
            flash: 64 * 1024,
            ram: 20 * 1024,
            package: 48,
            define: "STM32F103xB",
            id: 0x410,
        }),
        "STM32F103CBT6" => Ok(Chip {
            name: "STM32F103CBT6",
            flash: 128 * 1024,
            ram: 20 * 1024,
            package: 48,
            define: "STM32F103xB",
            id: 0x410,
        }),
        "STM32F103RCT6" => Ok(Chip {
            name: "STM32F103RCT6",
            flash: 256 * 1024,
            ram: 48 * 1024,
            package: 64,
            define: "STM32F103xE",
            id: 0x414,
        }),
        "STM32F103ZET6" => Ok(Chip {
            name: "STM32F103ZET6",
            flash: 512 * 1024,
            ram: 64 * 1024,
            package: 144,
            define: "STM32F103xE",
            id: 0x414,
        }),
        _ => Err(format!("未知芯片型号：{name}")),
    }
}

impl Chip {
    pub fn defaults(self) -> [String; 4] {
        [
            format!("0x{:08X}", 0x0800_0000u32),
            format!("0x{:08X}", self.flash),
            format!("0x{:08X}", 0x2000_0000u32),
            format!("0x{:08X}", self.ram),
        ]
    }
}

pub fn interface(probe: &str) -> Result<&'static str, String> {
    match probe {
        "ST-Link" => Ok("interface/stlink.cfg"),
        "CMSIS-DAP" => Ok("interface/cmsis-dap.cfg"),
        _ => Err(format!(
            "不支持的调试器：{probe}（仅支持 ST-Link 和 CMSIS-DAP）"
        )),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn chip_list_and_probe_list_are_complete() {
        assert_eq!(
            CHIPS,
            [
                "STM32F103C8T6",
                "STM32F103CBT6",
                "STM32F103RCT6",
                "STM32F103ZET6"
            ]
        );
        assert_eq!(PROBES, ["ST-Link", "CMSIS-DAP"]);
    }

    #[test]
    fn chip_capacities_packages_defines_and_ids_match() {
        let cases = [
            ("STM32F103C8T6", 64 * 1024, 20 * 1024, 48, "STM32F103xB", 0x410),
            ("STM32F103CBT6", 128 * 1024, 20 * 1024, 48, "STM32F103xB", 0x410),
            ("STM32F103RCT6", 256 * 1024, 48 * 1024, 64, "STM32F103xE", 0x414),
            ("STM32F103ZET6", 512 * 1024, 64 * 1024, 144, "STM32F103xE", 0x414),
        ];

        for (name, flash, ram, package, define, id) in cases {
            let c = chip(name).unwrap();
            assert_eq!(c.name, name);
            assert_eq!(c.flash, flash);
            assert_eq!(c.ram, ram);
            assert_eq!(c.package, package);
            assert_eq!(c.define, define);
            assert_eq!(c.id, id);
        }
    }

    #[test]
    fn chip_rejects_unknown_names_with_chinese_error() {
        for name in ["", "stm32f103c8t6", "STM32F103C8", "STM32F407ZGT6", " STM32F103C8T6"] {
            let err = chip(name).unwrap_err();
            assert!(err.contains("未知芯片型号"));
        }
    }

    #[test]
    fn defaults_return_flash_and_ram_hex_strings() {
        assert_eq!(
            chip("STM32F103C8T6").unwrap().defaults(),
            [
                "0x08000000".to_string(),
                "0x00010000".to_string(),
                "0x20000000".to_string(),
                "0x00005000".to_string(),
            ]
        );
        assert_eq!(
            chip("STM32F103CBT6").unwrap().defaults(),
            [
                "0x08000000".to_string(),
                "0x00020000".to_string(),
                "0x20000000".to_string(),
                "0x00005000".to_string(),
            ]
        );
        assert_eq!(
            chip("STM32F103RCT6").unwrap().defaults(),
            [
                "0x08000000".to_string(),
                "0x00040000".to_string(),
                "0x20000000".to_string(),
                "0x0000C000".to_string(),
            ]
        );
        assert_eq!(
            chip("STM32F103ZET6").unwrap().defaults(),
            [
                "0x08000000".to_string(),
                "0x00080000".to_string(),
                "0x20000000".to_string(),
                "0x00010000".to_string(),
            ]
        );
    }

    #[test]
    fn interface_uses_strict_allowlist() {
        assert_eq!(interface("ST-Link").unwrap(), "interface/stlink.cfg");
        assert_eq!(interface("CMSIS-DAP").unwrap(), "interface/cmsis-dap.cfg");

        for probe in [
            "",
            "st-link",
            "ST-LINK",
            "stlink",
            "cmsis-dap",
            "CMSIS_DAP",
            " ST-Link",
            "CMSIS-DAP ",
            "J-Link",
        ] {
            let err = interface(probe).unwrap_err();
            assert!(err.contains("不支持的调试器"));
        }
    }
}

pub fn select(ui:&mut eframe::egui::Ui,id:&str,index:&mut usize,items:&[&str])->bool{
 let old=*index;
 eframe::egui::ComboBox::from_id_salt(id).width(204.).selected_text(items[old]).show_ui(ui,|ui|{
     for (i,name) in items.iter().enumerate(){ui.selectable_value(index,i,*name);}
 });
 old!=*index
}

pub fn guard(chip:Chip)->String{
    format!("([expr {{$idcode & 0xfff}}] != {:#x}) || ([lindex [read_memory 0x1FFFF7E0 16 1] 0] != {})",chip.id,chip.flash/1024)
}
