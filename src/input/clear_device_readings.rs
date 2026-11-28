//! A device's state copies (`axes`, `buttons`) and
//! readings 0, its `bits` reading 0xE00 (the hat centred).

use crate::input::store::Device;
use rc2k_core::input::devices::Readings;

/// See the header.
pub(super) fn clear_device_readings(device: &mut Device) {
    device.record.axes = [0; 3];
    device.record.buttons = 0;
    device.link.set_readings(Readings::CLEARED);
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::input::store::DeviceSlot;

    /// The state copies, the readings and the bits are cleared; the rest of the record is as it
    /// was.
    #[test]
    fn clears_the_original_places() {
        let slot = DeviceSlot::new(2);
        let mut device = slot.lock();
        device.record.axes = [1, 2, 3];
        device.record.buttons = 9;
        device.record.strength = 33;
        device.link.set_readings(Readings {
            steering: 4,
            brake: 5,
            throttle: 6,
            bits: 7,
        });
        clear_device_readings(&mut device);
        assert_eq!(device.record.axes, [0; 3]);
        assert_eq!(device.record.buttons, 0);
        assert_eq!(device.record.strength, 33);
        assert_eq!(device.record.controller, 2);
        assert_eq!(device.link.readings(), Readings::CLEARED);
    }
}
