# STM32 Workbench v1.0.0 使用手册

Windows x64 · STM32F103 · 社区独立项目

## 1　从安装到第一次构建

第一次体验可用虚拟实验工程，全程无需连接开发板。

![从安装到第一次构建](images/sky.png)

### 准备程序

将 Windows-x64 压缩包完整解压到可写的短路径，如 D:\Workbench。若没有 tools 文件夹，先双击 Setup-Tools.cmd，联网获取并校验 GCC 与 OpenOCD。出现 Ready 后启动 stm32-workbench.exe。

### 打开示例

点「文件 → 打开工程 → 浏览文件」，选择 examples 下 02_Virtual_Lab 中的 stm32.project。确认编辑区出现 main.c。已有工程会出现在最近记录里。

### 按 F7 构建

在底部输出区查看结果。成功后工程下的 build/job-* 会生成 ELF、HEX、BIN 和 MAP 文件。改动源码后请重新构建。F7 本身不会写入开发板。

## 2　为芯片配置外设

01_Pin_ZE 使用 STM32F103ZET6，适合检查大封装引脚与冲突。

![为芯片配置外设](images/pins.png)

### 核对目标

打开 01_Pin_ZE，按 Alt+F7 进入魔法棒。查看目标器件、存储区域和调试探针。此例是 LQFP144，请勿直接下载到 C8T6 最小系统板。

### 查看可用外设

切到「引脚配置 → 添加外设」，搜索 USART1、TIM3 或 ADC。点击引脚查看可选功能。已占用项会变灰，悬停查看冲突原因。更改前可先复制示例目录。

### 检查生成结果

点击应用并按 F7，在最新构建目录中查看 wb_gpio.c 和 wb_startup.s。引脚分配生成初始化代码，串口协议与传感器业务逻辑仍由用户编写。

## 3　观察虚拟输入与波形

02_Virtual_Lab 可以同时展示按键、GPIO、ADC 和串口，无需实体按键。

![观察虚拟输入与波形](images/wave.png)

### 慢速实验

按 F7 后点「验收 → 软件仿真 · 波形」。将时长设为 1600 ms，PA0 选松开，ADC 设为 1999，USART1 输入 STM32。点运行仿真，PC13 约每 500 ms 翻转一次。

### 快速实验

PA0 改为按下，ADC 改为 3141，再次运行。翻转间隔约为 100 ms。窗口内 UART 从 SLOW、L 变成 FAST、H，并回显 STM32。查看 ADC1_IN1 的 DR 数值变化。

### 理解结果

波形通过按指令数估算的时间绘制，假设 HSI 为 8 MHz。仿真覆盖部分寄存器行为，未模拟精确周期、PLL、DMA、外部中断及 FreeRTOS 调度。

## 4　构建双任务工程

03_FreeRTOS 使用 Cortex-M3 的 GCC 移植层，演示两个不同周期的任务。

![构建双任务工程](images/rtos.png)

### 检查任务源码

打开 03_FreeRTOS，找到 fast_count 与 slow_count。两个任务分别按约 100 ms 和 500 ms 的节奏更新计数。慢任务还翻转 PC13。

### 确认编译结果

按 F7 后从「视图 → 构建分析」查看 Flash 和 RAM。通过编译只能证明工程已生成固件。若需验证调度，应在匹配的板卡上调试。

### 区分下载和调试

默认 F8 为模拟下载，F9 先构建再执行当前下载模式。实物下载会覆盖原固件，须核对芯片、探针、接线、电源及备份，再明确确认。Ctrl+F5 打开调试会话。

## 5　使用 Vibe Coding

智能助手是可选功能。编辑、构建及软件仿真可在工具装好后离线使用。

![使用 Vibe Coding](images/assistant.png)

### 选择服务

安装支持 fetch 的 Node.js，并确保 node.exe 在 PATH 中。在「设置 → Vibe Coding」选兼容 OpenAI 的 API，输入服务地址、模型 ID 和密钥。密钥只在本次运行生效。

### 检查上下文

点击右上方 Vibe Coding。先以选中代码提问，再按需扩大到文件或工作区。发送前核对预览，移除密钥和无权外发的代码。调用可能消耗第三方额度。

### 审查建议

可以问“解释这个函数怎样控制 PC13 的翻转间隔”。修改前审阅差异，应用后按 F7。若选择 CodeBuddy，需单独登录并让 STM32_CODEBUDDY 指向其 bin/codebuddy 脚本。

## 6　排查问题与保存结果

先确认工程和本次构建，再排查工具与硬件。

![排查问题与保存结果](images/paper.png)

### 工具未找到

打开「验收 → 环境检测」。确认程序同目录有 stm32.portable、templates、tools 和 simulation。若脚本受限，请按照 docs/Build.md 手动安装，不必修改系统执行策略。

### 定位编译错误

在 main.c 函数内临时输入 int x = ; 并按 F7。点击底部诊断跳到对应位置，撤销该行后重新构建。通过「验收 → 导出构建报告」保存离线 HTML。

### 调整界面

在「视图 → 外观主题」切换配色。鼠标移入代码区后按住 Ctrl 滚动，Ctrl+0 恢复字号。Keil 工程请从文件菜单打开 .uvprojx 或 .uvproj，在新目录导入后复查宏、路径和链接配置。
