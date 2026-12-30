//! Logs "send d" and sends the 'DGSM' message with the car's wear and damage, so that the others'
//! copies of the car are worn as it is (shared body in `net::send_inputs`). Called at step 0x12 of
//! 128. A computer driver's car sends none: its gauges are put back to 0 each step on every machine.
use crate::errors::Refused;
use crate::net::owner::Net;
use crate::net::send_inputs::{Message, send_fields};
use crate::race::owner::Race;

const DAMAGE: Message = Message {
    text: c"send d",
    kind: rc2k_core::net::race::Kind::Damage,
};
pub(super) fn send_damage(race: &Race, net: &Net) -> Result<(), Refused> {
    send_fields(race, net, &DAMAGE)
}
