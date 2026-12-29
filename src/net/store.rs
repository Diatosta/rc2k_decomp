//! The network's variables, typed: `NetShared` (what the receiving thread really shares with
//! the game's thread: a few flags and counters and the players' blocks), `Button`
//! (`menu::net_screens::draw_button`'s) and `NetMain`'s records (the item edited, this machine's
//! settings, the address being built, the session joined, the lobby's chat and `LobbyValues`),
//! which only the game's thread reaches.
//!
//! The receiving thread's reach, field by field:
//! - It writes, the game thread reads: `NetShared::receive_done`, `ReceiverState::receiving`,
//!   `posted_result`, `posted_answered`, `NetShared::all_raced`, `race_over`, `sync_first`,
//!   `stage_item` (a host made), `own` (the host bit), the players' blocks, and with a lost
//!   session (`destroy_connection`) the `Link`'s objects and lists.
//! - The game thread writes, the receiving thread reads: `ReceiverState::posting`,
//!   `posted_call`, `NetShared::event`; and the `Link`'s `host_name`, `session_desc`,
//!   `send_to`, `dplay`.
//! - Both write: `ReceiverState::round` (the lobby counts it up, a joiner takes the host's),
//!   `round_unknown`, `synced`.
//! - The network game's on / off, this machine's player and the players' count are
//!   `Net::race_slot` (`rc2k_core::net::net_race`), read by the drawing threads too (lights, HUD
//!   icons).
//! - Game thread only (`NetMain`): everything else, among it the chat's lines and `LobbyValues`.

use std::cell::{Cell, Ref, RefCell, RefMut};
use std::sync::Mutex;

use crate::memory::plain_buffer::PlainBuffer;
use crate::memory::session::{Byte, Flag, with_runs};
use crate::net::shared_bytes::SharedBytes;
use crate::net::shared_event::SharedEvent;
use crate::net::shared_id::SharedId;
use rc2k_core::net::error::NetError;
use rc2k_core::net::ids::PlayerId;
use rc2k_core::net::inbox::Inbox;
use rc2k_core::net::players::State;
use rc2k_core::net::record::{self, Record};
use rc2k_core::net::screens::LinkMode;

/// The game's application GUID: never written.
pub const APP_GUID: [u8; 16] = with_runs::<16>(&[
    (0, b"\x80\xb0\xfa\xb5W\x09\xd1\x11\x91\xc0"),
    (11, b"\xc0\xf0\x1a\x9f\xb3"),
]);

/// "susanivanovafanclub", the host's group's name; never written.
pub(super) const GROUP_NAME: [u8; 20] = with_runs::<20>(&[(0, b"susanivanovafanclub")]);

/// A player's bytes of player data (`own` is this machine's record): +0 the state bits (1 ready,
/// 2 waiting, 4 racing, 0x10 the host), +2 the car's colours, +3 the nationality, +4 the stage, +5 its
/// direction, +6 the race number, +7 a random number, then the race's time, the total and the car as
/// little-endian dwords (`rc2k_core::net::record`).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerRecord([u8; record::LEN]);

impl PlayerRecord {
    pub const fn zero() -> Self {
        Self([0; record::LEN])
    }

    /// The player's state.
    pub fn state(&self) -> State {
        State::from_byte(self.0[record::STATE])
    }

    pub fn set_state(&mut self, state: State) {
        self.0[record::STATE] = state.byte();
    }

    /// The record as a value.
    pub fn get(&self) -> Record {
        Record::from_bytes(&self.0)
    }

    /// The record's bytes, as the player's data.
    pub fn bytes(&self) -> [u8; record::LEN] {
        self.0
    }

    /// The record's first `data.len()` bytes (at most the record's) set from `data`.
    pub fn set_bytes(&mut self, data: &[u8]) {
        let n = data.len().min(record::LEN);
        self.0[..n].copy_from_slice(&data[..n]);
    }

    /// The car's number.
    pub fn car(&self) -> u32 {
        self.get().car
    }

    pub fn set_car(&mut self, car: u32) {
        self.0[record::CAR..].copy_from_slice(&car.to_le_bytes());
    }

    /// One of the record's bytes (`record::COLOURS` ..).
    pub fn byte(&self, index: usize) -> u8 {
        self.0[index]
    }

    pub fn set_byte(&mut self, index: usize, value: u8) {
        self.0[index] = value;
    }

    /// The race's time.
    pub fn race_time(&self) -> u32 {
        u32::from_le_bytes([self.0[8], self.0[9], self.0[10], self.0[11]])
    }

    pub fn set_race_time(&mut self, value: u32) {
        self.0[8..12].copy_from_slice(&value.to_le_bytes());
    }

    /// The total.
    pub fn total(&self) -> u32 {
        u32::from_le_bytes([self.0[12], self.0[13], self.0[14], self.0[15]])
    }

    pub fn set_total(&mut self, value: u32) {
        self.0[12..record::CAR].copy_from_slice(&value.to_le_bytes());
    }
}

/// A player's record where the game's thread and the receiving thread both reach it: behind a
/// lock, taken for one call at a time (every method hands back a copy).
pub struct SharedRecord(std::sync::Mutex<PlayerRecord>);

impl SharedRecord {
    pub const fn zero() -> Self {
        Self(std::sync::Mutex::new(PlayerRecord::zero()))
    }

    /// A copy of the record.
    pub fn get(&self) -> PlayerRecord {
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The record replaced.
    pub fn set(&self, value: PlayerRecord) {
        *self
            .0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = value;
    }

    /// The record changed by `change`, under the lock: `change` must not reach this record.
    pub fn update(&self, change: impl FnOnce(&mut PlayerRecord)) {
        change(
            &mut self
                .0
                .lock()
                .unwrap_or_else(std::sync::PoisonError::into_inner),
        );
    }

    /// The player's state.
    pub fn state(&self) -> State {
        self.get().state()
    }

    pub fn set_state(&self, state: State) {
        self.update(|r| r.set_state(state));
    }

    /// The record's bytes, as the player's data.
    pub fn bytes(&self) -> [u8; record::LEN] {
        self.get().bytes()
    }

    /// The record's first `data.len()` bytes (at most the record's) set from `data`.
    pub fn set_bytes(&self, data: &[u8]) {
        self.update(|r| r.set_bytes(data));
    }
}

/// A player's block: name, id and record, which the receiving thread reads as it handles a
/// message and the game's thread rewrites with the listing of the players (under the roster's
/// lock). The messages themselves wait in the player's `Inbox`, behind the received messages'
/// lock.
pub struct PlayerBlock {
    /// The player's name.
    pub name: SharedBytes<32>,
    /// Its id (none: no player listed in this block).
    pub id: SharedId<PlayerId>,
    /// Its record.
    pub record: SharedRecord,
}

impl PlayerBlock {
    pub const fn zero() -> Self {
        Self {
            name: SharedBytes::new([0; 32]),
            id: SharedId::none(),
            record: SharedRecord::zero(),
        }
    }

    /// Everything of the block, as a value.
    pub fn view(&self) -> PlayerView {
        PlayerView {
            name: self.name.read(),
            id: self.id.get(),
            record: self.record.get(),
        }
    }

    /// This block's contents and `other`'s exchanged.
    pub fn swap_with(&self, other: &Self) {
        self.name.swap_with(&other.name);
        let id = self.id.get();
        self.id.put(other.id.get());
        other.id.put(id);
        let record = self.record.get();
        self.record.set(other.record.get());
        other.record.set(record);
    }
}

/// A player's name, id and record as values (the lobby's sorted table).
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub struct PlayerView {
    pub name: [u8; 32],
    /// The player's id (none sorts before any).
    pub id: Option<PlayerId>,
    pub record: PlayerRecord,
}

impl PlayerView {
    /// The name up to its first NUL (or all of it).
    pub fn name_text(&self) -> &[u8] {
        let n = self.name.iter().position(|&c| c == 0).unwrap_or(32);
        &self.name[..n]
    }
}

/// The players' inboxes: one per block, under one lock.
pub struct Inboxes(std::sync::LazyLock<std::sync::Mutex<[Inbox; 8]>>);

impl Inboxes {
    pub const fn new() -> Self {
        Self(std::sync::LazyLock::new(|| {
            std::sync::Mutex::new(std::array::from_fn(|_| Inbox {
                count: 0,
                records: vec![0; rc2k_core::net::inbox::RECORDS_LEN],
                oldest: 0,
                newest: 0,
                time: 0,
            }))
        }))
    }

    /// Takes the lock; it is given back when the guard is dropped.
    pub fn lock(&self) -> std::sync::MutexGuard<'_, [Inbox; 8]> {
        self.0
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }
}

/// Player `n`'s inbox among the locked ones; a number of 8 or more is refused.
pub(super) fn inbox_of(
    inboxes: &mut [Inbox; 8],
    n: u32,
) -> Result<&mut Inbox, crate::errors::BadInput> {
    inboxes
        .get_mut(n as usize)
        .ok_or(crate::errors::BadInput("a player number of 8 or more"))
}

/// The texts an edit works on: the settings' machine name, host address and players' count,
/// and the chat's input line.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum EditedText {
    MachineName = 1,
    HostAddress = 2,
    MostPlayers = 3,
    ChatInput = 4,
}

impl EditedText {
    /// The text's buffer.
    pub fn text(
        self,
        net: &crate::net::owner::Net,
    ) -> &crate::memory::plain_buffer::PlainBuffer<64> {
        match self {
            EditedText::MachineName => &net.setup().machine_name,
            EditedText::HostAddress => &net.setup().host_address,
            EditedText::MostPlayers => &net.settings().most_players_text,
            EditedText::ChatInput => &net.lobby().chat_input,
        }
    }
}

/// Which text an edit works on (none: nothing is edited).
pub struct EditedTextCell(crate::memory::session::Plain<Option<EditedText>>);

impl EditedTextCell {
    pub const fn new() -> Self {
        Self(crate::memory::session::Plain::new(None))
    }

    pub fn get(&self) -> Option<EditedText> {
        self.0.get()
    }

    pub fn set(&self, text: EditedText) {
        self.0.set(Some(text));
    }
}

/// What the screen's text edit works on: the item edited, which text, how wide it may be, its
/// font, and the text as it was before the edit (put back by Escape). The network settings and
/// the lobby each have their own.
pub struct Editing {
    /// The text of the item edited (none: nothing is edited).
    pub edit_text: EditedTextCell,
    /// The item edited and the widest the text may be (`EditValues`).
    pub values: RefCell<EditValues>,
    /// The font the edited text is measured with.
    pub edit_font: crate::gfx::typefaces::FontCell,
    /// The edited text as it was before the edit, put back by Escape.
    pub text_before_edit: PlainBuffer<64>,
}

/// What a text edit keeps as plain values.
#[derive(Clone, rc2k_derive::PlainRecord)]
pub struct EditValues {
    /// The item edited (none: nothing is edited).
    pub edited: Option<u32>,
    /// The widest the edited text may be.
    pub edit_width: u32,
}

impl Editing {
    /// The edit's values, to read: no write borrow may be held.
    pub fn vals(&self) -> Ref<'_, EditValues> {
        self.values.borrow()
    }

    /// The edit's values, to write: no other borrow may be held.
    pub fn vals_mut(&self) -> RefMut<'_, EditValues> {
        self.values.borrow_mut()
    }

    pub const fn new() -> Self {
        Self {
            edit_text: EditedTextCell::new(),
            values: RefCell::new(EditValues {
                edited: None,
                edit_width: 0,
            }),
            // 0 in the image: the first font's number; read only once an edit has set it.
            edit_font: crate::gfx::typefaces::FontCell::new(
                crate::gfx::typefaces::FontId::numbered(0),
            ),
            text_before_edit: PlainBuffer::new([0; 64]),
        }
    }
}

/// The network settings screen's state, the game thread's.
pub struct SettingsScreen {
    /// The setting being edited.
    pub edit: Editing,
    /// The players' count as text while it is edited.
    pub most_players_text: PlainBuffer<64>,
    /// The saved connection's name.
    pub saved_name: PlainBuffer<64>,
}

impl SettingsScreen {
    pub const fn new() -> Self {
        Self {
            edit: Editing::new(),
            most_players_text: PlainBuffer::new([0; 64]),
            saved_name: PlainBuffer::new([0; 64]),
        }
    }
}

/// The sessions list screen's state, the game thread's.
pub struct SessionsScreen {
    /// The sessions' plain values (`SessionsValues`).
    pub values: RefCell<SessionsValues>,
}

/// The sessions list's plain values.
#[derive(Clone, rc2k_derive::PlainRecord)]
pub struct SessionsValues {
    /// The time of the sessions' last listing.
    pub listed_at: u32,
}

impl SessionsScreen {
    /// The values, to read: no write borrow may be held.
    pub fn vals(&self) -> Ref<'_, SessionsValues> {
        self.values.borrow()
    }

    /// The values, to write: no other borrow may be held.
    pub fn vals_mut(&self) -> RefMut<'_, SessionsValues> {
        self.values.borrow_mut()
    }

    pub const fn new() -> Self {
        Self {
            values: RefCell::new(SessionsValues { listed_at: 0 }),
        }
    }
}

/// The four values of the game's own in a hosted session's description: a fixed mark (the
/// second's bit 0 says the session is this game's). Nobody types them and nothing compares them
/// as a password.
pub const SESSION_MARK: [u32; 4] = [0x17, 1, 0, 0];

/// This machine's network settings and name: the fields kept in the options file and the
/// player's name.
pub struct SetupVars {
    /// This player's name.
    pub player_name: PlainBuffer<32>,
    /// The machine's name (kept in `var\ral.dat`).
    pub machine_name: PlainBuffer<64>,
    /// The host's address (TCP/IP), kept.
    pub host_address: PlainBuffer<64>,
    /// The most players a hosted session takes and the TCP/IP port (`SetupValues`).
    pub values: RefCell<SetupValues>,
    /// The saved connection's GUID (kept).
    pub saved_connection: PlainBuffer<16>,
}

/// This machine's kept network settings.
#[derive(Clone, rc2k_derive::PlainRecord)]
pub struct SetupValues {
    /// The most players a hosted session takes (kept).
    pub most_players: u32,
    /// The TCP/IP port (the `inetport` setting, kept).
    pub port: u32,
}

impl SetupVars {
    /// The kept settings, to read: no write borrow may be held.
    pub fn vals(&self) -> Ref<'_, SetupValues> {
        self.values.borrow()
    }

    /// The kept settings, to write: no other borrow may be held.
    pub fn vals_mut(&self) -> RefMut<'_, SetupValues> {
        self.values.borrow_mut()
    }

    pub const fn new() -> Self {
        Self {
            player_name: PlainBuffer::new([0; 32]),
            machine_name: PlainBuffer::new([0; 64]),
            host_address: PlainBuffer::new([0; 64]),
            values: RefCell::new(SetupValues {
                most_players: 0x8,
                port: 0,
            }),
            saved_connection: PlainBuffer::new([0; 16]),
        }
    }
}

/// The session joined, the game thread's.
pub struct JoinedVars {
    /// The joined session's GUID.
    pub joined: PlainBuffer<16>,
}

impl JoinedVars {
    pub const fn new() -> Self {
        Self {
            joined: PlainBuffer::new([0; 16]),
        }
    }
}

/// The lobby screen's state, the game thread's.
pub struct LobbyScreen {
    /// The chat message being edited.
    pub edit: Editing,
    /// What this player types into the chat.
    pub chat_input: PlainBuffer<64>,
    /// The chat's lines (0x300 bytes), the newest last.
    pub chat: PlainBuffer<768>,
    /// A chat line being cut: what `net::add_chat_line` measures a new line with, the bytes
    /// of earlier lines left after it.
    pub chat_line: PlainBuffer<128>,
    /// What the screens are for now (the lobby until a link is started).
    pub mode: Cell<LinkMode>,
    /// The lobby's plain values (`LobbyValues`).
    pub values: RefCell<LobbyValues>,
}

/// The lobby screen's plain values.
#[derive(Clone, rc2k_derive::PlainRecord)]
pub struct LobbyValues {
    /// The time of the players' last listing.
    pub listed_at: u32,
    /// The lobby's car item can be chosen.
    #[plain(word)]
    pub car_item: bool,
    /// Times shown as gaps.
    #[plain(word)]
    pub show_gaps: bool,
    /// Back in the lobby after a race.
    #[plain(word)]
    pub after_race: bool,
    /// The players are not listed again.
    #[plain(word)]
    pub racing: bool,
    /// The time of the last sync message.
    pub sync_clock: u32,
    /// The sequence byte of the messages sent.
    pub sequence: u8,
    /// The last network race's replay is kept and can be saved from the lobby.
    pub replay_kept: bool,
}

impl LobbyScreen {
    /// The values, to read: no write borrow may be held.
    pub fn vals(&self) -> Ref<'_, LobbyValues> {
        self.values.borrow()
    }

    /// The values, to write: no other borrow may be held.
    pub fn vals_mut(&self) -> RefMut<'_, LobbyValues> {
        self.values.borrow_mut()
    }

    pub const fn new() -> Self {
        Self {
            edit: Editing::new(),
            chat_input: PlainBuffer::new([0; 64]),
            chat: PlainBuffer::new([0; 768]),
            chat_line: PlainBuffer::new([0; 128]),
            mode: Cell::new(LinkMode::Lobby),
            values: RefCell::new(LobbyValues {
                listed_at: 0,
                car_item: true,
                show_gaps: false,
                after_race: false,
                racing: false,
                sync_clock: 0,
                sequence: 128,
                replay_kept: false,
            }),
        }
    }
}

/// The network's variables only the game's thread reaches, in plain cells: this machine's
/// settings, the session joined and the state of each screen. The receiving thread reads and
/// writes none of them (it works on `NetShared`).
pub struct NetMain {
    pub setup: SetupVars,
    pub joined: JoinedVars,
    pub settings: SettingsScreen,
    pub sessions: SessionsScreen,
    pub lobby: LobbyScreen,
}

impl NetMain {
    pub const fn new() -> Self {
        NetMain {
            setup: SetupVars::new(),
            joined: JoinedVars::new(),
            settings: SettingsScreen::new(),
            sessions: SessionsScreen::new(),
            lobby: LobbyScreen::new(),
        }
    }
}

/// What the receiving thread works with and hands to the game thread.
pub struct ReceiverState {
    /// The receiving thread is busy with a turn of messages (`net::stop` waits for it).
    pub receiving: Flag,
    /// The sync round, counted up at each lobby (the game's thread) and taken from the host's
    /// first call by a joiner (the receiving thread).
    pub round: Byte,
    /// This machine has joined a session and not yet heard the host's round. Every machine
    /// counts the rounds up as it enters the lobby, so one that joins after races (the host
    /// lets players in again between them, `net::enable_new_players`) is behind the others:
    /// it takes the round of the host's first call.
    pub round_unknown: Flag,
    /// The transport's calls are made on the receiving thread.
    pub posting: Flag,
    /// A call is posted to the receiving thread and not yet taken.
    pub posted_call: Flag,
    /// The posted call's result.
    posted_result: Mutex<Result<(), NetError>>,
    /// The receiving thread has answered.
    pub posted_answered: Flag,
}

impl ReceiverState {
    /// The result of the call last posted.
    pub fn posted_result(&self) -> Result<(), NetError> {
        *self
            .posted_result
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
    }

    /// The posted call's result kept, for the game's thread to take.
    pub fn set_posted_result(&self, result: Result<(), NetError>) {
        *self
            .posted_result
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner) = result;
    }

    pub const fn new() -> Self {
        Self {
            receiving: Flag::new(false),
            round: Byte::new(0),
            round_unknown: Flag::new(false),
            posting: Flag::new(false),
            posted_call: Flag::new(false),
            posted_result: Mutex::new(Ok(())),
            posted_answered: Flag::new(false),
        }
    }
}

/// The network's variables the receiving thread shares with the game thread: its few flags and
/// counters, the receiving thread's event, this machine's record and the players' blocks. What
/// each is and which thread writes it is in the module's header.
pub struct NetShared {
    /// Set when the receiving thread has ended; also the `nonetwork` setting's variable
    /// (`settings::read_settings`).
    pub receive_done: Flag,
    /// What the receiving thread works with.
    pub receiver: ReceiverState,
    /// The receiving thread's event (an event handle: none before `net::set_up` and after
    /// `net::shut_down`).
    pub event: SharedEvent,
    /// The lobby's stage item can be chosen.
    pub stage_item: Flag,
    /// This machine's player record.
    pub own: SharedRecord,
    /// Every player is ready.
    pub all_raced: Flag,
    /// Every player has finished.
    pub race_over: Flag,
    /// The sync table is not cleared yet.
    pub sync_first: Flag,
    /// Whether each player has answered the sync.
    pub synced: [Flag; 8],
    /// The players' blocks.
    pub received: [PlayerBlock; 8],
}

impl NetShared {
    pub const fn new() -> Self {
        NetShared {
            receive_done: Flag::new(false),
            receiver: ReceiverState::new(),
            event: SharedEvent::none(),
            stage_item: Flag::new(true),
            own: SharedRecord::zero(),
            all_raced: Flag::new(false),
            race_over: Flag::new(false),
            sync_first: Flag::new(true),
            synced: [const { Flag::new(false) }; 8],
            received: [const { PlayerBlock::zero() }; 8],
        }
    }
}

impl NetShared {
    /// Player `n`'s block of `received`. `players` never passes 8 (`net::player_found` lists
    /// no more, and is the only one to count it up); a larger number is refused.
    pub fn player_block(&self, n: u32) -> Result<&PlayerBlock, crate::errors::BadInput> {
        self.received
            .get(n as usize)
            .ok_or(crate::errors::BadInput("a player number of 8 or more"))
    }

    /// Player `n`'s block for a core's closure, which cannot carry a refusal: a number the
    /// block table has no room for ends the program with it.
    pub(crate) fn player_block_or_end(&self, n: u32) -> &PlayerBlock {
        self.player_block(n)
            .unwrap_or_else(|e| crate::fatal::raise::end("a player's block", e))
    }

    /// Whether player `n` has answered the sync (the players are at most 8).
    pub(super) fn synced(&self, n: usize) -> Result<bool, crate::errors::BadInput> {
        Ok(self.synced_flag(n)?.is_set())
    }

    pub(super) fn set_synced(&self, n: usize, value: bool) -> Result<(), crate::errors::BadInput> {
        self.synced_flag(n)?.set(value);
        Ok(())
    }

    /// No player has answered.
    pub(super) fn clear_synced(&self) {
        for flag in &self.synced {
            flag.set(false);
        }
    }

    fn synced_flag(&self, n: usize) -> Result<&Flag, crate::errors::BadInput> {
        self.synced.get(n).ok_or(crate::errors::BadInput(
            "a player's synced flag past the eighth",
        ))
    }
}

/// A flag taken: whether it was set, and cleared at the same time (an atomic swap).
pub fn take_flag(flag: &Flag) -> bool {
    flag.atomic().swap(0, std::sync::atomic::Ordering::SeqCst) != 0
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A record kept in the cells reads back as the value it was set from, in every state.
    #[test]
    fn a_player_record_in_cells_round_trips_in_every_state() {
        let mut cells = PlayerRecord::zero();
        for byte in [0u8, 1, 2, 4, 0x10, 0x11, 0x14, 0x82, 0xFF] {
            let record = Record {
                state: State::from_byte(byte),
                opponents: 0b0110,
                car: 0x0001_0203,
                colours: 4,
                nationality: 5,
                stage: 0x29,
                direction: 1,
                race_number: 6,
                random: 7,
                race_time: u32::MAX,
                total: 0x1234_5678,
            };
            cells.set_bytes(&record.to_bytes());
            assert_eq!(cells.get(), record);
            assert_eq!(cells.state(), State::from_byte(byte));
            assert_eq!(cells.bytes(), record.to_bytes());
        }
    }

    /// The sync flags are eight, set one by one and cleared together; a ninth is refused.
    #[test]
    fn the_sync_flags_are_eight() {
        let vars = NetShared::new();
        assert!(!vars.synced(7).unwrap());
        vars.set_synced(7, true).unwrap();
        assert!(vars.synced(7).unwrap() && !vars.synced(6).unwrap());
        vars.clear_synced();
        assert!(!vars.synced(7).unwrap());
        assert!(vars.synced(8).is_err() && vars.set_synced(8, true).is_err());
    }
}
