// SPDX-License-Identifier: MIT
#include "stm32f1xx.h"
#include "led.h"

void led_init(void) {
    RCC->APB2ENR |= RCC_APB2ENR_IOPCEN;
    GPIOC->BSRR = 1u << 13;
    GPIOC->CRH = (GPIOC->CRH & ~(15u << 20)) | (2u << 20);
}

void led_toggle(void) {
    GPIOC->ODR ^= 1u << 13;
}
