//! Windows' XInput read directly, for the log and for telling whether a listed pad is Steam's
//! virtual one (`xinput1_4.dll` loaded by name; the extended capabilities by their ordinal, as
//! SDL reads them).

#![allow(unsafe_code)]

use windows_sys::Win32::System::LibraryLoader::{GetProcAddress, LoadLibraryA};

/// Ordinal of `XInputGetCapabilitiesEx` in `xinput1_4.dll` (undocumented, used by SDL too).
const GET_CAPABILITIES_EX_ORDINAL: usize = 108;
/// Pads XInput has slots for.
pub const SLOTS: u32 = 4;
const ERROR_SUCCESS: u32 = 0;

/// `XINPUT_STATE`.
#[repr(C)]
#[derive(Default)]
struct State {
    packet_number: u32,
    gamepad: [u8; 12],
}

/// `XINPUT_CAPABILITIES_EX`.
#[repr(C)]
#[derive(Default)]
struct CapabilitiesEx {
    capabilities: [u8; 20],
    vendor_id: u16,
    product_id: u16,
    version: u16,
    unk1: u16,
    unk2: u32,
}

type GetState = unsafe extern "system" fn(u32, *mut State) -> u32;
type GetCapabilitiesEx = unsafe extern "system" fn(u32, u32, u32, *mut CapabilitiesEx) -> u32;

/// One XInput slot as it reads now.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct Slot {
    /// A pad answers in the slot.
    pub connected: bool,
    /// The state's packet number (changes when the pad sends something new).
    pub packet: u32,
    /// The pad's USB ids, when the system tells them.
    pub ids: Option<(u16, u16)>,
}

/// The loaded entry points.
pub struct XInput {
    get_state: GetState,
    capabilities_ex: Option<GetCapabilitiesEx>,
}

impl XInput {
    /// Loads XInput; `None` when the system has no `xinput1_4.dll`.
    pub fn load() -> Option<XInput> {
        // SAFETY: NUL-ended names; the module stays loaded for the process's life, so the
        // entry points stay valid; each is cast to its documented signature.
        unsafe {
            let module = LoadLibraryA(c"xinput1_4.dll".as_ptr().cast());
            if module.is_null() {
                return None;
            }
            let get_state = GetProcAddress(module, c"XInputGetState".as_ptr().cast())?;
            let ex = GetProcAddress(module, GET_CAPABILITIES_EX_ORDINAL as *const u8);
            Some(XInput {
                get_state: std::mem::transmute::<unsafe extern "system" fn() -> isize, GetState>(
                    get_state,
                ),
                capabilities_ex: ex.map(|f| {
                    std::mem::transmute::<unsafe extern "system" fn() -> isize, GetCapabilitiesEx>(
                        f,
                    )
                }),
            })
        }
    }

    /// What slot `index` (0..3) reads now.
    pub fn slot(&self, index: u32) -> Slot {
        let mut state = State::default();
        // SAFETY: a zeroed state record of XInput's layout, written by the call.
        let result = unsafe { (self.get_state)(index, &raw mut state) };
        let connected = result == ERROR_SUCCESS;
        let ids = match self.capabilities_ex {
            Some(call) if connected => {
                let mut caps = CapabilitiesEx::default();
                // SAFETY: a record of the extended capabilities' layout, written by the call.
                let r = unsafe { call(1, index, 0, &raw mut caps) };
                (r == ERROR_SUCCESS).then_some((caps.vendor_id, caps.product_id))
            }
            _ => None,
        };
        Slot {
            connected,
            packet: state.packet_number,
            ids,
        }
    }
}

const _: () = assert!(size_of::<State>() == 16);
const _: () = assert!(size_of::<CapabilitiesEx>() == 32);
