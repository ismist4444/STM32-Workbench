// SPDX-License-Identifier: MIT
#include "stm32f1xx.h"
#include "led.h"

static volatile uint32_t ticks;

void SysTick_Handler(void) {
    ++ticks;
}

int main(void) {
    led_init();
    if (SysTick_Config(SystemCoreClock / 1000U)) {
        for (;;) { __NOP(); }
    }
    uint32_t start = ticks;
    for (;;) {
        if ((uint32_t)(ticks - start) >= LED_TOGGLE_INTERVAL_MS) {
            start += LED_TOGGLE_INTERVAL_MS;
            led_toggle();
        }
    }
}
