# Editor modes

*Category: [Modding](Modding)*

The game has no stage editor any more ([Making a stage](Making-a-stage)), so **no editor mode is ever opened**: the
tools, commands, panel sections, overlays, events, ops and queries of a mode are never called. Two things of a mode
are still in use, and this page is their reference:

- **A program that registers a mode still loads.** Programs built against `rc2k_program` 0.1.0 keep working; the
  game checks the mode's description as before and writes one line in the log (`rc2k.log`): "it registered 1 editor
  mode(s) (...): the game has no editor, so they are never opened (a race still reads their documents)".
- **A race still reads a mode's documents.** A mode on a course a program builds names document files, and a race on
  that course is built from their entries ([Documents in a race](#documents-in-a-race)). The files are now written by
  hand, or by a tool of the mod maker's own.

`Action::OpenEditor`, the answer of a menu pick that used to open the editor on a mode, shows the notice "the game
has no editor to open <mode> (<target>) in" and does nothing else. The editor part of the crate
(`rc2k_program::editor`: `calls`, `event`, `ops`, `query`, `overlay`, `ui`, `ToolSpec`, `CommandSpec`, `PanelSpec`,
`OverlaySpec`, `HostEdits`) is kept so that old programs build and load; a new program has no use for it but for
`ModeSpec`, `DocumentSpec`, `EntryKind`, `Field` and the payload functions below.

## Declaring a mode

A program adds a mode to its handlers in `init`, at most 4 of them:

```rust
use rc2k_program::editor::mode::{DocumentSpec, ModeCourse, ModeSpec};
use rc2k_program::guest::Failure;
use rc2k_program::handlers::{EditorMode, Handlers};
use rc2k_program::registration::InitIn;

fn init(_game: InitIn) -> Result<Handlers, Failure> {
    // The mode `course` of the mod `my_mod`, on the course the mod's builder makes in two phases.
    let mut spec = ModeSpec::new("my_mod:course", "My entries");
    spec.course = ModeCourse::BuiltInTwoPhases;
    spec.documents = vec![DocumentSpec::new("edits", "edits/{target}.toml", 65_536)];
    // spec.kinds: the kinds of entry the document holds, see below.

    let mut handlers = Handlers::new();
    handlers.editor_mode(EditorMode::new(spec));
    Ok(handlers)
}

rc2k_program::interface_program!(init);
```

`ModeSpec` has:

| Field | Meaning |
| --- | --- |
| `id` | `modid:name`: the registering mod's id, a colon, a name. Up to 80 bytes of `a-z 0-9 _ . : / -`. |
| `label` | A name, at most 64 characters. |
| `course` | The course the mode is for (`ModeCourse`): `Built`, the course the mod's course builder builds, in one call; `BuiltInTwoPhases`, the same in two phases; `OwnStage`, a stage of the mod's own (such a mode has no document file, so nothing of it is read). |
| `documents` | At most 4 `DocumentSpec`. |
| `kinds` | At most 64 `EntryKind`. |
| `help`, `tools`, `commands`, `panels`, `overlays`, `host_edits` | Checked when the program starts, as before, and never used. |

A mode id twice, a document name twice, a kind number twice, a kind naming a document the mode does not have, or a
kind applied after the build (`Phase::AfterBuild`) in a mode whose course is built in one call (`ModeCourse::Built`,
which has no second phase to apply it) refuses the program at its start. So does a mode that lists tools, commands,
edits taken over, panel sections or overlays without the function for them ("the editor mode my_mod:pins has tools
and no EditorMode::tool").

### Documents

`DocumentSpec { name, template, max_bytes }`:

- `name`: letters, digits, `_` and `-`, at most 32 bytes. Entry kinds name the document they live in.
- `template`: the file's path in the mod, with `{target}` once, for example `markers/{target}.toml`. At most 96 bytes of
  lower-case letters, digits and `_ - . /`, ending in `.toml` (the game writes every document as TOML), with no empty part and no part that
  begins with a dot. Two documents may not share a file.
- `max_bytes`: 1 to 1 048 576, the most the file may be.

### Entry kinds and fields

`EntryKind { id, name, phase, document, fields, max_entries }`:

| Field | Meaning |
| --- | --- |
| `id` | The kind's number (`u16`), the mod's choice; never reuse a number for another meaning. |
| `name` | At most 64 characters. |
| `phase` | `BeforeBuild`: an input of the heavy build. `AfterBuild`: applied to the finished course. |
| `document` | The name of the document that keeps the kind's entries. |
| `fields` | At most 32. |
| `max_entries` | 1 to 8192: the most entries of the kind a document has. |

`Field { tag, key, label, ty, required }`: `tag` is the record tag of the value in a payload (not 0, not twice in a
kind); `key` is the name in the file (letters, digits, `_` and `-`, at most 32 bytes); `label` at most 64 characters.

| `FieldType` | Holds |
| --- | --- |
| `Metres { min, max, decimals }` | A length in thousandths of a metre in `min ..= max`, shown with up to 3 decimals. |
| `Int { min, max }` | A whole number in `min ..= max`. |
| `Bool` | true or false. |
| `Text { max_chars }` | Text of 1 to 256 characters. |
| `Enum { options }` | One of 1 to 64 different options (up to 64 characters each); written as the option's name. |
| `FaceRef` | A face of the course, by number. |
| `CornerRef` | A corner (0 to 3) of a face. |
| `Place` | Three coordinates in course units (65 536 to a metre). |
| `Model` | An object kind, 1 to 9999; written as the model's id when a mod added it. |
| `Pictures` | Up to 256 characters of picture numbers (`3000`, `18:3001`); a mod's pictures are written as ids. |

A payload is at most 4096 bytes, and a document holds at most 8192 entries and 4 MB. A payload is a block of one record
per field; `encode_payload` and `decode_payload` (`rc2k_program::editor::entry`) write and read it, and `Value` is
`Milli`, `Int`, `Bool`, `Text`, `Choice`, `Face`, `Corner` or `Place`. A required field must be present.


## Documents on disk

A document is a TOML file. The game reads it and never writes it.

- The file is the document's `template` with `{target}` replaced by the target's key (1 to 48 of `a-z 0-9 _ -`):
  the document of a drive of a rally whose `[course]` names the mod's builder
  ([Rallies and cars](Mod-rallies-and-cars#course-a-course-a-program-builds)).
- It is read from the mod (`mods/<id>/<file>`). A copy in the player's store,
  `var/mods/<mod id>/documents/<the same file name>`, is read instead when there is one (the removed editor saved the
  documents of a mod in an archive there); the store's copies count as the mod's files in its fingerprint (replays,
  records, a network game), see [Mods in play](Mods-in-play).
- A file the mod does not have is a document with no entries.

  folder) or deletes the store copy (for an archive), and reads the documents again.
- A file the mod does not have is a document with no entries.

A document. The kind's number is first, its name after the `#`; then a key for each field the
kind has, in the kind's order. Lengths are thousandths of a metre, places are course units, a choice is its option's
name.

<!-- example: toml -->
```toml
# The entries of the document "markers" of the mode markers:course.
format = 1
mode = "markers:course"
document = "markers"

[[entry]]
kind = 1     # Marker
name = "Start"
at = [6553600, 655360, 13107200]
height = 3000
colour = "red"

[[entry]]
kind = 1     # Marker
name = "Water"
at = [6881280, 589824, 13369344]
height = 2500
colour = "blue"
```

## Documents in a race

A race on the mod's rally is built in two phases when the drive's document has entries: the game reads the document
by the mode's `DocumentSpec` template, gives the first phase the entries of phase `BeforeBuild` and the second those
of phase `AfterBuild` (with `pack` set: the numbers of faces and points need not be kept). A drive whose document has
no entries (or no file) is raced on a course built in one call, with `job.editor` `None`. A mod with several modes on
a built course has the entries of each mode's documents, the modes in the order the program registered them. The kept
build is built again when the document's file changes.

The course builder (`course_builder!`, see [Program course builders](Program-course-builders)) is called twice over
the same program. The crate reads the records into `job.editor` of the `BuildIn` it gives the builder
(`EditorBuildIn`): the `target` (`IN_TARGET` on the wire), the `entries` (`IN_ENTRY`: phase, kind, id, payload) and,
for the second phase, the `base` (`IN_EDIT_BASE`: the first phase's whole output, which `Course::parse` reads back as
a `Course`). The builder tells its phases apart by `base`: `None` in the first.

- The first phase is the heavy build, from the target and the entries of kinds with phase `BeforeBuild`; it is kept
  on disk by the programs' cache (the key holds the target and the entries).
- The second phase is given the first phase's whole output and the entries of kinds with phase `AfterBuild`, and
  answers with a full result. The faces and points it adds after the last ones lie in no cell of the course file; the
  game files every face into the cell of its first corner and every point into its own, so they are drawn and driven
  on.
- An entry the program cannot apply (it names a face the builder no longer makes, say) is not a refusal: the program
  leaves it out, applies the rest and may list it in a `Skipped` part (up to 64 entries, each the entry's number and a
  reason of one printable line of at most 240 bytes).

## Limits

| Limit | Value |
| --- | --- |
| Modes a program adds | 4 |
| Documents, kinds of a mode | 4, 64 |
| Fields of a kind, options of an enum | 32, 64 |
| Text field, metres decimals | 256 characters, 3 |
| Document file, template, target | 1 MB, 96 bytes, 48 bytes |
| Entries of a document, payload of an entry, all of a document | 8192, 4096 bytes, 4 MB |
| Skipped entries, reason | 64, 240 bytes |

The sandbox's limits are on [Program API](Program-API); the interface program's on
[Program interface](Program-limits#limits).

## The samples

- `mods/markers/` (programs in `tools/programs/markers/`): a mode with the document `markers`
  (`markers/{target}.toml`, the example above) and a course builder that stands a pole at each marker of the drive's
  document. Its tool, commands, panel section and overlay were for the removed editor and are no longer called.
- `mods/rebuild_test/` (programs in `tools/programs/rebuild_test/`): the sample of the two phases. The mode
  `rebuild_test:course` has the document `edits` (`edits/{target}.toml`) and four kinds, all of phase `AfterBuild`:

| Kind | Number | Does |
| --- | --- | --- |
| Hide | 10 | Deletes the faces it names |
| Texture | 11 | Gives them a texture |
| Lift | 12 | Lifts them by 1.5 m |
| Quad | 13 | Adds a quad at a corner |

Its builder reads `job.editor` (the `EditorBuildIn`): with `base` set it is the second phase and applies the entries
to that output, else it is the first phase (or a race on a drive with no entries). The game's test
`src/programs/rebuild_test.rs` runs it against an install of the game (it is ignored by default; it needs
`RC2K_GOLDEN_INSTALL` and `RC2K_REBUILD_WASM`).

`tools/programs/build_mods.sh` builds every sample program and copies the `.wasm` files into the mods' `programs/`
folders.
