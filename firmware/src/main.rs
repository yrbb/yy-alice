#![no_std]
#![no_main]

mod strip;

use rmk::macros::rmk_keyboard;

#[rmk_keyboard]
mod keyboard {
    #[Override(chip_init)]
    fn init_board() {
        use embassy_nrf::interrupt::InterruptExt;
        use nrf_sdc::mpsl;
        use static_cell::StaticCell;

        // PCB1 ties VDDH to VDD at 3.3 V. Keep the regulator in LDO mode.
        let mut config = embassy_nrf::config::Config::default();
        config.lfclk_source = embassy_nrf::config::LfclkSource::ExternalXtal;
        // MPSL runs the radio at P0. Keep keyboard interrupts below it.
        let app_priority = embassy_nrf::interrupt::Priority::P3;
        config.gpiote_interrupt_priority = app_priority;
        config.time_interrupt_priority = app_priority;
        let p = embassy_nrf::init(config);
        embassy_nrf::interrupt::USBD.set_priority(app_priority);
        embassy_nrf::interrupt::RNG.set_priority(app_priority);

        // Both Embassy and the radio scheduler use Y1 on XL1/XL2.
        let clock = mpsl::raw::mpsl_clock_lfclk_cfg_t {
            source: mpsl::raw::MPSL_CLOCK_LF_SRC_XTAL as u8,
            rc_ctiv: 0,
            rc_temp_ctiv: 0,
            accuracy_ppm: 250,
            skip_wait_lfclk_started: false,
        };
        let resources =
            mpsl::Peripherals::new(p.RTC0, p.TIMER0, p.TEMP, p.PPI_CH19, p.PPI_CH30, p.PPI_CH31);
        static MPSL: StaticCell<mpsl::MultiprotocolServiceLayer> = StaticCell::new();
        static SESSION: StaticCell<mpsl::SessionMem<1>> = StaticCell::new();
        let mpsl = MPSL.init(defmt::unwrap!(
            mpsl::MultiprotocolServiceLayer::with_timeslots(
                resources,
                Irqs,
                clock,
                SESSION.init(mpsl::SessionMem::new())
            )
        ));
        spawner.spawn(mpsl_task(&*mpsl).unwrap());

        let radio = nrf_sdc::Peripherals::new(
            p.PPI_CH17, p.PPI_CH18, p.PPI_CH20, p.PPI_CH21, p.PPI_CH22, p.PPI_CH23, p.PPI_CH24,
            p.PPI_CH25, p.PPI_CH26, p.PPI_CH27, p.PPI_CH28, p.PPI_CH29,
        );
        let mut rng = embassy_nrf::rng::Rng::new(p.RNG, Irqs);
        // RMK 0.9 unibody controller pool.
        let mut memory = nrf_sdc::Mem::<4696>::new();
        let ble_controller = defmt::unwrap!(build_sdc(radio, &mut rng, &*mpsl, &mut memory));
        let ficr = embassy_nrf::pac::FICR;
        let mut ble_addr = [0u8; 6];
        ble_addr[..4].copy_from_slice(&ficr.deviceid(0).read().to_le_bytes());
        ble_addr[4..].copy_from_slice(&ficr.deviceid(1).read().to_le_bytes()[..2]);
        ble_addr[5] |= 0xc0;

        spawner.spawn(crate::strip::run(p.PWM0, p.P0_06, p.P0_07).unwrap());
    }
}
