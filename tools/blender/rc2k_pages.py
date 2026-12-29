"""What a car's pages in the car choice say, for the car add-on: the lines of its description and the words and figures of
its `[sheet]`, each a field of a form (`rc2k_panel`), in each of the mod's languages.

They are kept in custom properties of the car's collection: `rc2k_description` (the description's lines),
`rc2k_figures` (the text of the file's `[spec]`, `[flags]` and `[sheet]`), and `rc2k_texts` (the texts of the keys
`text:<key>` among them, by language). A field is named `line.<n>` or `sheet.<key>`. What the form changed is noted in
`rc2k_changed` (with those of
`rc2k_drive`, as `spec.<name>`, and of `rc2k_media`, as `file:<place>`) until the next export, which puts just that into a file that is there already: what was changed by hand in
the file and not in the form stays."""

import json
import math
import os
import re

if __package__:
    from . import rc2k_assets as assets
else:
    import rc2k_assets as assets

DESCRIPTION, FIGURES, TEXTS, CHANGED = "rc2k_description", "rc2k_figures", "rc2k_texts", "rc2k_changed"
LINES = 7
# The most characters of a line and of a word, and how many of a line fit beside the turning car.
LINE_WIDTH, WORD_WIDTH, SEEN_LINE = 48, 24, 36
LONGEST = 5900
# The pages after the description's: their fields' keys and names, and the most a figure may be (None: a word).
PAGES = (
    ("Engine", (("capacity", "Capacity (cc)", 20000), ("engine", "Type", None), ("power", "Power (bhp)", 5000),
                ("power_rpm", "at rpm", 30000), ("torque", "Torque (Nm)", 5000), ("torque_rpm", "at rpm", 30000),
                ("bore", "Bore (mm)", LONGEST), ("stroke", "Stroke (mm)", LONGEST), ("compression", "Compression", None))),
    ("Technical", (("transmission", "Transmission", None), ("drive", "Drive", None), ("steering", "Steering", None),
                   ("front_brake_size", "Front brakes (mm)", LONGEST), ("front_brakes", "Kind", None),
                   ("rear_brake_size", "Rear brakes (mm)", LONGEST), ("rear_brakes", "Kind", None),
                   ("front_suspension", "Front suspension", None), ("rear_suspension", "Rear suspension", None))),
    ("Dimensions", (("length", "Length (mm)", LONGEST), ("width", "Width (mm)", LONGEST), ("height", "Height (mm)", LONGEST),
                    ("wheelbase", "Wheelbase (mm)", LONGEST), ("front_track", "Front track (mm)", LONGEST),
                    ("rear_track", "Rear track (mm)", LONGEST), ("weight", "Weight (kg)", 20000))),
)
MOST = {"sheet." + key: most for _, fields in PAGES for key, _, most in fields}
FIELDS = ["line.%d" % n for n in range(1, LINES + 1)] + list(MOST)
# Those the game knows and its fonts have the letters of (not Japanese).
LANGUAGES = (("en", "English"), ("pt", "Portuguese"), ("fr", "French"), ("de", "German"), ("it", "Italian"), ("es", "Spanish"),
             ("nl", "Dutch"), ("sv", "Swedish"), ("da", "Danish"), ("no", "Norwegian"), ("fi", "Finnish"))
DEFAULT_LANGUAGE = "en"
TEXT_KEY = re.compile(r"text:([a-z0-9_.-]+)")
ENTRY = re.compile(r"""(\s*("[^"]*"|[\w.-]+)\s*=\s*)("(?:[^"\\]|\\.)*"|'[^']*'|[^#]*?)(\s*#.*)?$""")


# ---- TOML as it is written ----

def toml_value(value):
    return json.dumps(value, ensure_ascii=False) if isinstance(value, str) else str(value)


def last_line(lines, n):
    """The line the entry that begins on line `n` ends on: a list may go over several."""
    depth = 0
    for end in range(n, len(lines)):
        bare = re.sub(r"""\"(?:[^\"\\]|\\.)*\"|'[^']*'|#.*""", "", lines[end])
        depth += bare.count("[") - bare.count("]")
        if depth <= 0:
            return end
    return n


def with_entry(text, name, value):
    """The TOML `text` with the entry `name` (`table.key`) set to `value` (None: taken out), all else as it is written."""
    lines, table, ends, end = text.splitlines(), "", {}, -1
    for n, line in enumerate(lines):
        if n <= end:
            continue
        bare = line.strip()
        if bare.startswith("["):
            table = bare.split("]")[0].strip("[ ")
            ends[table] = n
            continue
        entry = ENTRY.match(line) if bare and not bare.startswith("#") else None
        if entry is None:
            continue
        ends[table] = end = last_line(lines, n)
        if (table + "." if table else "") + entry.group(2).strip('"') == name:
            if value is None:
                del lines[n:end + 1]
            else:
                lines[n:end + 1] = [entry.group(1) + toml_value(value) + (entry.group(4) or "" if end == n else "")]
            return "".join(line + "\n" for line in lines)
    if value is None:
        return text
    table, _, key = name.rpartition(".")
    if table in ends:
        lines.insert(ends[table] + 1, "%s = %s" % (key, toml_value(value)))
    elif table in ("sheet", "spec") or not text.strip():
        lines += ([""] if text.strip() else []) + (["[%s]" % table] if table else []) + ["%s = %s" % (key, toml_value(value))]
    else:
        # A whole key before every table: right whatever way the file writes its other keys.
        lines.insert(0, '"%s" = %s' % (name, toml_value(value)))
    return "".join(line + "\n" for line in lines)


_read = {}


def read(text):
    """The tables of the TOML `text`, or {} for one that is none (the form is drawn often: the last one is kept)."""
    if text not in _read:
        _read.clear()
        try:
            _read[text] = assets.tomllib.loads(text) if assets.tomllib else {}
        except assets.tomllib.TOMLDecodeError:
            _read[text] = {}
    return _read[text]


def without_sheet(figures):
    """The figures' text without its `[sheet]`: a file that changes a car that is there has none."""
    kept, inside = [], False
    for line in figures.splitlines(True):
        if line.strip().startswith("["):
            inside = line.split("]")[0].strip("[ ") == "sheet"
        if not inside:
            kept.append(line)
    return "".join(kept)


# ---- a mod's texts ----

def texts_of(folder):
    """The texts of the mod in `folder` by its languages' codes (`lang/<code>.toml`): each a dict of keys and texts, a
    table inside a table adding its name and a dot to its keys, as the game reads them."""
    def flat(table, before=""):
        for name, value in table.items():
            if isinstance(value, dict):
                yield from flat(value, before + name + ".")
            else:
                yield before + name, value
    folder = os.path.join(folder, "lang")
    files = sorted(f for f in os.listdir(folder) if f.endswith(".toml")) if os.path.isdir(folder) else []
    return {file[:-len(".toml")]: dict(flat(assets.read_toml(os.path.join(folder, file)))) for file in files}


def keep_texts(props, folder):
    """Notes in the properties the texts that the mod in `folder` has for the keys among them."""
    keys = TEXT_KEY.findall(props.get(DESCRIPTION, "") + "\n" + props.get(FIGURES, ""))
    texts = {code: {key: own[key] for key in keys if key in own} for code, own in texts_of(folder).items()}
    if any(texts.values()):
        props[TEXTS] = json.dumps({code: own for code, own in texts.items() if own}, ensure_ascii=False)


def without_missing_texts(folder, description, figures):
    """The description's lines and the text of the figures' tables without the lines whose key is in none of the mod's
    languages (the game refuses such a mod), and those keys."""
    known = {key for texts in texts_of(folder).values() for key in texts}
    missing = [key for key in dict.fromkeys(TEXT_KEY.findall("\n".join([*description, figures]))) if key not in known]

    def stays(line):
        return not any(key in missing for key in TEXT_KEY.findall(line))
    return [line for line in description if stays(line)], "".join(filter(stays, figures.splitlines(True))), missing


# ---- the fields ----

def texts_in(props):
    return json.loads(props.get(TEXTS) or "{}")


def field_of(description, figures, field):
    """What the description's lines and the figures' text have for a field; "" for nothing."""
    kind, _, key = field.partition(".")
    if kind == "line":
        return description[int(key) - 1] if int(key) <= len(description) else ""
    value = read(figures).get("sheet", {}).get(key, "")
    return "%g" % value if isinstance(value, float) and value == int(value) else str(value)


def with_field(description, figures, field, value):
    """The two with a field set to the text `value` ("": as the base car's)."""
    kind, _, key = field.partition(".")
    if kind == "line":
        lines = list(description) + [""] * (LINES - len(description))
        lines[int(key) - 1] = value
        while lines and not lines[-1]:
            lines.pop()
        return lines, figures
    if value and MOST[field] is not None:
        number = float(value)
        return description, with_entry(figures, field, int(number) if number == int(number) else number)
    return description, with_entry(figures, field, value or None)


def raw(props, field):
    return field_of(str(props.get(DESCRIPTION, "")).splitlines(), str(props.get(FIGURES, "")), field)


def note(props, what):
    if what not in props.get(CHANGED, "").splitlines():
        props[CHANGED] = "\n".join([*props.get(CHANGED, "").splitlines(), what])


def put_raw(props, field, value):
    description, figures = with_field(str(props.get(DESCRIPTION, "")).splitlines(), str(props.get(FIGURES, "")), field, value)
    props[DESCRIPTION], props[FIGURES] = "\n".join(description), figures
    note(props, field)


def put_text(props, language, key, value):
    texts = texts_in(props)
    texts.setdefault(language, {}).pop(key, None)
    if value:
        texts[language][key] = value
    props[TEXTS] = json.dumps(texts, ensure_ascii=False)
    note(props, "lang/%s:%s" % (language, key))


def key_of(value):
    found = TEXT_KEY.fullmatch(value)
    return found and found.group(1)


def in_languages(props):
    """What the keys of the car's texts begin with; None for a car whose words are the same in every language."""
    return next((key.rpartition(".")[0] for key in map(key_of, (raw(props, f) for f in FIELDS)) if key), None)


def key_for(field, before):
    """The key of the texts of a field whose car's keys begin with `before`."""
    kind, _, key = field.partition(".")
    name = "line_" + key if kind == "line" else key
    return before + "." + name if before else name


def shown(props, field, language):
    """What the form shows for a field: the language's words for a key ("" when it has none)."""
    value = raw(props, field)
    key = key_of(value)
    return texts_in(props).get(language, {}).get(key, "") if key else value


def put(props, field, value, language):
    """What was typed into a field. A figure that is no number changes nothing."""
    value, most = value.strip(), MOST.get(field)
    if most is not None:
        try:
            if value and not math.isfinite(float(value := value.replace(",", "."))):
                return
        except ValueError:
            return
        put_raw(props, field, value)
        return
    if key_of(value) or value == shown(props, field, language):
        if key_of(value):
            put_raw(props, field, value)
        return
    key, before = key_of(raw(props, field)), in_languages(props)
    if key is None and value and before is not None:
        key = key_for(field, before)
        put_raw(props, field, "text:" + key)
    if key is None:
        put_raw(props, field, value)
        return
    put_text(props, language, key, value)
    # Words taken out of the last language that had them: the field is empty, but not when it is the last one with a
    # key, by which the form knows the car's words are in languages.
    if not any(key in own for own in texts_in(props).values()):
        put_raw(props, field, "")
        if in_languages(props) is None:
            put_raw(props, field, "text:" + key)


def put_in_languages(props, before):
    """Makes keys, beginning with `before`, of all the car's words, which are the default language's."""
    for field in FIELDS:
        value = raw(props, field)
        if value and MOST.get(field) is None and not key_of(value):
            put_raw(props, field, "text:" + key_for(field, before))
            put_text(props, DEFAULT_LANGUAGE, key_for(field, before), value)


def drawable(text):
    """Whether the game's fonts have all of the text's characters: ASCII and Latin-1's letters and signs."""
    return all(" " <= c <= "~" or "\u00a0" <= c <= "\u00ff" for c in text)


def problem(props, field, language):
    """What the game refuses of a field's words in a language, or None."""
    value, most = shown(props, field, language), MOST.get(field)
    if most is not None:
        return "0 to %d" % most if value and not 0 <= float(value) <= most else None
    width = WORD_WIDTH if field in MOST else LINE_WIDTH
    if len(value) > width:
        return "%d characters, at most %d" % (len(value), width)
    return None if drawable(value) else "a letter the game's fonts have not"


def check(props):
    """Refuses words and figures the game would."""
    for field in FIELDS:
        for language in [*texts_in(props)] if key_of(raw(props, field)) else [DEFAULT_LANGUAGE]:
            why = problem(props, field, language)
            if why:
                raise ValueError("the car's pages, %s: \"%s\": %s" % (field.replace(".", " "), shown(props, field, language), why))


# ---- the export ----

def merged(props, description, figures):
    """The description and the figures' text of a file that is there, with what the form changed."""
    for field in props.get(CHANGED, "").splitlines():
        if field in FIELDS:
            description, figures = with_field(description, figures, field, raw(props, field))
        elif field.startswith("spec."):
            own = read(str(props.get(FIGURES, ""))).get("spec", {}).get(field[len("spec."):])
            figures = with_entry(figures, field, own)
    return description, figures


def exported(props, new_car):
    """Forgets the changes the export wrote: of a car that changes one that is there, only how it
    drives and its files."""
    left = [] if new_car else [line for line in props.get(CHANGED, "").splitlines() if not line.startswith(("spec.", "file:"))]
    props.pop(CHANGED, None)
    if left:
        props[CHANGED] = "\n".join(left)


def write_texts(props, folder, words):
    """Writes into the mod's language files the texts of the keys `words` name that a file lacks or the form changed; the
    files written."""
    own, changed, written = texts_of(folder), props.get(CHANGED, "").splitlines(), []
    keys, texts = dict.fromkeys(TEXT_KEY.findall(words)), texts_in(props)
    gone = [line[len("lang/"):].partition(":")[::2] for line in changed if line.startswith("lang/")]
    for code in dict.fromkeys([*texts, *(code for code, _ in gone)]):
        path, new = os.path.join(folder, "lang", code + ".toml"), {}
        for key in dict.fromkeys([*keys, *(key for c, key in gone if c == code)]):
            value, there = texts.get(code, {}).get(key), own.get(code, {}).get(key)
            if value != there and (there is None or (code, key) in gone):
                new[key] = value
        if not new:
            continue
        text = ""
        if os.path.exists(path):
            with open(path, encoding="utf-8") as f:
                text = f.read()
        for key, value in new.items():
            text = with_entry(text, key, value)
        os.makedirs(os.path.dirname(path), exist_ok=True)
        with open(path, "w", encoding="utf-8") as f:
            f.write(text)
        written.append("lang/%s.toml" % code)
    return written


def lacks_default(folder):
    """The code of the mod's default language when it has texts and none in that language (the game refuses it)."""
    manifest = os.path.join(folder, "mod.toml")
    code = (assets.read_toml(manifest) if os.path.exists(manifest) else {}).get("default_language", DEFAULT_LANGUAGE)
    texts = texts_of(folder)
    return code if texts and code not in texts else None


# ---- the form ----

LANGUAGE = "rc2k_page_language"


def property_of(field):
    return "rc2k_page_" + field.replace(".", "_")


def register():
    import bpy
    setattr(bpy.types.WindowManager, LANGUAGE, bpy.props.EnumProperty(
        name="Language", items=[(code, name, "The words shown to a player whose game is in " + name) for code, name in LANGUAGES],
        description="The language the form shows and changes the words of"))

    def access(field):
        def language():
            return getattr(bpy.context.window_manager, LANGUAGE)
        return (lambda collection: shown(collection, field, language()),
                lambda collection, value: put(collection, field, value, language()))
    names = {"sheet." + key: name for _, fields in PAGES for key, name, _ in fields}
    for field in FIELDS:
        get, put_it = access(field)
        about = "A line of the description; some %d characters fit. With none in any line the base car's are shown" % SEEN_LINE if field.startswith("line") else (
            "Up to %d characters. Empty: as its base car's" % WORD_WIDTH if MOST[field] is None
            else "0 to %d; 0 is shown as not known. Empty: as its base car's" % MOST[field])
        setattr(bpy.types.Collection, property_of(field), bpy.props.StringProperty(
            name=names.get(field, "Line " + field[-1]), get=get, set=put_it,
            description=about + ". Only shown: it changes nothing of how the car drives"))


def unregister():
    import bpy
    for field in FIELDS:
        delattr(bpy.types.Collection, property_of(field))
    delattr(bpy.types.WindowManager, LANGUAGE)


def self_test():
    figures = "# mine\n[spec]\nengine_top = 9000\n\n[sheet]\nengine = \"one box\" # a word\npower = 5\n"
    props = {DESCRIPTION: "One\nTwo", FIGURES: figures}
    assert raw(props, "line.2") == "Two" and raw(props, "line.3") == "" and raw(props, "sheet.power") == "5"
    put(props, "sheet.power", "7,5", "en")
    put(props, "sheet.engine", "two \"boxes\"", "en")
    put(props, "sheet.power", "many", "en")
    put(props, "sheet.weight", "980", "en")
    assert props[FIGURES] == figures.replace('"one box"', '"two \\"boxes\\""').replace("= 5\n", "= 7.5\nweight = 980\n"), props[FIGURES]
    put(props, "line.4", "Four", "en")
    assert props[DESCRIPTION] == "One\nTwo\n\nFour" and in_languages(props) is None
    # The words become the default language's, and another language's are typed beside them.
    put_in_languages(props, "box")
    assert raw(props, "line.4") == "text:box.line_4" and raw(props, "line.3") == "" and in_languages(props) == "box"
    assert shown(props, "line.4", "en") == "Four" and shown(props, "line.4", "pt") == ""
    put(props, "line.4", "Tr\u00eas", "pt")
    put(props, "line.3", "Three", "en")
    assert raw(props, "line.3") == "text:box.line_3" and shown(props, "line.4", "pt") == "Tr\u00eas"
    put(props, "line.4", "", "en")
    assert raw(props, "line.4") == "text:box.line_4"
    put(props, "line.4", "", "pt")
    assert raw(props, "line.4") == ""
    check(props)
    for field, value in (("line.1", "x" * 49), ("line.1", "\u0436"), ("sheet.drive", "x" * 25), ("sheet.length", "6000")):
        bad = dict(props)
        put(bad, field, value, "en")
        try:
            check(bad)
            raise AssertionError("%s = %s is let through" % (field, value))
        except ValueError:
            pass
    # A field emptied and filled again keeps its key, even the only one.
    one = {DESCRIPTION: "text:a.line_1", TEXTS: '{"en": {"a.line_1": "One"}}'}
    put(one, "line.1", "", "en")
    put(one, "line.1", "Uno", "en")
    assert one[DESCRIPTION] == "text:a.line_1" and shown(one, "line.1", "en") == "Uno"
    assert without_sheet(figures) == "# mine\n[spec]\nengine_top = 9000\n\n"
    import tempfile
    with tempfile.TemporaryDirectory() as folder:
        # A new mod gets all the texts; one that has them only what the form changed, the rest of its files as they are.
        words = "\n".join([props[DESCRIPTION], props[FIGURES]])
        assert write_texts(props, folder, words) == ["lang/en.toml"]
        assert texts_of(folder)["en"] == {"box.line_1": "One", "box.line_2": "Two", "box.line_3": "Three", "box.engine": 'two "boxes"'}
        assert not write_texts(props, folder, words) and lacks_default(folder) is None
        path = os.path.join(folder, "lang", "en.toml")
        with open(path, "w", encoding="utf-8") as f:
            f.write('title = "T" # kept\n[box]\nline_1 = "by hand"\nline_2 = "Two"\nline_3 = "Three"\nengine = "e"\n')
        del props[CHANGED]
        put(props, "line.2", "Dos", "en")
        put(props, "line.2", "Dois", "pt")
        put(props, "sheet.weight", "", "en")
        assert write_texts(props, folder, words) == ["lang/en.toml", "lang/pt.toml"]
        with open(path, encoding="utf-8") as f:
            assert f.read() == 'title = "T" # kept\n[box]\nline_1 = "by hand"\nline_2 = "Dos"\nline_3 = "Three"\nengine = "e"\n'
        assert texts_of(folder)["pt"] == {"box.line_2": "Dois"}
        assert merged(props, ["Mine", "text:box.line_2"], "[sheet]\npower = 1\nweight = 9\n") == (
            ["Mine", "text:box.line_2"], "[sheet]\npower = 1\n")
        put(props, "line.2", "", "pt")
        write_texts(props, folder, words)
        assert texts_of(folder)["pt"] == {}
        assert without_missing_texts(folder, ["One", "text:line"], '[sheet]\ndrive = "text:x"\npower = 5\n') == (
            ["One"], "[sheet]\npower = 5\n", ["line", "x"])
        kept = {DESCRIPTION: "text:box.line_2"}
        keep_texts(kept, folder)
        assert texts_in(kept) == {"en": {"box.line_2": "Dos"}}
        os.remove(path)
        assert lacks_default(folder) == "en"
    # A key with no table of its own goes before the others, whole.
    assert with_entry('a.b = 1\n', "a.c", "x") == '"a.c" = "x"\na.b = 1\n' and with_entry("", "k", "x") == 'k = "x"\n'
