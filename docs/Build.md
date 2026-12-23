# Windows x64 安装与构建

## 直接使用 Release

把 Windows-x64.zip 完整解压到可写的短路径，如 D:\Workbench。不要在压缩包内启动。运行同目录的 Setup-Tools.cmd。它调用本机 Windows PowerShell、curl.exe、tar.exe，下载并校验下列两个官方包。无需管理员权限，不修改 PATH。安装完成后可移走 downloads 缓存，保留 tools。程序目录不能只读。

脚本执行受限时可按下列步骤手动安装。用 PowerShell 的 Get-FileHash -Algorithm SHA256 核对压缩包。若哈希不符，请停止安装。请勿将最外层目录再嵌套一层。

- [gcc](https://github.com/xpack-dev-tools/arm-none-eabi-gcc-xpack/releases/download/v15.2.1-1.1/xpack-arm-none-eabi-gcc-15.2.1-1.1-win32-x64.zip) → 解压后将 xpack-arm-none-eabi-gcc-15.2.1-1.1 改名为 gcc，放入 tools。校验值为 `bae6a3d1667697ce750c3b13d6d26d80973ecedc2cc87bf04869e83447fd93ea`。检查 `tools/gcc/bin/arm-none-eabi-gcc.exe`。
- [openocd](https://github.com/xpack-dev-tools/openocd-xpack/releases/download/v0.12.0-7/xpack-openocd-0.12.0-7-win32-x64.zip) → 解压后将 xpack-openocd-0.12.0-7 改名为 openocd，放入 tools。校验值为 `6bfd3c97135aafef8affc9af1acf34fd0e2b9ca26044506f6abd7f95b7630052`。检查 `tools/openocd/bin/openocd.exe`。

离线安装可将两个原始压缩包分别命名为 gcc.zip 和 openocd.zip，放入程序目录的 downloads 文件夹后运行同一脚本。脚本拒绝覆盖已有 tools。若路径过长，改在短路径下全新解压。

## 从源码构建

使用带 GNU 主机工具链的 Rust stable（本次验证使用 1.100.1，x86_64-pc-windows-gnu）、MinGW-w64 GCC 和 windres.exe。检查 rustc -vV 的 host、cargo --version、gcc --version 和 windres --version。构建 IDE 使用主机 GCC。编译 MCU 固件使用独立的 Arm GCC。

在干净源码仓库根目录执行以下 PowerShell 命令。首次构建需联网获取 Cargo.lock 锁定的依赖，已缓存依赖可传 -Offline。

```powershell
.\scripts\Build.ps1
.\out\Setup-Tools.cmd
.\out\stm32-workbench.exe
```

不传 -Runtime 可使用编辑、构建和调试。若需仿真，在首次构建时改用以下命令，将路径指向已解压发行包中可信的 simulation 目录。脚本会使用本仓库的 worker.py。也可按源码目录 simulation/NOTICE.md 所列版本和校验值组装运行环境。程序不要求全局安装 Python。

```powershell
.\scripts\Build.ps1 -Runtime D:\Workbench\simulation
```

脚本要求 out 尚不存在。重新构建前先将旧 out 整体移到安全位置，尤其要保留 Projects。直接执行 cargo build 只生成 EXE，运行所需的 stm32.portable、模板和工具还需按脚本布置。

## 最小验收

```powershell
cargo test --locked --release --manifest-path app/Cargo.toml
.\out\stm32-workbench.exe --check-project (Resolve-Path .\out\examples\02_Virtual_Lab).Path
```

成功会在示例的 build/job-* 下产生固件。此命令不下载到板卡。运行时遇到问题，请提供 Windows 版本、目标芯片、操作步骤和去除私人路径的报错。不要提交 API Key、配置文件或私人工程。
