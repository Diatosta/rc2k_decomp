# Mod texts in several languages

A mod's own words (its name, its description, the names of its rallies and cars, the rows, labels and notices of its
interface program) can be in every language the game is played in. The mod keeps one file for each language and names
**keys** in place of the words; the game puts the player's language in.

## The files

A mod may hold a `lang/` folder with one file for each language, `lang/<code>.toml`. Each file is a flat table of keys and
texts (a table inside a table adds its name and a dot: `[car]` with `name = "x"` is the key `car.name`).

<!-- example: toml -->
```toml
# lang/en.toml
name = "My mod"
total = "Total"
[events]
title = "Events"
```

<!-- example: toml -->
```toml
# lang/pt.toml
name = "Meu mod"
total = "Soma"
[events]
title = "Provas"
```

The code:

- the language's two letters: `en`, `pt`, `fr`, `de`, `it`, `es`, `nl`, `sv`, `da`, `no`, `fi`, `ja`, `pl` (the game's
  `portuges.loc` is `pt`);
- or its language file's name in lower case (a language file `klingon.loc` would be `klingon`), for a language that is
  not in that list; a listed one is found by it too (`polish`) when the mod has no file with the two letters;
- lower-case letters, digits and `-`, at most 12 characters.

## Using a key

A text names a key by beginning with `text:`:

<!-- example: part -->
```toml
# mod.toml
name = "text:name"
description = "text:description"
default_language = "en"
```

Keys are lower-case letters, digits, `_`, `-` and `.`, at most 64 characters. Any text of these may be a key:

- `name` and `description` of `mod.toml`;
- the `label` of a setting and of each of its choices ([Mod settings](Mod-settings)), and the `name` of a HUD piece
  ([The manifest](Mod-manifest)): the sample `connected` has its option "Damage" and its "Route bar" in English and
  Portuguese;
- `name` and `description` of a rally and of its `[[drive]]`s ([Rallies and cars](Mod-rallies-and-cars)), and `car.name`, the
  lines of `car.description` and the words of the `[sheet]` of a new car
  ([Car files](Car-files#in-the-players-language)); what comes out must still follow those files' rules (a rally's or
  a car's name is plain ASCII, so a key's text for them must be too; a description and a sheet may have accents);
- from an interface program ([Interface programs](Program-pages#texts-of-a-program)): a page's title and the labels,
  values and paragraphs of its widgets, a menu entry's label and the reason of a locked entry, the text of a message.
- from an interface program's HUD piece: the text of a draw list, and the texts it asks the width of (`TextWidth`), so a
  plate behind a label follows the words of the player's language. The words must be ones the game's fonts have (ASCII and
  Latin-1; in `pl` the Polish letters too, as only the Polish game's fonts show that file); the sample `damage_hud` has its labels in `lang/` for English, Portuguese, French, German, Italian and Spanish.

A stage's `name` and `description` (`stages/<id>/stage.toml`) are not in the list: they are shown as written.

A text with figures in it names its key followed by them after `|`s (`text:over|30|0:20`): the text's `{0}`, `{1}`
... are replaced by them in order ([Program interface](Program-pages#texts-of-a-program)).

A text that does not begin with `text:` is shown as it is, so a mod written for one language needs nothing. A text is whole
or a key: words cannot be joined (`text:` in the middle of a sentence is not a key).

## Which language is shown

The game's language, when the mod has a file for it; else the mod's **default language**, the `default_language` of its
`mod.toml` (default `en`), which must have a file. A key the shown language lacks is read in the default language, then in any
other the mod has. The mod's page in the Mods list says "texts in en" under the rows when the player's language is not one
the mod has.

The language is read when the mods are read: a change of the game's language (a mod that replaces the language files) shows
in the mod's texts after the mods are read again.

## Speeches in several languages

A program's speech (a series' welcome and its rallies' welcomes, a picture screen: see
[Program races](Program-races#a-series-of-rallies)) is named by one path, `programs/forest_speech.wav`. Its
version in a language is the same path under that language's folder, `lang/<code>/`, the codes being those of the language
files:

```text
my_mod/
  lang/en.toml
  lang/pt.toml
  programs/forest_speech.wav            the speech with no language (here English)
  lang/pt/programs/forest_speech.wav    the same words in Portuguese
  lang/fr/programs/forest_speech.wav    and in French (a language with no texts file may have speeches)
```

```rust
rally.speech = Some("programs/forest_speech.wav".into()); // the program names the file with no language
```

The game plays, in this order, the first the mod has: the version in the game's language, the version in the mod's
default language, the file itself, then the version in any other language the mod has texts in. One file with no language
is enough, and a mod may give only versions in languages (then the path itself need not exist). A speech the mod has in
no form refuses the race that names it. The version is chosen when the series (or the screen) begins.

## Limits and refusals

| Limit | Value |
| --- | --- |
| A language file | 64 KB, 1000 keys, UTF-8 |
| Languages of a mod | 32 |
| A key | 64 characters |
| A text | 400 characters, no control character; it does not itself begin with `text:` |

- A key that no language of the mod has refuses the mod, naming the key. So does a value that is not a text (a
  number, a list): `` lang/<code>.toml: `<key>` is not a text ``
  ([Why a mod is refused](Mod-refusals#texts-in-several-languages)).
- A program's key is looked up when the program answers (once for a HUD's, then kept). One that no language has
  is a refused reply: a menu's or a page's program is stopped, a HUD piece's failure counts against the piece
  ([What stops a program](Program-limits#what-stops-a-program)).

The files are looks: they are not in the fingerprint, so a change of words never spoils a replay.
