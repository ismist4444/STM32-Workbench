# 从一次构建理解架构

```mermaid
flowchart TD
  UI["Rust / egui"] --> Editor["源文件、编辑修订号"]
  UI --> Options["芯片、优化、内存和引脚"]
  Options --> Build["独立构建任务"]
  Editor --> Build
  Build --> GCC["Arm GCC / ld / objcopy"]
  GCC --> Output["ELF / BIN / HEX / MAP"]
  Output --> Check{"仍是本轮有效结果？"}
  Check -->|否| Stop["先重新构建"]
  Check -->|是| Sim["Python / Unicorn 仿真"]
  Check -->|确认实物操作| Probe["OpenOCD / SWD"]
  Probe --> Board["STM32F103"]
  UI --> Debug["GDB / MI"]
  Debug --> Probe
  UI --> Review["预览并选择上下文"]
  Review --> AI["可选 CLI 或 API"]
```

## 一次 F7 经过哪些文件

1. `app/src/main.rs` 接收操作，`editor.rs` 保存标签内容。工程入口为 stm32.project，目标设置保存到 .target-build。
2. `profile.rs` 验证配置，`layout_map.rs` 派生内存布局，`pins.rs` 处理引脚。模板来自 templates，构建输出按任务分目录。
3. `builder.rs` 调用编译、链接及格式转换工具。`diagnostics.rs` 解析诊断，`analysis.rs` 汇总占用。按任务号与编辑修订判别旧结果。
4. `simulation.rs` 将固件交给独立的 simulation/worker.py。仿真模型返回边沿和寄存器事件，`timeline.rs` 绘图。实物路径由 `flash.rs`、`openocd.rs` 和 `debugger.rs` 分别处理写入和调试。
5. `workspace.rs`、`ai.rs` 和 `chat.cjs` 处理可选上下文与服务请求。构建、仿真不依赖 AI。
