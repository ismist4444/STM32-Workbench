#!/usr/bin/env python3
# -*- coding: utf-8 -*-
import sys
import unicorn
import unicorn.arm_const as arm_const
from unicorn import *
from unicorn.arm_const import *

FLASH_BASE = 0x08000000
FLASH_SIZE = 0x00100000
SRAM_BASE = 0x20000000
SRAM_SIZE = 0x00080000
SENTINEL = 0x0F000000
APB_BASE = 0x40000000
APB_SIZE = 0x00040000
SCS_BASE = 0xE000E000
SCS_SIZE = 0x00001000

RCC_BASE = 0x40021000
AFIO_BASE = 0x40010000
ADC_BASE = 0x40012400
FLASH_IF_BASE = 0x40022000
GPIO_BASES = (0x40010800, 0x40010C00, 0x40011000)
TIM_BASES = (0x40000000, 0x40000400, 0x40000800)
USART_BASES = (0x40013800, 0x40004400, 0x40004800)

MCLASS_MODE = getattr(unicorn, "UC_MODE_MCLASS", 1 << 5)


class WorkerError(Exception):
    def __init__(self, message, pc=None):
        super().__init__(message)
        self.message = message
        self.pc = pc


class Peripheral:
    def __init__(self, worker):
        self.worker = worker

        self.rcc = {0x00: 0x00000083}
        self.afio = {}
        self.flash_if = {0x00: 0x00000030}

        self.gpio = {
            0x40010800: {"port": "A", "crl": 0x44444444, "crh": 0x44444444, "odr": 0, "lckr": 0},
            0x40010C00: {"port": "B", "crl": 0x44444444, "crh": 0x44444444, "odr": 0, "lckr": 0},
            0x40011000: {"port": "C", "crl": 0x44444444, "crh": 0x44444444, "odr": 0, "lckr": 0},
        }

        for i in range(3,worker.port_count):
            self.gpio[0x40010800 + 0x400*i] = {"port":chr(65+i), "crl":0x44444444, "crh":0x44444444, "odr":0, "lckr":0}

        self.tim = {
            0x40000000: {"name": "TIM2", "regs": {}},
            0x40000400: {"name": "TIM3", "regs": {}},
            0x40000800: {"name": "TIM4", "regs": {}},
        }

        self.usart = {
            0x40013800: {"name": "USART1", "regs": {}},
            0x40004400: {"name": "USART2", "regs": {}},
            0x40004800: {"name": "USART3", "regs": {}},
        }

        self.tim[0x40012C00] = {"name":"TIM1","regs":{}}
        self.adcs = {ADC_BASE:{},0x40012800:{}}
        if worker.port_count >= 4:
            self.tim[0x40000C00] = {"name":"TIM5","regs":{}}
            self.tim[0x40013400] = {"name":"TIM8","regs":{}}
            self.usart[0x40004C00] = {"name":"UART4","regs":{}}
            self.usart[0x40005000] = {"name":"UART5","regs":{}}
            self.adcs[0x40013C00] = {}

        self.systick_ctrl = 0
        self.systick_rvr = 0
        self.systick_cvr = 0
        self.systick_countflag = False
        self.systick_pending = False

        self.scb = {}
        self.nvic = {}

    @staticmethod
    def _merge_val(old, byte_off, size, value):
        shift = byte_off * 8
        bits = size * 8
        if bits <= 0:
            return old
        width = (1 << bits) - 1
        mask = width << shift
        return (old & ~mask) | ((value & width) << shift)

    @classmethod
    def _merge(cls, regs, base, addr, size, value):
        off = addr - base
        aligned = off & ~3
        shift_byte = off & 3
        old = regs.get(aligned, 0)
        regs[aligned] = cls._merge_val(old, shift_byte, size, value) & 0xFFFFFFFF

    def _set_odr(self, base, new_odr):
        g = self.gpio[base]
        old = g["odr"] & 0xFFFF
        new = new_odr & 0xFFFF
        if new != old:
            diff = old ^ new
            for bit in range(16):
                if diff & (1 << bit):
                    level = 1 if (new & (1 << bit)) else 0
                    if base == GPIO_BASES[0] and bit == 0 and self.worker.button and not (g["crl"] & 3):
                        level = int(self.worker.button == 1)
                    self.worker.add_edge(g["port"], bit, level)
        g["odr"] = new

    def advance_systick(self, cpu_cycles):
        ctrl = self.systick_ctrl & 0x7
        if not (ctrl & 1):
            return

        if ctrl & 4:
            timer_ticks = cpu_cycles
        else:
            timer_ticks = cpu_cycles // 8

        if timer_ticks <= 0:
            return

        rvr = self.systick_rvr & 0xFFFFFF
        cvr = self.systick_cvr & 0xFFFFFF
        if cvr > rvr:
            cvr = rvr

        first = cvr + 1
        if timer_ticks < first:
            cvr = cvr - timer_ticks
            underflows = 0
        else:
            remaining = timer_ticks - first
            period = rvr + 1
            underflows = 1 + (remaining // period)
            left = remaining % period
            cvr = rvr - left

        self.systick_cvr = cvr & 0xFFFFFF

        if underflows > 0:
            self.systick_countflag = True
            if ctrl & 2:
                self.systick_pending = True

    def _read_scs_aligned(self, addr):
        off = addr - SCS_BASE

        if 0x10 <= off < 0x20:
            if off == 0x10:
                val = self.systick_ctrl & 0x7
                if self.systick_countflag:
                    val |= 0x00010000
                    self.systick_countflag = False
                return val
            if off == 0x14:
                return self.systick_rvr & 0xFFFFFF
            if off == 0x18:
                return self.systick_cvr & 0xFFFFFF
            if off == 0x1C:
                return 0

        if off >= 0xD00:
            if off == 0xD00:
                return 0x410FC241
            if off == 0xD04:
                val = 0
                if self.systick_pending:
                    val |= (1 << 26)
                return val
            if off == 0xD08:
                return self.scb.get(0xD08, 0) & 0xFFFFFFFF
            if off == 0xD0C:
                return 0xFA050000 | (self.scb.get(0xD0C, 0) & 0xFFFF)
            return self.scb.get(off, 0) & 0xFFFFFFFF

        if 0x100 <= off < 0xD00:
            return self.nvic.get(off, 0) & 0xFFFFFFFF

        return 0

    def _read_aligned(self, addr):
        if RCC_BASE <= addr < RCC_BASE + 0x400:
            off = addr - RCC_BASE
            return self.rcc.get(off, 0) & 0xFFFFFFFF

        if FLASH_IF_BASE <= addr < FLASH_IF_BASE + 0x400:
            off = addr - FLASH_IF_BASE
            return self.flash_if.get(off, 0) & 0xFFFFFFFF

        if AFIO_BASE <= addr < AFIO_BASE + 0x400:
            off = addr - AFIO_BASE
            return self.afio.get(off, 0) & 0xFFFFFFFF

        for base, state in self.tim.items():
            if base <= addr < base + 0x400:
                return state["regs"].get(addr - base, 0) & 0xFFFFFFFF

        for base, state in self.usart.items():
            if base <= addr < base + 0x400:
                off = addr - base
                if off == 0x00:
                    return 0xC0 | (0x20 if base == USART_BASES[0] and self.worker.rx else 0)
                if off == 0x04:
                    return self.worker.rx.pop(0) if base == USART_BASES[0] and self.worker.rx else 0
                return state["regs"].get(off, 0) & 0xFFFFFFFF

        adc_base = addr & ~0x3ff
        if adc_base in self.adcs:
            adc = self.adcs[adc_base]
            off = addr - adc_base
            if off == 0x4C:
                val = adc.get(0x4C, 0)
                adc[0x00] = adc.get(0x00, 0) & ~0x02
                return val & 0xFFFFFFFF
            return adc.get(off, 0) & 0xFFFFFFFF

        for base, g in self.gpio.items():
            if base <= addr < base + 0x400:
                off = addr - base
                if off == 0x00:
                    return g["crl"] & 0xFFFFFFFF
                if off == 0x04:
                    return g["crh"] & 0xFFFFFFFF
                if off == 0x08:
                    if base == GPIO_BASES[0] and self.worker.button and not (g["crl"] & 3):
                        return (g["odr"] & 0xFFFE) | int(self.worker.button==1)
                    return g["odr"] & 0xFFFF
                if off == 0x0C:
                    return g["odr"] & 0xFFFF
                if off == 0x10:
                    return 0
                if off == 0x14:
                    return 0
                if off == 0x18:
                    return g.get("lckr", 0) & 0xFFFFFFFF
                return 0

        if SCS_BASE <= addr < SCS_BASE + SCS_SIZE:
            return self._read_scs_aligned(addr)

        return None

    def mmio_read(self, addr, size):
        cache = {}
        result = 0
        for i in range(size):
            a = addr + i
            aligned = a & ~3
            if aligned not in cache:
                val = self._read_aligned(aligned)
                if val is None:
                    return None
                cache[aligned] = val & 0xFFFFFFFF
            byte = (cache[aligned] >> ((a & 3) * 8)) & 0xFF
            result |= byte << (8 * i)
        return result

    def _write_gpio(self, base, addr, size, value):
        g = self.gpio[base]
        off = addr - base
        aligned = off & ~3
        bits = size * 8
        width = (1 << bits) - 1
        lane_shift = (off & 3) * 8

        if aligned == 0x00:
            g["crl"] = self._merge_val(g["crl"], off, size, value) & 0xFFFFFFFF
            return

        if aligned == 0x04:
            g["crh"] = self._merge_val(g["crh"], off - 0x04, size, value) & 0xFFFFFFFF
            return

        if aligned == 0x0C:
            new_odr = self._merge_val(g["odr"], off - 0x0C, size, value) & 0xFFFF
            self._set_odr(base, new_odr)
            return

        if aligned == 0x10:
            lane = ((value & width) << lane_shift) & 0xFFFFFFFF
            set_bits = lane & 0xFFFF
            reset_bits = (lane >> 16) & 0xFFFF
            new_odr = ((g["odr"] & ~reset_bits) | set_bits) & 0xFFFF
            self._set_odr(base, new_odr)
            return

        if aligned == 0x14:
            lane = ((value & width) << lane_shift) & 0xFFFFFFFF
            reset_bits = lane & 0xFFFF
            new_odr = g["odr"] & ~reset_bits
            self._set_odr(base, new_odr & 0xFFFF)
            return

        if aligned == 0x18:
            g["lckr"] = self._merge_val(g.get("lckr", 0), off - 0x18, size, value) & 0xFFFFFFFF
            return

    def _write_scs(self, addr, size, value):
        off = addr - SCS_BASE
        aligned = off & ~3

        if aligned == 0x10:
            rel_shift = (off - 0x10) * 8
            bits = size * 8
            width = (1 << bits) - 1
            lane = (value & width) << rel_shift
            lane_mask = width << rel_shift

            old_enable = self.systick_ctrl & 1
            old_ctrl = self.systick_ctrl & 0x7
            new_ctrl = ((old_ctrl & ~(lane_mask & 0x7)) | (lane & 0x7)) & 0x7
            self.systick_ctrl = new_ctrl

            if (new_ctrl & 1) and not old_enable:
                if self.systick_cvr == 0 and (self.systick_rvr & 0xFFFFFF) > 0:
                    self.systick_cvr = self.systick_rvr & 0xFFFFFF
            return

        if aligned == 0x14:
            self.systick_rvr = self._merge_val(self.systick_rvr, off - 0x14, size, value) & 0xFFFFFF
            return

        if aligned == 0x18:
            self.systick_countflag = False
            if self.systick_ctrl & 1:
                self.systick_cvr = self.systick_rvr & 0xFFFFFF
            else:
                self.systick_cvr = 0
            return

        if aligned == 0x1C:
            return

        if aligned >= 0xD00:
            if aligned == 0xD00:
                return
            if aligned == 0xD04:
                if value & (1 << 25):
                    self.systick_pending = False
                if value & (1 << 26):
                    self.systick_pending = True
                return
            self._merge(self.scb, SCS_BASE, addr, size, value)
            return

        if 0x100 <= aligned < 0xD00:
            self._merge(self.nvic, SCS_BASE, addr, size, value)
            return

    def mmio_write(self, addr, size, value):
        if RCC_BASE <= addr < RCC_BASE + 0x400:
            self._merge(self.rcc, RCC_BASE, addr, size, value)
            if ((addr - RCC_BASE) & ~3) == 0x00:
                self.rcc[0x00] = (self.rcc.get(0x00, 0) | 0x00000002) & 0xFFFFFFFF
            return True

        if FLASH_IF_BASE <= addr < FLASH_IF_BASE + 0x400:
            self._merge(self.flash_if, FLASH_IF_BASE, addr, size, value)
            return True

        if AFIO_BASE <= addr < AFIO_BASE + 0x400:
            self._merge(self.afio, AFIO_BASE, addr, size, value)
            return True

        for base, state in self.tim.items():
            if base <= addr < base + 0x400:
                self._merge(state["regs"], base, addr, size, value)
                aligned = (addr - base) & ~3
                if aligned in (0x28, 0x2C, 0x34, 0x38, 0x3C, 0x40):
                    state["regs"][aligned] = state["regs"].get(aligned, 0) & 0xFFFF
                return True

        for base, state in self.usart.items():
            if base <= addr < base + 0x400:
                off = addr - base
                aligned = off & ~3
                if aligned == 0x04:
                    shift = (off & 3) * 8
                    ch = (value >> shift) & 0xFF
                    self.worker.add_uart(ch)
                    return True
                if aligned == 0x00:
                    return True
                self._merge(state["regs"], base, addr, size, value)
                if aligned == 0x08:
                    state["regs"][0x08] = state["regs"].get(0x08, 0) & 0xFFFF
                return True

        adc_base = addr & ~0x3ff
        if adc_base in self.adcs:
            adc = self.adcs[adc_base]
            aligned = (addr - adc_base) & ~3
            old_cr2 = adc.get(0x08, 0)
            self._merge(adc, adc_base, addr, size, value)
            if aligned == 0x08:
                adc[0x08] &= ~0xC  # calibration completes immediately
                new_cr2 = adc.get(0x08, 0)
                if (new_cr2 & (1 << 22)) and not (old_cr2 & (1 << 22)):
                    adc[0x4C] = self.worker.adc_input
                    adc[0x08] &= ~(1 << 22)
                    adc[0x00] = adc.get(0x00, 0) | 0x02
            return True

        for base in self.gpio:
            if base <= addr < base + 0x400:
                self._write_gpio(base, addr, size, value)
                return True

        if SCS_BASE <= addr < SCS_BASE + SCS_SIZE:
            self._write_scs(addr, size, value)
            return True

        return False


class Worker:
    def __init__(self, data, duration_ms):
        self.data = data
        self.duration = duration_ms
        self.uc = None
        self.port_count = 7 if FLASH_SIZE==524288 else 4 if FLASH_SIZE==262144 else 3
        self.periph = None
        self.edges = []
        self.edge_dropped = False
        self.uart = bytearray()
        self.uart_truncated = False
        self.current_ms = 0
        self.state_pc = 0
        self.fault_intr = None
        self.fault_pc = None
        self.in_handler = False
        self.handler_returned = False
        self.handler_cycles = 0
        self.handler_limit = 0

        self._setup()

    def _safe_pc(self):
        if self.uc is None:
            return None
        try:
            pc = self.uc.reg_read(UC_ARM_REG_PC)
            return pc & 0xFFFFFFFE
        except Exception:
            return None

    def _current_main_pc(self):
        if self.state_pc is not None:
            return self.state_pc & 0xFFFFFFFE
        return self._safe_pc()

    def add_edge(self, port, bit, level):
        if len(self.edges) >= 256:
            self.edge_dropped = True
            return
        name = "P%s%d" % (port, bit)
        self.edges.append((self.current_ms, name, int(level)))

    def add_uart(self, byte_value):
        if len(self.uart) < 1024:
            self.uart.append(byte_value & 0xFF)
        else:
            self.uart_truncated = True

    def _setup(self):
        if len(self.data) < 8:
            raise WorkerError("BIN too small for vector table")

        sp = int.from_bytes(self.data[0:4], "little")
        reset_raw = int.from_bytes(self.data[4:8], "little")

        if not SRAM_BASE < sp <= SRAM_BASE + SRAM_SIZE or sp%4:
            raise WorkerError("初始栈指针超出 SRAM")
        if (reset_raw & 1) == 0:
            raise WorkerError("reset vector is not a Thumb address", reset_raw)

        reset_pc = reset_raw & 0xFFFFFFFE
        if not (FLASH_BASE <= reset_pc < FLASH_BASE + FLASH_SIZE):
            raise WorkerError("reset vector outside flash", reset_raw)

        self.state_pc = reset_pc
        self.periph = Peripheral(self)

        mode = UC_MODE_THUMB | MCLASS_MODE
        self.uc = Uc(UC_ARCH_ARM, mode)

        self.uc.mem_map(FLASH_BASE, FLASH_SIZE, UC_PROT_ALL)
        self.uc.mem_write(FLASH_BASE, self.data)
        self.uc.mem_protect(FLASH_BASE, FLASH_SIZE, UC_PROT_READ | UC_PROT_EXEC)

        self.uc.mem_map(SRAM_BASE, SRAM_SIZE, UC_PROT_ALL)

        self.uc.mem_map(SENTINEL, 0x1000, UC_PROT_ALL)
        self.uc.mem_write(SENTINEL, b"\xFE\xE7" * 8)
        self.uc.mem_protect(SENTINEL, 0x1000, UC_PROT_READ | UC_PROT_EXEC)

        self.uc.mem_map(APB_BASE, APB_SIZE, UC_PROT_READ | UC_PROT_WRITE)
        self.uc.mem_map(SCS_BASE, SCS_SIZE, UC_PROT_READ | UC_PROT_WRITE)

        self.uc.reg_write(UC_ARM_REG_SP, sp)
        self.uc.reg_write(UC_ARM_REG_LR, 0xFFFFFFFF)

        self.uc.hook_add(UC_HOOK_MEM_READ, self._mem_read_cb,
                         begin=APB_BASE, end=APB_BASE + APB_SIZE - 1)
        self.uc.hook_add(UC_HOOK_MEM_WRITE, self._mem_write_cb,
                         begin=APB_BASE, end=APB_BASE + APB_SIZE - 1)
        self.uc.hook_add(UC_HOOK_MEM_READ, self._mem_read_cb,
                         begin=SCS_BASE, end=SCS_BASE + SCS_SIZE - 1)
        self.uc.hook_add(UC_HOOK_MEM_WRITE, self._mem_write_cb,
                         begin=SCS_BASE, end=SCS_BASE + SCS_SIZE - 1)
        self.uc.hook_add(UC_HOOK_INTR, self._intr_cb)

    def _mem_read_cb(self, uc, access, address, size, value, user_data):
        if size <= 0 or size > 8:
            return
        val = self.periph.mmio_read(address, size)
        if val is None:
            return
        mask = (1 << (size * 8)) - 1
        data = (val & mask).to_bytes(size, "little")
        uc.mem_write(address, data)

    def _mem_write_cb(self, uc, access, address, size, value, user_data):
        if size <= 0 or size > 8:
            return
        self.periph.mmio_write(address, size, value)

    def _intr_cb(self, uc, intno, user_data):
        self.fault_intr = intno
        self.fault_pc = self._safe_pc()
        try:
            uc.emu_stop()
        except Exception:
            pass

    def _handler_code_cb(self, uc, address, size, user_data):
        if (address & 0xFFFFFFFE) == SENTINEL:
            self.handler_returned = True
            uc.emu_stop()
            return
        self.handler_cycles += 1
        if self.handler_cycles > self.handler_limit:
            uc.emu_stop()

    def _read_reg_by_name(self, name):
        reg = getattr(arm_const, name, None)
        if reg is None:
            return None
        try:
            return self.uc.reg_read(reg)
        except Exception:
            return None

    def _interrupts_masked(self):
        primask = self._read_reg_by_name("UC_ARM_REG_PRIMASK")
        if primask is None:
            cpsr = self._read_reg_by_name("UC_ARM_REG_CPSR")
            if cpsr is not None:
                primask = 1 if (cpsr & 0x80) else 0
            else:
                primask = 0

        if primask & 1:
            return True

        faultmask = self._read_reg_by_name("UC_ARM_REG_FAULTMASK")
        if faultmask is not None and (faultmask & 1):
            return True

        basepri = self._read_reg_by_name("UC_ARM_REG_BASEPRI")
        if basepri is not None:
            basepri &= 0xFF
            if basepri:
                systick_pri = (self.periph.scb.get(0xD20, 0) >> 24) & 0xFF
                if systick_pri >= basepri:
                    return True

        return False

    def _get_systick_vector(self):
        vtor = self.periph.scb.get(0xD08, 0) & 0xFFFFFFFF
        if vtor == 0:
            table = FLASH_BASE
        else:
            table = vtor & 0xFFFFFF80
            if not (FLASH_BASE <= table < FLASH_BASE + FLASH_SIZE or
                    SRAM_BASE <= table < SRAM_BASE + SRAM_SIZE):
                table = FLASH_BASE

        addr = table + 15 * 4
        try:
            raw = self.uc.mem_read(addr, 4)
        except UcError as exc:
            raise WorkerError("unable to read SysTick vector: %s" % (exc,),
                              self._current_main_pc()) from exc

        return int.from_bytes(raw, "little") & 0xFFFFFFFF

    def _call_systick_handler(self):
        vec = self._get_systick_vector()
        if vec in (0, 0xFFFFFFFF) or (vec & 1) == 0:
            raise WorkerError("unsupported SysTick vector", self._current_main_pc())

        handler = vec & 0xFFFFFFFE
        if not (FLASH_BASE <= handler < FLASH_BASE + FLASH_SIZE or
                SRAM_BASE <= handler < SRAM_BASE + SRAM_SIZE):
            raise WorkerError("SysTick vector outside executable memory",
                              self._current_main_pc())

        max_cycles = 8000
        ctx = self.uc.context_save()

        self.periph.systick_pending = False
        self.in_handler = True
        self.handler_returned = False
        self.handler_cycles = 0
        self.handler_limit = max_cycles

        hook = None
        try:
            self.uc.reg_write(UC_ARM_REG_LR, SENTINEL | 1)
            hook = self.uc.hook_add(UC_HOOK_CODE, self._handler_code_cb)

            try:
                self.uc.emu_start(handler | 1, 0, timeout=0, count=max_cycles)
            except UcError as exc:
                pc = self._safe_pc()
                raise WorkerError("fault in SysTick handler: %s" % (exc,), pc) from exc

            if self.fault_intr is not None:
                raise WorkerError("unsupported exception %d in SysTick handler" %
                                  self.fault_intr, self.fault_pc)

            if not self.handler_returned:
                raise WorkerError("SysTick handler did not return within budget",
                                  self._safe_pc())
        finally:
            if hook is not None:
                try:
                    self.uc.hook_del(hook)
                except Exception:
                    pass
            self.in_handler = False
            self.uc.context_restore(ctx)

        return self.handler_cycles

    def _run_main(self, count):
        if count <= 0:
            return

        start = (self.state_pc & 0xFFFFFFFE) | 1
        try:
            self.uc.emu_start(start, 0, timeout=0, count=count)
        except UcError as exc:
            pc = self._safe_pc()
            raise WorkerError("fault: %s" % (exc,), pc) from exc

        if self.fault_intr is not None:
            raise WorkerError("unsupported exception %d" % self.fault_intr,
                              self.fault_pc)

        try:
            self.state_pc = self.uc.reg_read(UC_ARM_REG_PC)
        except Exception:
            self.state_pc = None

    def run(self):
        for ms_index in range(self.duration):
            self.current_ms = ms_index

            handler_cycles = 0
            if self.periph.systick_pending and not self._interrupts_masked():
                handler_cycles = self._call_systick_handler()

            if handler_cycles > 8000:
                raise WorkerError("SysTick handler exceeded per-ms budget",
                                  self._current_main_pc())

            main_count = 8000 - handler_cycles
            if main_count > 0:
                self._run_main(main_count)

            self.periph.advance_systick(8000)

    @staticmethod
    def _escape_bytes(data):
        out = []
        for b in data:
            if b == 0x5C:
                out.append("\\\\")
            elif b == 0x0A:
                out.append("\\n")
            elif b == 0x0D:
                out.append("\\r")
            elif b == 0x09:
                out.append("\\t")
            elif 32 <= b <= 126:
                out.append(chr(b))
            else:
                out.append("\\x%02X" % b)
        return "".join(out)

    def render(self):
        lines = []

        rcc_cr = self.periph.rcc.get(0x00, 0x83) & 0xFFFFFFFF
        lines.append("INFO 已执行 %d ms  /  指令预算 %d  /  HSI 8 MHz  /  RCC_CR 0x%08X" %
                     (self.duration, self.duration * 8000, rcc_cr))
        lines.append("INFO 仅模拟毫秒级 SysTick，未模拟 PLL、DMA、外部中断和精确周期。")

        if self.edge_dropped:
            lines.append("INFO EDGE数量达到上限256，后续变化已丢弃")

        for ms, name, level in self.edges:
            lines.append("EDGE %d %s %d" % (ms, name, level))

        if self.uart:
            text = self._escape_bytes(self.uart)
            if self.uart_truncated:
                text += "...TRUNCATED"
            lines.append("UART " + text)

        for base in self.periph.gpio:
            g = self.periph.gpio[base]
            lines.append("SNAP GPIO%s CRL=0x%08X CRH=0x%08X ODR=0x%04X" %
                         (g["port"],
                          g["crl"] & 0xFFFFFFFF,
                          g["crh"] & 0xFFFFFFFF,
                          g["odr"] & 0xFFFF))

        for base,state in self.periph.tim.items():
            idx = int(state["name"][3:])
            r = self.periph.tim[base]["regs"]
            if not r:
                continue
            if idx in (1,8) and not (r.get(0x44,0) & 0x8000):
                continue
            psc, arr = r.get(0x28, 0), r.get(0x2C, 0)
            lines.append(f"SNAP TIM{idx}  PSC={psc}  ARR={arr}")
            if r.get(0, 0) & 0x71 != 1:
                continue
            for ch in range(4):
                mode = (r.get(0x18 + 4*(ch//2), 0) >> (8*(ch%2))) & 0x73
                if mode != 0x60 or ((r.get(0x20, 0) >> (4*ch)) & 3) != 1:
                    continue
                ccr = r.get(0x34 + 4*ch, 0)
                freq = 8000000 / ((psc+1)*(arr+1))
                duty = 100 * min(1, ccr/(arr+1))
                lines.append(f"PWM TIM{idx}_CH{ch+1}   {freq:.2f} Hz   {duty:.1f}%   CCR={ccr}")
        for idx,adc in enumerate(self.periph.adcs.values(),1):
            if adc:
                lines.append("SNAP ADC%d_IN%d  DR=%d  模拟输入" % (idx,adc.get(0x34,0)&31,adc.get(0x4C,0)))
        for base,state in self.periph.usart.items():
            brr = self.periph.usart[base]["regs"].get(8,0)
            if brr:
                lines.append(f"SNAP {state['name']}  BRR={brr}  {8000000/brr:.0f} Bd")

        return "\n".join(lines) + "\n"


def _write_err(text):
    try:
        sys.stderr.buffer.write((text + "\n").encode("utf-8"))
        sys.stderr.buffer.flush()
    except Exception:
        print(text, file=sys.stderr)


def main(argv):
    global FLASH_SIZE, SRAM_SIZE
    if len(argv) not in (6,8) or argv[1]!="-":
        return 2
    FLASH_SIZE,SRAM_SIZE=int(argv[3]),int(argv[4])
    if (FLASH_SIZE//1024,SRAM_SIZE//1024) not in [(64,20),(128,20),(256,48),(512,64)]:
        return 2
    try:
        duration = int(argv[2], 10)
    except ValueError:
        _write_err("ERROR duration must be an integer in 10..3000")
        return 2

    if duration < 10 or duration > 3000:
        _write_err("ERROR duration out of range 10..3000")
        return 2

    try:
        button = 0
        rx = b""
        if len(argv)==8:
            button, length = int(argv[6]), int(argv[7])
            if button not in (0,1,2) or not 0 <= length <= 128:
                return 2
            rx=sys.stdin.buffer.read(length)
        data = sys.stdin.buffer.read(FLASH_SIZE+1)
    except OSError as exc:
        _write_err("ERROR cannot read BIN: %s" % (exc,))
        return 2

    if len(data) < 8:
        _write_err("ERROR BIN too small for vector table")
        return 1

    if len(data) > FLASH_SIZE:
        _write_err("ERROR BIN too large for flash mapping")
        return 1

    try:
        worker = Worker(data, duration)
        worker.adc_input=max(0,min(4095,int(argv[5])))
        worker.button = button
        worker.rx = bytearray(rx)
        worker.run()
        text = worker.render()
        sys.stdout.buffer.write(text.encode("utf-8"))
        sys.stdout.buffer.flush()
        return 0
    except WorkerError as exc:
        msg = "ERROR " + exc.message
        if exc.pc is not None:
            msg += " PC=0x%08X" % (exc.pc & 0xFFFFFFFF)
        _write_err(msg)
        return 1
    except UcError as exc:
        _write_err("ERROR Unicorn error: %s" % (exc,))
        return 1
    except Exception as exc:
        _write_err("ERROR internal error: %r" % (exc,))
        return 1


if __name__ == "__main__":
    sys.exit(main(sys.argv))
