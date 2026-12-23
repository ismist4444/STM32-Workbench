#include "stm32f1xx.h"
#include "FreeRTOS.h"
#include "task.h"

volatile uint32_t fast_count = 0U;
volatile uint32_t slow_count = 0U;

static void fast_task(void *pvParameters)
{
    (void)pvParameters;

    for (;;)
    {
        fast_count++;
        vTaskDelay(pdMS_TO_TICKS(100));
    }
}

static void slow_task(void *pvParameters)
{
    (void)pvParameters;

    for (;;)
    {
        slow_count++;

        /* PC13 开漏输出：BSRR 释放为高，BRR 拉低，每 500 ms 翻转一次 */
        if ((GPIOC->ODR & (1UL << 13)) != 0UL)
        {
            GPIOC->BRR = (1UL << 13);
        }
        else
        {
            GPIOC->BSRR = (1UL << 13);
        }

        vTaskDelay(pdMS_TO_TICKS(500));
    }
}

int main(void)
{
    /* 使能 GPIOC 时钟 */
    RCC->APB2ENR |= RCC_APB2ENR_IOPCEN;
    (void)RCC->APB2ENR;

    /* PC13 配置为通用开漏输出，最大输出速度 2 MHz */
    GPIOC->CRH &= ~(0xFUL << 20);
    GPIOC->CRH |= (0x6UL << 20);

    /* 初始释放 PC13（开漏输出高阻，由外部上拉拉高） */
    GPIOC->BSRR = (1UL << 13);

    if (xTaskCreate(fast_task, "fast", 128U, NULL, 2U, NULL) != pdPASS)
    {
        __disable_irq();
        for (;;) { }
    }

    if (xTaskCreate(slow_task, "slow", 128U, NULL, 1U, NULL) != pdPASS)
    {
        __disable_irq();
        for (;;) { }
    }

    vTaskStartScheduler();

    /* 只有堆不足导致调度器无法启动时才会执行到这里 */
    for (;;) { }
}
