use core::future::pending;

use embassy_nrf::gpio::{Input, Pull};
use embassy_nrf::peripherals::{P0_06, P0_07, PWM0};
use embassy_nrf::pwm::{Config, Prescaler, SequencePwm, SingleSequenceMode, SingleSequencer};
use embassy_nrf::Peri;
use embassy_time::{Instant, Timer};
use rmk::core_traits::Runnable;
use rmk::embassy_futures::join::join;
use rmk::embassy_futures::select::{select6, Either6};
use rmk::event::{
    ActionEvent, ChargingStateEvent, ConnectionStatus, ConnectionStatusChangeEvent, ConnectionType,
    EventSubscriber, LayerChangeEvent, LedIndicatorEvent, SubscribableEvent,
};
use rmk::input_device::battery::ChargingStateReader;
use rmk::types::action::Action;
use rmk::types::ble::BleState;
use rmk::types::keycode::{HidKeyCode, KeyCode};

type Pixels = [[u8; 3]; 8]; // RGB, in chain order from bottom to top.

#[embassy_executor::task]
pub async fn run(pwm: Peri<'static, PWM0>, data: Peri<'static, P0_06>, chrg: Peri<'static, P0_07>) {
    let mut config = Config::default();
    config.prescaler = Prescaler::Div1;
    config.max_duty = 20; // 16 MHz / 20 = 800 kbit/s.
    let mut pwm = defmt::unwrap!(SequencePwm::new_1ch(pwm, data, config));
    let pin = Input::new(chrg, Pull::Up);
    let mut lights = Lights {
        charging: pin.is_low(),
        ..Lights::default()
    };
    let mut charger = ChargingStateReader::new(pin, true);
    join(charger.run(), lights.run(&mut pwm)).await;
}

#[derive(Default)]
struct Lights {
    charging: bool,
    function_layer: bool,
    connected_until: u64,
    last_key: Option<u64>,
}

impl Lights {
    async fn run(&mut self, pwm: &mut SequencePwm<'_>) {
        let mut connections = ConnectionStatusChangeEvent::subscriber();
        let mut locks = LedIndicatorEvent::subscriber();
        let mut charges = ChargingStateEvent::subscriber();
        let mut layers = LayerChangeEvent::subscriber();
        let mut actions = ActionEvent::subscriber();
        let mut connection = rmk::state::current_connection_status();
        let mut previous = None;

        loop {
            let now = Instant::now().as_millis();
            let (pixels, next_frame) = self.frame(now, connection);
            if previous != Some(pixels) {
                send_frame(pwm, &pixels).await;
                previous = Some(pixels);
            }
            // A steady display is latched in the LEDs and needs no refresh timer.
            let refresh = async {
                match next_frame {
                    Some(at) => Timer::at(Instant::from_millis(at)).await,
                    None => pending::<()>().await,
                }
            };
            match select6(
                refresh,
                connections.next_event(),
                locks.next_event(),
                charges.next_event(),
                layers.next_event(),
                actions.next_event(),
            )
            .await
            {
                Either6::First(()) | Either6::Third(_) => {}
                Either6::Second(_) => {
                    // Read the current snapshot even if several transport events queued up.
                    let next = rmk::state::current_connection_status();
                    if next.ble != connection.ble {
                        self.connected_until = if next.ble.state == BleState::Connected {
                            Instant::now().as_millis() + 1000
                        } else {
                            0
                        };
                    }
                    connection = next;
                }
                Either6::Fourth(event) => self.charging = event.charging,
                Either6::Fifth(event) => self.function_layer = matches!(event.0, 1 | 2),
                Either6::Sixth(event) => {
                    if typing_press(event) {
                        self.last_key = Some(Instant::now().as_millis());
                    }
                }
            }
        }
    }

    fn frame(&self, now: u64, connection: ConnectionStatus) -> (Pixels, Option<u64>) {
        let mut pixels = [[0; 3]; 8];
        let mut next = None;
        let usb = connection.decide_active() == Some(ConnectionType::Usb);
        if self.function_layer && usb {
            pixels[..3].fill([8, 8, 8]);
        } else if let Some(pixel) = pixels[..3].get_mut(usize::from(connection.ble.profile)) {
            match connection.ble.state {
                BleState::Advertising => {
                    if rmk::ble::waiting_for_new_peer() {
                        let phase = (now % 2000) as u16;
                        pixel[2] = (phase.min(2000 - phase) / 64) as u8;
                        next = Some(now + 64);
                    } else {
                        // Two short flashes followed by a long pause.
                        let phase = now % 1200;
                        let edge = match phase {
                            0..120 => {
                                pixel[2] = 16;
                                120
                            }
                            120..240 => 240,
                            240..360 => {
                                pixel[2] = 16;
                                360
                            }
                            _ => 1200,
                        };
                        next = Some(now + edge - phase);
                    }
                }
                BleState::Connected if self.function_layer || now < self.connected_until => {
                    pixel[1] = 12;
                    if !self.function_layer {
                        next = Some(self.connected_until);
                    }
                }
                _ => {}
            }
        }

        if self.charging {
            pixels[3] = [12, 5, 0];
        }
        if connection.decide_active().is_some()
            && rmk::keyboard::current_led_indicator().caps_lock()
        {
            pixels[4] = [8, 8, 8];
        }

        if let Some(age) = self
            .last_key
            .map(|start| now.saturating_sub(start))
            .filter(|age| *age < 200)
        {
            for (i, pixel) in pixels[5..].iter_mut().enumerate() {
                // Three overlapping pulses peak 50 ms apart, moving up the strip.
                let distance = age.abs_diff(40 + 50 * i as u64);
                let level = (60_u64.saturating_sub(distance) / 4) as u8;
                *pixel = [0, level, level];
            }
            let at = now + (200 - age).min(20);
            next = Some(next.map_or(at, |other| other.min(at)));
        }
        (pixels, next)
    }
}

fn typing_press(event: ActionEvent) -> bool {
    if !event.keyboard_event.pressed {
        return false;
    }
    let key = match event.action {
        Action::Key(KeyCode::Hid(key)) | Action::KeyWithModifier(key, _) => key,
        _ => return false,
    };
    (HidKeyCode::A..=HidKeyCode::Kc0).contains(&key)
        || (HidKeyCode::Minus..=HidKeyCode::Slash).contains(&key)
}

async fn send_frame(pwm: &mut SequencePwm<'_>, pixels: &Pixels) {
    const LOW_BIT: u16 = 0x8000 | 5;
    const HIGH_BIT: u16 = 0x8000 | 14;
    let mut frame = [0x8000; 8 * 24 + 1];
    for (words, &[r, g, b]) in frame[..8 * 24].chunks_exact_mut(24).zip(pixels) {
        for (byte, bits) in [g, r, b].into_iter().zip(words.chunks_exact_mut(8)) {
            for (i, word) in bits.iter_mut().enumerate() {
                *word = if byte & (0x80 >> i) != 0 {
                    HIGH_BIT
                } else {
                    LOW_BIT
                };
            }
        }
    }
    let seq = SingleSequencer::new(pwm, &frame, Default::default());
    defmt::unwrap!(seq.start(SingleSequenceMode::Times(1)));
    // 240 us data followed by a low reset interval. DMA owns the frame until then.
    Timer::after_millis(1).await;
}
