# 示例工程

解压或复制完整目录后，在 STM32 Workbench 的文件菜单中打开对应的 stm32.project。F7 仅构建。

- 01_Pin_ZE · STM32F103ZET6 大封装引脚。按 Alt+F7 查看分配。
- 02_Virtual_Lab · STM32F103C8T6 虚拟实验。选择验收菜单的软件仿真，比较 PA0 按下与松开时的 PC13 和 USART1。
- 03_FreeRTOS · STM32F103C8T6 双任务。阅读 fast_count、slow_count，实际调度需匹配硬件。

本目录原创代码遵循 WORKBENCH-MIT.txt。ST 和 Arm 文件见各工程 Drivers/CMSIS，FreeRTOS 见工程内 FreeRTOS/LICENSE.md。实物操作前请备份固件。
