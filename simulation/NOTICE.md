# 软件仿真运行环境

worker.py 使用 Unicorn 2.1.4 的 Python 绑定，按 GPL v2 发布。见同目录 COPYING。绿色包附带对应版本 unicorn-source.zip，包含引擎源码、绑定及其构建说明。仿真在独立进程运行，输入为已校验固件字节和仿真参数，输出为文本事件。

- [Unicorn 2.1.4](https://pypi.org/project/unicorn/2.1.4/) 的 Windows x64 Python wheel。保留 unicorn 和 dist-info 以及 [对应源码](https://github.com/unicorn-engine/unicorn/tree/2.1.4)。
- [Python 3.12.10 Windows embeddable x64](https://www.python.org/ftp/python/3.12.10/python-3.12.10-embed-amd64.zip) 解压到 simulation，许可见 LICENSE.txt。
- [FreeRTOS Kernel V11.2.0](https://github.com/FreeRTOS/FreeRTOS-Kernel/tree/V11.2.0) 用于独立工程模板，保留 templates/FreeRTOS/LICENSE.md 与源文件版权声明。只使用 Cortex-M3 GCC 端口与 heap_4。

源代码包不含二进制运行环境。可从绿色包复制 simulation 到 exe 同级目录，或按上面的版本解压依赖。内核源文件在 templates/FreeRTOS。

## 本次下载的 SHA-256

- kernel.zip  faeabe1e7443208d83232870a6072ec72982ddd219a8dfa74eda8c1eadb97819
- python.zip  4acbed6dd1c744b0376e3b1cf57ce906f9dc9e95e68824584c8099a63025a3c3
- unicorn-2.1.4-cp37-abi3-win_amd64.whl  d7107500c64ce5c168fbff6bef9485b5db1350050036f4cea568650cf8bdbdf5
- unicorn-source.zip  787a4b46ad5df58f1eec11343c55b163779df32dbe9e7d9d0f99967f34a1ff79
