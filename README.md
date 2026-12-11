# YY-ALICE

YY-ALICE 是一把基于 nRF52840（E73-2G4M08S1C）的 67 键 Alice 键盘。固件支持 USB HID、三个蓝牙配对槽位、Vial 改键、8 颗 RGB 状态灯和 USB DFU。

| 路径 | 内容 |
| --- | --- |
| `firmware/` | 板级固件、矩阵和键位配置、Vial 布局、灯带逻辑 |
| `firmware/patches/` | 对固定版本 RMK 的灯带接口和存储迁移补丁 |
| `bootloader/` | rmk-boot v0.9.0 完整源码和原许可证，基线提交 `a6a5e2c20fba534c52062d4842b79afe71721010` |
| `scripts/` | 获取 RMK 并构建两个镜像 |

## 构建

安装 Git、Rustup 和 ARM GNU 工具链中的 `arm-none-eabi-objcopy`，然后执行：

```sh
rustup toolchain install 1.95.0 --profile minimal --target thumbv7em-none-eabihf
sh scripts/build.sh
```

脚本首次运行时获取 RMK v0.9.0，校验提交并应用本项目补丁。构建会核对 bootloader 生成的 Flash 分区，再把三个文件写到 `firmware/dist/`。

| 文件 | 用途 |
| --- | --- |
| `rmk-boot-nrf52840-v0.9.0.hex` | 首次烧录的 bootloader，起点 `0x00000000` |
| `alice-pcb1.hex` | 首次通过 SWD 烧录的应用，起点 `0x00007000` |
| `alice-pcb1-dfu.bin` | 以后通过 USB DFU 更新的应用 |

## 烧录和更新

新板通过 ST-Link 的 SWD 接口分别写入 bootloader 和应用。在旧的裸机 SWD 固件上安装 bootloader 时，需要先擦除原应用占用的 boot state 页 `0x6000–0x6FFF`。配对和键位存储位于 `0xF8000–0xFFFFF`。[分区、首次安装及 USB 更新说明](firmware/patches/README.md)

已安装 bootloader 的键盘使用 USB 数据线连接电脑，在仓库根目录执行：

```sh
dfu-util -l -d 4c4b:4643
dfu-util -d 4c4b:4643 -a 0 -D firmware/dist/alice-pcb1-dfu.bin -R
```

如果接有多把同型号键盘，使用 `-S` 指定目标设备序列号。更新完成后等键盘重新枚举为 `YY-ALICE`。

## 键位

原 Page Up 和 Page Down 的位置分别是 Fn1 和 Fn2。Fn1 顶排为 F1–F12 和 Delete，`Fn1 + Q/W/E` 切换三个蓝牙配对槽位，`Fn1 + R` 切换优先输出。Fn2 的 `8/9/0/-/=` 分别是上一曲、下一曲、静音、音量减和音量加。底排从左到右为 Ctrl、Alt、Cmd、Space、Space、Ctrl、左、下、右。

板级固件按 MIT 或 Apache-2.0 许可。RMK 和 rmk-boot 各自保留原许可和版权声明。
