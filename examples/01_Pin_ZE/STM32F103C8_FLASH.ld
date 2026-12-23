/* SPDX-License-Identifier: MIT
 * Workbench F103 / GNU ld. The memory editor sets these three definitions.
 */
ENTRY(Reset_Handler)
MEMORY
{
  FLASH (rx) : ORIGIN = 0x08000000, LENGTH = 64K
  RAM (xrw) : ORIGIN = 0x20000000, LENGTH = 20K
}
_estack = 0x20005000;
SECTIONS
{
  .isr_vector : { KEEP(*(.isr_vector)) } > FLASH
  .text : {
    *(.text .text.* .gnu.linkonce.t.*)
    KEEP(*(.init)) KEEP(*(.fini))
    *(.rodata .rodata.* .gnu.linkonce.r.*)
    . = ALIGN(4);
    _etext = .;
  } > FLASH
  .ARM.extab : { *(.ARM.extab* .gnu.linkonce.armextab.*) } > FLASH
  .ARM.exidx : {
    __exidx_start = .;
    *(.ARM.exidx* .gnu.linkonce.armexidx.*)
    __exidx_end = .;
  } > FLASH
  .preinit_array (READONLY) : {
    __preinit_array_start = .;
    KEEP(*(SORT_BY_INIT_PRIORITY(.preinit_array.*))) KEEP(*(.preinit_array))
    __preinit_array_end = .;
  } > FLASH
  .init_array (READONLY) : {
    __init_array_start = .;
    KEEP(*(SORT_BY_INIT_PRIORITY(.init_array.*))) KEEP(*(.init_array))
    __init_array_end = .;
  } > FLASH
  .fini_array (READONLY) : {
    __fini_array_start = .;
    KEEP(*(SORT_BY_INIT_PRIORITY(.fini_array.*))) KEEP(*(.fini_array))
    __fini_array_end = .;
  } > FLASH
  .data : {
    . = ALIGN(4);
    _sdata = .;
    *(.data .data.* .RamFunc .RamFunc.*)
    . = ALIGN(4);
    _edata = .;
  } > RAM AT> FLASH
  _sidata = LOADADDR(.data);
  .bss (NOLOAD) : {
    . = ALIGN(4);
    _sbss = .;
    __bss_start__ = .;
    *(.bss .bss.* COMMON)
    . = ALIGN(4);
    _ebss = .;
    __bss_end__ = .;
  } > RAM
  ._user_heap_stack (NOLOAD) : {
    . = ALIGN(8);
    end = .;
    _end = .;
    . += 1536;
  } > RAM
  ASSERT(. <= _estack, "F103 RAM exhausted")
}
