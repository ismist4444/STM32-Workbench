# Licensing and component origins

The original desktop application and its build scripts from this revision forward are offered under the [MIT + NO CLAUDE License (MITNC-1.0)](LICENSE). See the [frozen 1.0 text](https://github.com/LeXwDeX/MIT-NO-CLAUDE/blob/8dea197056e82416279401cd7223d6ff8ad0f198/versions/MITNC-1.0/LICENSE). Previously published copies, including tag v1.0.0, retain their original grants (GPL-3.0-or-later for the application and build scripts). The original firmware examples, GNU ld script and starter code are MIT-licensed under templates/WORKBENCH-MIT.txt. Preserve third-party notices with any copies. The simulator worker is distributed separately under GPL-2.0 as described in simulation/NOTICE.md. These project licenses do not relicense third-party works or trademarks.

| Component | Terms and source |
| --- | --- |
| Rust, egui / eframe, Windows bindings and supporting crates | See app/Cargo.lock for exact versions, licenses/Rust.md for component declarations and bundled notices, licenses/COPYRIGHT-library.html for the Rust standard library. Apache-2.0.txt and BSL-1.0.txt supply shared license texts, including for crates declaring Apache-2.0 and clipboard-win. Embedded font terms are under epaint_default_fonts in Rust.md. |
| [ST CMSIS Device F1 v4.3.5](https://github.com/STMicroelectronics/cmsis-device-f1/tree/v4.3.5) | Apache-2.0. Includes the original startup assembly, system file and device headers. See Drivers/CMSIS/LICENSE.txt. |
| [Arm CMSIS Core](https://github.com/ARM-software/CMSIS_5) | Apache-2.0. Individual header versions and copyrights are retained under Drivers/CMSIS/Include. |
| [FreeRTOS Kernel V11.2.0](https://github.com/FreeRTOS/FreeRTOS-Kernel/tree/V11.2.0) | MIT. See templates/FreeRTOS/LICENSE.md. |
| [Unicorn 2.1.4](https://github.com/unicorn-engine/unicorn/tree/2.1.4) | GPL-2.0 and component notices. The Windows package includes the corresponding source archive, COPYING files and binding metadata in simulation/. |
| [Python 3.12.10](https://www.python.org/downloads/release/python-31210/) | Windows embeddable runtime. See simulation/LICENSE.txt in the application package. |
| [xPack Arm GCC](https://github.com/xpack-dev-tools/arm-none-eabi-gcc-xpack/releases/tag/v15.2.1-1.1) and [xPack OpenOCD](https://github.com/xpack-dev-tools/openocd-xpack/releases/tag/v0.12.0-7) | Separate tool distributions obtained by the user from upstream. Setup-Tools.ps1 checks the pinned archives. Each tool carries its own distro-info/licenses. |
| Node.js, CodeBuddy and API services | Optional, independently installed or contracted. No credentials or service accounts are included. |

STM32 and ST are trademarks of STMicroelectronics. Other product names belong to their respective owners. This independent educational project is not an ST product and is not endorsed by STMicroelectronics. The application icon identifies this project only.
