# STM32 Workbench

[中文](README.md) · [Windows x64 downloads](https://github.com/ismist4444/STM32-Workbench/releases/latest)

A Chinese-language desktop IDE for four STM32F103 targets (C8T6, CBT6, RCT6, ZET6). It combines an egui editor, Arm GCC, pin configuration, OpenOCD, GDB, a partial Cortex-M3 simulator and optional AI assistance.

![Workbench](docs/images/ocean.png)

1. Extract the Windows release to a short writable path. Run Setup-Tools.cmd once to fetch the pinned xPack archives from GitHub and check SHA-256. See [build notes](docs/Build.md) for manual setup.
2. Start stm32-workbench.exe. Open examples/02_Virtual_Lab/stm32.project via 文件 → 打开工程, then press F7.
3. Choose 验收 → 软件仿真 · 波形, then 运行仿真. Switching PA0 from 松开 to 按下 changes the PC13 edge interval from about 500 to 100 ms. No board is required.
4. Use Alt+F7 for target options. Verify the device and back up your board before any real programming. The simulator estimates timing and does not model RTOS scheduling. Review imported Keil projects manually.

Build with Rust stable for x86_64-pc-windows-gnu, MinGW-w64 and windres via scripts/Build.ps1. The optional -Runtime parameter accepts the extracted simulation folder of the matching Windows release. Run Setup-Tools.cmd in out/ before launching.

The original desktop app and build scripts on main use the [MIT + NO CLAUDE License (MITNC-1.0)](LICENSE), a source-available license with exclusions for Anthropic. [v1.0.0](https://github.com/ismist4444/STM32-Workbench/tree/v1.0.0) remains available under its original terms, including GPL-3.0-or-later for the desktop app. Example firmware, simulation and third-party terms are unchanged.

Independent project, unaffiliated with STMicroelectronics. Development assisted by Codex and WorkBuddy. See [license](LICENSE) and [third-party notices](THIRD_PARTY_NOTICES.md).
