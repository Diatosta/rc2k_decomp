//! A connection's DirectPlay address: a compound address of elements (the data type's GUID, the
//! data's size and address), built by the connection's service provider: IPX the provider
//! alone, TCP/IP the provider, the host's address and a port if one is set, any other the
//! provider and DirectPlay's calls made on the receiving thread.

/// An element's bytes.
pub(crate) const ELEMENT_LEN: u32 = 0x18;

#[cfg(test)]
/// Where element `count` goes in the table: no limit.
pub(crate) fn element_at(count: u32) -> u32 {
    count.wrapping_mul(ELEMENT_LEN)
}

/// An element's bytes: the data type's GUID, the data's size, the data's address.
pub fn element(data_type: &[u8; 16], size: u32, data: u32) -> [u8; ELEMENT_LEN as usize] {
    let mut out = [0u8; ELEMENT_LEN as usize];
    out[..16].copy_from_slice(data_type);
    out[16..20].copy_from_slice(&size.to_le_bytes());
    out[20..].copy_from_slice(&data.to_le_bytes());
    out
}

/// A connection's service provider, as the address is built for it.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Provider {
    TcpIp,
    Other,
}

/// The provider: TCP/IP (`is` asked of `TcpIp`), else another.
pub fn provider<E>(mut is: impl FnMut(Provider) -> Result<bool, E>) -> Result<Provider, E> {
    Ok(if is(Provider::TcpIp)? {
        Provider::TcpIp
    } else {
        Provider::Other
    })
}

/// The service provider's element's size (a GUID).
pub const PROVIDER_SIZE: u32 = 0x10;
/// The port's element's size (a word).
pub const PORT_SIZE: u32 = 2;

/// The host's address's element's size: its text and the NUL.
pub fn host_address_size(length: u32) -> u32 {
    length.wrapping_add(1)
}

/// Whether TCP/IP's address has a port element: a port set (not 0).
pub fn has_port(port: u32) -> bool {
    port != 0
}

/// Whether DirectPlay's calls are made on the receiving thread: for a provider that is not
/// TCP/IP.
pub fn posts(provider: Provider) -> bool {
    provider == Provider::Other
}

/// A GUID.
pub type Guid = [u8; 16];

/// A GUID from its text's parts.
const fn guid(d1: u32, d2: u16, d3: u16, d4: [u8; 8]) -> Guid {
    let a = d1.to_le_bytes();
    let b = d2.to_le_bytes();
    let c = d3.to_le_bytes();
    [
        a[0], a[1], a[2], a[3], b[0], b[1], c[0], c[1], d4[0], d4[1], d4[2], d4[3], d4[4], d4[5],
        d4[6], d4[7],
    ]
}

/// TCP/IP's service provider.
pub const SP_TCPIP: Guid = guid(
    0x36E9_5EE0,
    0x8577,
    0x11CF,
    [0x96, 0x0C, 0x00, 0x80, 0xC7, 0x53, 0x4E, 0x82],
);
/// The serial link's service provider.
pub const SP_SERIAL: Guid = guid(
    0x0F1D_6860,
    0x88D9,
    0x11CF,
    [0x9C, 0x4E, 0x00, 0xA0, 0xC9, 0x05, 0x42, 0x5E],
);
/// The modem's service provider.
pub const SP_MODEM: Guid = guid(
    0x44EA_A760,
    0xCB68,
    0x11CF,
    [0x9C, 0x4E, 0x00, 0xA0, 0xC9, 0x05, 0x42, 0x5E],
);

// The element types of an address.
const AID_TOTAL_SIZE: Guid = guid(
    0x1318_F560,
    0x912C,
    0x11D0,
    [0x9D, 0xAA, 0x00, 0xA0, 0xC9, 0x0A, 0x43, 0xCB],
);
/// The element that names the service provider.
pub const AID_SERVICE_PROVIDER: Guid = guid(
    0x07D9_16C0,
    0xE0AF,
    0x11CF,
    [0x9C, 0x4E, 0x00, 0xA0, 0xC9, 0x05, 0x42, 0x5E],
);
/// The element that holds the host's address, as text.
pub const AID_INET: Guid = guid(
    0xC4A5_4DA0,
    0xE0AF,
    0x11CF,
    [0x9C, 0x4E, 0x00, 0xA0, 0xC9, 0x05, 0x42, 0x5E],
);
/// The element that holds the port, a word.
pub const AID_INET_PORT: Guid = guid(
    0xE452_4541,
    0x8EA5,
    0x11D1,
    [0x8A, 0x96, 0x00, 0x60, 0x97, 0xB0, 0x14, 0x11],
);

/// One element of a compound address: the type of its data and the data.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Element {
    pub kind: Guid,
    pub data: Vec<u8>,
}

/// The bytes of an element's header: its type's GUID and the data's size.
const HEADER_LEN: usize = 20;
/// The total-size element's bytes: its header and the total.
const TOTAL_ELEMENT_LEN: usize = HEADER_LEN + 4;

/// A compound address's elements.
pub fn elements(address: &[u8]) -> Vec<Element> {
    let mut out = vec![];
    let mut at = 0;
    while at + HEADER_LEN <= address.len() {
        let Ok(kind) = Guid::try_from(&address[at..at + 16]) else {
            break;
        };
        let Ok(size) = <[u8; 4]>::try_from(&address[at + 16..at + HEADER_LEN]) else {
            break;
        };
        // The length is the address's own word: a sum past the range is no element.
        let Some(next) = (at + HEADER_LEN).checked_add(u32::from_le_bytes(size) as usize) else {
            break;
        };
        let Some(data) = address.get(at + HEADER_LEN..next) else {
            break;
        };
        out.push(Element {
            kind,
            data: data.to_vec(),
        });
        at = next;
    }
    out
}

/// A compound address as DirectPlay lays one out: the total-size element first, then each
/// element as its type's GUID, its data's size and its data.
pub fn compound(parts: &[Element]) -> Vec<u8> {
    let total = TOTAL_ELEMENT_LEN
        + parts
            .iter()
            .map(|p| HEADER_LEN + p.data.len())
            .sum::<usize>();
    let total_element = Element {
        kind: AID_TOTAL_SIZE,
        data: (total as u32).to_le_bytes().to_vec(),
    };
    let mut bytes = Vec::with_capacity(total);
    for part in std::iter::once(&total_element).chain(parts) {
        bytes.extend(part.kind);
        bytes.extend((part.data.len() as u32).to_le_bytes());
        bytes.extend(&part.data);
    }
    bytes
}

/// The part of an address that its total-size element says is the address (at most
/// `ADDRESS_MOST` bytes, at least the total-size element itself): `raw` cut to it.
pub fn trimmed(raw: &[u8]) -> &[u8] {
    let total = raw
        .get(HEADER_LEN..TOTAL_ELEMENT_LEN)
        .map_or(0, |b| u32::from_le_bytes([b[0], b[1], b[2], b[3]]) as usize);
    &raw[..total.clamp(TOTAL_ELEMENT_LEN, ADDRESS_MOST).min(raw.len())]
}

/// The most an address may say its size is.
const ADDRESS_MOST: usize = 4096;

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn element_bytes_and_providers() {
        assert_eq!(element_at(2), 0x30);
        let e = element(&[7; 16], 0x10, 0x1234_5678);
        assert_eq!(&e[..16], &[7; 16]);
        assert_eq!(&e[16..], &[0x10, 0, 0, 0, 0x78, 0x56, 0x34, 0x12]);
        let mut asked = vec![];
        let tcp = provider(|p| -> Result<bool, ()> {
            asked.push(p);
            Ok(p == Provider::TcpIp)
        });
        assert_eq!(tcp, Ok(Provider::TcpIp));
        assert_eq!(asked, [Provider::TcpIp]);
        assert_eq!(provider(|_| Ok::<_, ()>(true)), Ok(Provider::TcpIp));
        assert_eq!(provider(|_| Ok::<_, ()>(false)), Ok(Provider::Other));
        assert!(posts(Provider::Other) && !posts(Provider::TcpIp));
        assert_eq!(host_address_size(9), 10);
        assert!(has_port(1) && !has_port(0));
    }

    fn element_of(kind: Guid, data: &[u8]) -> Element {
        Element {
            kind,
            data: data.to_vec(),
        }
    }

    /// Guards the compound address's bytes: the total-size element first (its GUID, 4, the
    /// total), then each element as its data type's GUID, its size and its data.
    #[test]
    fn a_compound_address_has_its_bytes() {
        let tcp_ip: Vec<u8> = vec![
            0xE0, 0x5E, 0xE9, 0x36, 0x77, 0x85, 0xCF, 0x11, 0x96, 0x0C, 0x00, 0x80, 0xC7, 0x53,
            0x4E, 0x82,
        ];
        assert_eq!(tcp_ip, SP_TCPIP);
        let address = compound(&[
            element_of(AID_SERVICE_PROVIDER, &SP_TCPIP),
            element_of(AID_INET, b"127.0.0.1\0"),
            element_of(AID_INET_PORT, &47624u16.to_le_bytes()),
        ]);
        let wire = |kind: [u8; 16], data: &[u8]| {
            [
                kind.to_vec(),
                (data.len() as u32).to_le_bytes().to_vec(),
                data.to_vec(),
            ]
            .concat()
        };
        let total = 24 + (20 + 16) + (20 + 10) + (20 + 2);
        let expected = [
            // DPAID_TotalSize
            wire(
                [
                    0x60, 0xF5, 0x18, 0x13, 0x2C, 0x91, 0xD0, 0x11, 0x9D, 0xAA, 0x00, 0xA0, 0xC9,
                    0x0A, 0x43, 0xCB,
                ],
                &(total as u32).to_le_bytes(),
            ),
            // DPAID_ServiceProvider
            wire(
                [
                    0xC0, 0x16, 0xD9, 0x07, 0xAF, 0xE0, 0xCF, 0x11, 0x9C, 0x4E, 0x00, 0xA0, 0xC9,
                    0x05, 0x42, 0x5E,
                ],
                &tcp_ip,
            ),
            // DPAID_INet
            wire(
                [
                    0xA0, 0x4D, 0xA5, 0xC4, 0xAF, 0xE0, 0xCF, 0x11, 0x9C, 0x4E, 0x00, 0xA0, 0xC9,
                    0x05, 0x42, 0x5E,
                ],
                b"127.0.0.1\0",
            ),
            // DPAID_INetPort
            wire(
                [
                    0x41, 0x45, 0x52, 0xE4, 0xA5, 0x8E, 0xD1, 0x11, 0x8A, 0x96, 0x00, 0x60, 0x97,
                    0xB0, 0x14, 0x11,
                ],
                &[0x08, 0xBA],
            ),
        ]
        .concat();
        assert_eq!(address, expected);
        let parts = elements(&address);
        assert_eq!(parts.len(), 4);
        assert_eq!(parts[2].data, b"127.0.0.1\0");
        assert_eq!(trimmed(&address), &address[..]);
    }

    /// The serial and modem providers' GUIDs.
    #[test]
    fn the_other_providers_have_their_guids() {
        assert_eq!(
            SP_SERIAL,
            [
                0x60, 0x68, 0x1D, 0x0F, 0xD9, 0x88, 0xCF, 0x11, 0x9C, 0x4E, 0x00, 0xA0, 0xC9, 0x05,
                0x42, 0x5E
            ]
        );
        assert_eq!(
            SP_MODEM,
            [
                0x60, 0xA7, 0xEA, 0x44, 0x68, 0xCB, 0xCF, 0x11, 0x9C, 0x4E, 0x00, 0xA0, 0xC9, 0x05,
                0x42, 0x5E
            ]
        );
    }

    /// An element whose length is past the range ends the list (on a 32-bit system the sum
    /// would wrap), the elements before it are kept.
    #[test]
    fn an_address_element_with_a_huge_length_ends_the_list() {
        let mut address = compound(&[element_of(AID_SERVICE_PROVIDER, &SP_TCPIP)]);
        let whole = elements(&address);
        assert!(whole.len() >= 2);
        address.extend([7u8; 16]);
        address.extend(u32::MAX.to_le_bytes());
        address.extend([0u8; 8]);
        assert_eq!(elements(&address), whole);
    }

    /// An address is cut to the size its first element says, within the limits.
    #[test]
    fn an_address_is_cut_to_its_total() {
        let mut address = compound(&[element_of(AID_INET, b"a\0")]);
        let size = address.len();
        address.extend([9u8; 40]);
        assert_eq!(trimmed(&address).len(), size);
        assert_eq!(trimmed(&[0u8; 30]).len(), 24);
        assert_eq!(trimmed(&[0u8; 10]).len(), 10);
    }
}
