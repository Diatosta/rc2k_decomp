//! One more element of the compound address being built: a data type and its bytes.
//! At most three are added in one go; there is no limit check.

use crate::net::owner::Net;
use rc2k_core::net::address::{Element, Guid};
/// The element of type `data_type` with `data`.
pub(super) fn add_address_element(net: &Net, data_type: &Guid, data: &[u8]) {
    net.link.push_element(Element {
        kind: *data_type,
        data: data.to_vec(),
    });
}

/// No elements.
pub fn clear(net: &Net) {
    net.link.clear_elements();
}

/// The elements added.
pub fn elements(net: &Net) -> Vec<Element> {
    net.link.elements()
}
