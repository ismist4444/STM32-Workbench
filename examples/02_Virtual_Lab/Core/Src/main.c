#include <stm32f1xx.h>

volatile uint32_t ms;
void SysTick_Handler(void) { ms++; }

static void tx(char c) {
  while (!(USART1->SR & USART_SR_TXE)) {}
  USART1->DR = (uint8_t)c;
}
static void send(const char *s) {
  while (*s) tx(*s++);
}



static uint16_t adc_read(void) {
  uint32_t t;
  ADC1->CR2 |= ADC_CR2_ADON;                     // 上电
  for (t = 0; t < 800; t++) __NOP();             // 稳定延时
  ADC1->CR2 |= ADC_CR2_RSTCAL;                   // 复位校准
  t = 100000; while ((ADC1->CR2 & ADC_CR2_RSTCAL) && --t) {}
  ADC1->CR2 |= ADC_CR2_CAL;                      // 校准
  t = 100000; while ((ADC1->CR2 & ADC_CR2_CAL) && --t) {}
  ADC1->CR2 |= ADC_CR2_EXTSEL | ADC_CR2_EXTTRIG;
  ADC1->CR2 |= ADC_CR2_SWSTART; // 软件启动单次转换
  t = 100000; while (!(ADC1->SR & ADC_SR_EOC) && --t) {}
  if (!t) return 0xFFFF;
  return (uint16_t)ADC1->DR;
}

int main(void) {
  RCC->CR |= RCC_CR_HSION;                       // HSI 8MHz
  while (!(RCC->CR & RCC_CR_HSIRDY)) {}
  RCC->APB2ENR |= RCC_APB2ENR_IOPAEN | RCC_APB2ENR_IOPCEN |
                  RCC_APB2ENR_ADC1EN | RCC_APB2ENR_USART1EN;

  GPIOA->CRL = (GPIOA->CRL & ~(0xFu << 0)) | (0x8u << 0); // PA0 上拉输入
  GPIOA->ODR |= GPIO_ODR_ODR0;
  GPIOA->CRL &= ~(0xFu << 4);                   // PA1 模拟输入
  GPIOA->CRH = (GPIOA->CRH & ~(0xFFu << 4)) | (0xBu << 4) | (0x4u << 8); // PA9 TX PA10 RX

  GPIOC->CRH = (GPIOC->CRH & ~(0xFu << 20)) | (0x6u << 20); // PC13 开漏 2MHz
  GPIOC->BSRR = GPIO_BSRR_BS13;                 // LED 熄灭

  USART1->BRR = 833;                            // 9600 @8MHz
  USART1->CR1 = USART_CR1_UE | USART_CR1_TE | USART_CR1_RE;

  ADC1->SQR3 = 1;                               // 规则通道1(PA1)
  ADC1->SMPR2 = (ADC1->SMPR2 & ~(7u << 3)) | (7u << 3);

  SysTick->LOAD = 8000 - 1;                     // 1ms
  SysTick->VAL = 0;
  SysTick->CTRL = SysTick_CTRL_CLKSOURCE_Msk | SysTick_CTRL_TICKINT_Msk |
                  SysTick_CTRL_ENABLE_Msk;

  int fast = ((GPIOA->IDR & GPIO_IDR_IDR0) == 0); // 按键低有效
  uint16_t v = adc_read();
  send(fast ? "FAST\r\n" : "SLOW\r\n");
  send(v==0xFFFF ? "ADC ERROR\r\n" : v > 2048 ? "H\r\n" : "L\r\n");

  uint32_t last = ms, poll_ms = ms;
  for (;;) {
    if (ms == poll_ms) continue;
    poll_ms = ms;
    if (USART1->SR & USART_SR_RXNE) tx((char)USART1->DR); // 回显
    uint32_t iv = ((GPIOA->IDR & GPIO_IDR_IDR0) == 0) ? 100 : 500;
    if ((uint32_t)(ms - last) >= iv) {
      last = ms;
      if (GPIOC->ODR & GPIO_ODR_ODR13) GPIOC->BRR = GPIO_BRR_BR13; // 亮
      else GPIOC->BSRR = GPIO_BSRR_BS13;                          // 灭
    }
  }
}
