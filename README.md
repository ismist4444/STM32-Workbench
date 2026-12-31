# STM32 Workbench

**在 Windows 上编写、构建、仿真和调试 STM32F103 程序。**

[下载 Windows x64](https://github.com/ismist4444/STM32-Workbench/releases/latest) · [使用手册](docs/UserGuide.md) · [构建说明](docs/Build.md) · [架构](docs/Architecture.md) · [English](README_EN.md)

![浅色主题下的编辑器、工程树和构建面板](docs/images/sky.png)

## 三分钟跑一个虚拟实验

1. 在 Releases 下载 `STM32-Workbench-v1.0.0-Windows-x64.zip`，完整解压到可写的短路径。首次运行 `Setup-Tools.cmd`，从 xPack 获取并校验工具链。工具就绪后可离线使用。没有 PowerShell 脚本权限时按[手动安装步骤](docs/Build.md)操作。
2. 打开 `stm32-workbench.exe`，点 **文件 → 打开工程 → 浏览文件**，选择 [02_Virtual_Lab](examples/02_Virtual_Lab) 下的 `stm32.project`。
3. 按 **F7**，构建成功后点 **验收 → 软件仿真 · 波形**。将 PA0 设为松开，ADC 设为 1999，USART1 输入 `STM32`，运行 1600 ms。
4. 将 PA0 改为按下、ADC 改为 3141，再次运行。PC13 的翻转间隔从约 500 ms 变为 100 ms，UART 区显示 FAST、H 和回显的 STM32。

![虚拟实验中的 GPIO 和串口输出](docs/images/wave.png)

## 还能做什么

| 工作流 | 操作与可观察结果 |
| --- | --- |
| 编辑与工程管理 | 多标签、C 代码高亮和补全、GCC 诊断定位、头文件依赖、分组、最近工程、Keil 工程导入 |
| 芯片与外设 | Alt+F7 打开目标选项，配置器件、内存区域、优化、探针和引脚，查看外设冲突 |
| 构建 | 调用 Arm GCC 生成 ELF、HEX、BIN、MAP。查看容量、反汇编，导出离线 HTML 报告 |
| 下载与调试 | OpenOCD、ST-Link 或 CMSIS-DAP，GDB 调试会话。F8/F9 随当前模式变化，实物写入需确认 |
| 智能辅助 | Vibe Coding 支持 CodeBuddy CLI 或兼容 API，可预览上下文及修改差异。第三方服务另行配置 |

### 选一个示例

- [01_Pin_ZE](examples/01_Pin_ZE) · 在 LQFP144 上搜索外设、检查冲突和生成的初始化代码。
- [02_Virtual_Lab](examples/02_Virtual_Lab) · 无板验证 PA0、PC13、ADC 和 USART1。
- [03_FreeRTOS](examples/03_FreeRTOS) · 在 C8T6 上编译双任务示例，阅读两个周期不同的计数器。

| 图形化引脚配置 | Vibe Coding |
| --- | --- |
| ![引脚](docs/images/pins.png) | ![智能助手](docs/images/assistant.png) |

### 五套外观

在 **视图 → 外观主题** 切换并自动记忆。编辑区支持 Ctrl + 滚轮缩放。

| 深海青 | 晴空蓝 | 暖纸棕 | 暮紫 | 黑金 |
| --- | --- | --- | --- | --- |
| ![深海青](docs/images/ocean.png) | ![晴空蓝](docs/images/sky.png) | ![暖纸棕](docs/images/paper.png) | ![暮紫](docs/images/iris.png) | ![黑金](docs/images/contrast.png) |

## 支持范围

- Windows x64，中文界面。支持 STM32F103C8T6、CBT6、RCT6、ZET6 四种目标。软件测试覆盖四种配置，实物结果不能跨芯片或探针推断。
- 仿真按指令数估时，只覆盖部分外设。未模拟精确时序、PLL、DMA、外部中断和 RTOS 调度。模拟下载、软件仿真和实物校验是三个独立操作。
- 导入 Keil 工程后请复查 GCC 宏、路径、启动文件与内存映射。仅打开可信工程。下载前先备份目标板固件并核对硬件。
- AI 功能需自行安装 Node.js 并配置服务。发送前检查预览，避免泄露敏感源码。API 密钥仅在本次运行有效。

## 开发与许可

本项目使用 Rust、egui、Arm GCC、OpenOCD、GDB、Python 和 Unicorn。开发中使用 Codex 和 WorkBuddy 辅助实现、审查与回归测试。详见[版本记录](CHANGELOG.md)、[MIT + NO CLAUDE 1.0](LICENSE) 和[第三方声明](THIRD_PARTY_NOTICES.md)。原创示例与模板代码采用 MIT，仿真子进程和所附第三方组件分别遵循其许可。

当前主分支的原创桌面应用与构建脚本采用 [MITNC-1.0](LICENSE)，属于源码可用许可，包含针对 Anthropic 的排除条款。此前发布的 [v1.0.0](https://github.com/ismist4444/STM32-Workbench/tree/v1.0.0) 继续适用其随附的 GPL-3.0-or-later 等原许可。

独立教学项目，与 STMicroelectronics 无隶属或官方合作关系。STM32 及相关商标归各自权利人所有。
