# Alice PCB1 的 RMK 状态接口

当前工作区的 RMK 已应用此补丁。重新下载上游源码时，在项目根目录执行以下命令即可恢复同一版本和接口。

```sh
git clone --branch rmk-v0.9.0 https://github.com/rmk-rs/rmk.git rmk
git -C rmk apply ../firmware/patches/rmk-0.9-alice-status.patch
git -C rmk apply ../firmware/patches/rmk-0.9-alice-storage-compat.patch
git -C rmk apply ../firmware/patches/rmk-0.9-alice-fn-layout.patch
```

基线提交为 `986017d901c7609a9a79167686524f014effa68a`。补丁让灯带可以区分空槽等待配对和已有设备回连，读取当前输出和主机锁定状态，并在输出切换时清除旧主机的锁定状态。

存储补丁让 Alice 在存储格式兼容的版本之间复用同一标记。更改存储格式时，需要先迁移数据或有意更新 `firmware/.cargo/config.toml` 中的 `RMK_STORAGE_COMPAT_HASH`。

从旧版的两层键位升级时，固件会一次性更新原 PgUp、PgDn、底排 Alt、Command 和原 Fn 键这五处，并新增 Fn2 层。其他已保存的按键、配对和设置继续使用原数据。

## USB DFU

首次装机通过 SWD 烧录 `dist/rmk-boot-nrf52840-v0.9.0.hex` 和 `dist/alice-pcb1.hex`。Bootloader 位于 `0x00000000`，Alice 应用位于 `0x00007000`，上方 32 KiB 供 RMK 保存配对和键位。

Bootloader 来自 [rmk-boot v0.9.0](https://github.com/rmk-rs/rmk-boot/releases/tag/v0.9.0)（`a6a5e2c20fba534c52062d4842b79afe71721010`）。在该仓库中使用 `cargo +1.95.0 build --locked --release --target thumbv7em-none-eabihf --features nrf52840,embassy-nrf/nfc-pins-as-gpio` 构建。Alice 的列线使用 P0.09，因此 bootloader 和应用都保留 NFC 引脚的 GPIO 配置。

已安装 DFU 的键盘接上 USB 数据线后，在 `firmware` 目录执行以下命令。写完后等待 bootloader 切换固件，直到键盘重新枚举。

```sh
dfu-util -d 4c4b:4643 -a 0 -D dist/alice-pcb1-dfu.bin -R
```

实测 `dfu-util 0.11` 在显示 `Download done` 后，可能因键盘立即复位报 `LIBUSB_ERROR_PIPE`。请等键盘重新枚举，再核对升级版本。

`dist/alice-pcb1-swd-legacy.hex` 是旧的裸机镜像，从地址 `0x0` 烧录会覆盖 bootloader。
