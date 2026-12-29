"""Writes editor/assets.ts, the graphics and the layout of the original's default theme: python3 assets.py <folder of OB-Xf>

The frames of a part lie in one picture, below each other, those of the knob in a grid. All pictures are two pixels a pixel.
"""
import base64, io, json, os, sys
import xml.etree.ElementTree as xml
from PIL import Image

theme = os.path.join(sys.argv[1], "assets/installer/Surge Synth Team/OB-Xf/Themes/Default")
KNOB_FRAMES, KNOB_COLUMNS = 140, 14
STRIPS = {"button": "button", "dual1": "button-dual", "dual2": "button-dual-alt", "slim1": "button-slim", "slim2": "button-slim-alt",
          "noise": "button-slim-noise", "vibrato": "button-slim-vibrato-wave", "keytrack": "button-keytrack", "reassign": "button-reassign",
          "led": "label-led1", "triangle": "label-osc-triangle", "pulse": "label-osc-pulse", "wave2": "label-lfo-wave2",
          "filtermode": "label-filter-mode", "filteroptions": "label-filter-options",
          "legato": "menu-legato", "priority": "menu-note-priority", "bend": "menu-pitch-bend", "xpander": "menu-xpander"}
# the words of the device panel: where they stand on the panel, those of the headlines are larger
WORDS = {"PITCH": (580, 544, 644, 566), "PW": (726, 340, 768, 362), "CROSSMOD": (550, 668, 676, 690), "DETUNE": (704, 182, 794, 204), "RING MOD": (1024, 523, 1138, 545),
         "CUTOFF": (1230, 182, 1318, 204), "RESONANCE": (1342, 182, 1476, 204), "MODE": (1374, 340, 1442, 362), "ENV AMT": (1494, 182, 1594, 204), "4-POLE": (1244, 42, 1326, 64),
         "ATTACK": (1700, 182, 1784, 204), "DECAY": (1840, 182, 1914, 204), "SUSTAIN": (1966, 182, 2064, 204), "RELEASE": (2104, 182, 2204, 204), "GLIDE": (1704, 668, 1770, 690),
         "VOLUME": (1496, 908, 1588, 930), "FILTER": (1356, 40, 1458, 68), "AMPLIFIER": (1790, 294, 1949, 322), "OSCILLATOR": (650, 40, 824, 68)}
sizes = {}


def load(name):
    return Image.open(os.path.join(theme, name + "@2x.png")).convert("RGBA")


def url(name, image, quality=None):
    if image.getextrema()[3][0] == 255:
        image = image.convert("RGB")
    data = io.BytesIO()
    image.save(data, "WEBP", method=6, **({"lossless": True} if quality is None else {"quality": quality, "alpha_quality": 95}))
    sizes[name] = len(data.getvalue())
    return "data:image/webp;base64," + base64.b64encode(data.getvalue()).decode()


# LETTERS: each word is cut where no letter is, so its letters and the room between them are known
background, side = load("background"), load("label-bg-global")
glyphs, gaps, kerning = {}, [], {}


def ink(image, box):
    """The alpha of white letters, from a picture of nothing else or from the panel"""
    cut = image.crop(box)
    if image is not background:
        return cut.getchannel("A")
    return cut.convert("L").point(lambda value: max(0, min(255, (value - 150) * 255 // 75)))


def learn(text, image, box):
    alpha = ink(image, box)
    data, (width, height) = alpha.load(), alpha.size
    rows = [y for y in range(height) if any(data[x, y] > 90 for x in range(width))]
    columns = [any(data[x, y] > 60 for y in range(height)) for x in range(width)]
    spans, start = [], None
    for x, used in enumerate(columns + [False]):
        if used and start is None:
            start = x
        if not used and start is not None:
            spans.append((start, x))
            start = None
    letters = text.replace(" ", "")
    if len(spans) != len(letters):
        print(f"{text}: {len(spans)} letters found, not used")
        return
    top = rows[0]
    for index, (letter, (left, right)) in enumerate(zip(letters, spans)):
        glyphs.setdefault(letter, alpha.crop((max(0, left - 1), max(0, top - 2), min(width, right + 1), max(0, top - 2) + 20)))
        if index > 0 and letters[index - 1] + letter in text:
            gaps.append(left - spans[index - 1][1])
            kerning.setdefault(letters[index - 1] + letter, gaps[-1])


for text, box in {"UNISON": (170, 264, 260, 286), "HQ": (196, 140, 236, 162), "MENU": (44, 504, 114, 526)}.items():
    learn(text, side, box)
for text, box in {"RING MOD": WORDS["RING MOD"], "OFFSET": (704, 544, 792, 566), "PW": WORDS["PW"], "PITCH BEND": (690, 799, 810, 821), "OSC 1": (1054, 182, 1112, 204),
                  "OSC 2": (1046, 340, 1114, 362), "VOLUME": WORDS["VOLUME"], "RELEASE": WORDS["RELEASE"], "RATE": (1050, 908, 1112, 930), "LEVELS": (2110, 668, 2194, 690)}.items():
    learn(text, background, box)
gap = sorted(gaps)[len(gaps) // 2]


def white(alpha):
    image = Image.new("RGBA", alpha.size, (230, 231, 235, 0))
    image.putalpha(alpha)
    return image


def trim(alpha):
    return white(alpha.crop(alpha.point(lambda value: 255 if value > 90 else 0).getbbox()))


def cut(text):
    """A word as the original has it, without the room around it"""
    return trim(ink(background, WORDS[text]))


def word(text):
    """A word that the original has not, set from its letters"""
    missing = {letter for letter in text if letter not in glyphs}
    if missing:
        raise SystemExit(f"{text}: no {missing}")
    places, x = [], 0
    for index, letter in enumerate(text):
        if index > 0:
            x += kerning.get(text[index - 1] + letter, gap)
        places.append((x, glyphs[letter]))
        x += glyphs[letter].width - 2
    alpha = Image.new("L", (x + 2, 20))
    for left, glyph in places:
        alpha.paste(255, (left, 0), glyph)
    return white(alpha.crop(alpha.getbbox()))


def beside(first, second):
    """A headline with a digit, which the original has in the size of its labels only"""
    digit = second.resize((round(second.width * first.height / second.height), first.height), Image.LANCZOS)
    image = Image.new("RGBA", (first.width + 13 + digit.width, first.height))
    image.paste(first)
    image.paste(digit, (first.width + 13, 0))
    return image


texts = {text: cut(text) for text in WORDS}
texts["PUSH"] = trim(load("label-filter-options").crop((40, 50, 108, 76)).getchannel("A"))
texts["UNISON"] = word("UNISON")
texts["EDITOR"] = word("EDITOR")
name = texts.pop("OSCILLATOR")
texts["OSCILLATOR 1"], texts["OSCILLATOR 2"] = beside(name, word("1")), beside(name, word("2"))

# THE PANEL without the bar of the patches, whose lower edge moves up
HEIGHT, EDGE = 970, 30
panel = Image.new("RGBA", (background.width, HEIGHT))
panel.paste(background)
panel.paste(background.crop((0, background.height - EDGE, background.width, background.height)), (0, HEIGHT - EDGE))
# no lock between the two ranges of the pitch bend, the line goes through
line = background.crop((656, 860, 664, 870))
for x in range(664, 696, 8):
    panel.paste(line, (x, 860))
layout = {}
for widget in xml.parse(os.path.join(theme, "theme.xml")).getroot():
    get = lambda key: int(widget.get(key, widget.get("d", "0")))
    layout[widget.get("name")] = [get("x"), get("y"), get("w"), get("h")]
# what the original draws over the panel, with knobs where its menu, MPE and MIDI learn were
x, y, width, height = layout["globalBGLabel"]
box = side.crop((0, 0, side.width, height * 2))
box.paste((0, 0, 0, 0), (0, 412, box.width, box.height))
ring = side.crop((36, 172, 124, 262))
for name, left, text in (("bendKnob", 52, "BEND"), ("wheelKnob", 188, "WHEEL")):
    layout[name] = [left, 413, 40, 40]
    box.paste(ring, (36 + (left - 52) * 2, 172 + (413 - layout["portamentoKnob"][1]) * 2))
    label = word(text)
    box.alpha_composite(label, ((left + 20 - x) * 2 - label.width // 2, 523 - label.height))
panel.alpha_composite(box, (x * 2, y * 2))
x, y, width, height = layout["masterBGLabel"]
panel.alpha_composite(load("label-bg-master").crop((0, 0, width * 2, height * 2)), (x * 2, y * 2))

images = {"window": url("window", panel, 90), "plate": url("plate", background.crop((80, 420, 80 + 224, 420 + 352)), 85)}
strip, sheet = load("knob"), Image.new("RGBA", (80 * KNOB_COLUMNS, 80 * (KNOB_FRAMES // KNOB_COLUMNS)))
for index in range(KNOB_FRAMES):
    sheet.paste(strip.crop((0, index * 80, 80, index * 80 + 80)), (index % KNOB_COLUMNS * 80, index // KNOB_COLUMNS * 80))
images["knob"] = url("knob", sheet, 82)
for name, file in STRIPS.items():
    images[name] = url(name, load(file))
images["poly"] = url("poly", load("menu-poly").crop((0, 0, 62, 32 * 62)))
# the thumb is the only thing that moves in a slider
travel = {}
for name, file, size in (("across", "slider-h", (100, 26)), ("up", "slider-v", (26, 100))):
    strip = load(file)
    first, last = (strip.crop((0, top, size[0], top + size[1])).getbbox() for top in (0, strip.height - size[1]))
    images[name] = url(name, strip.crop(first))
    travel[name] = [value / 2 for value in (first[0], first[1], last[0], last[1], first[2] - first[0], first[3] - first[1])]
words = {}
for text, image in texts.items():
    name = "w-" + text.lower().replace(" ", "-")
    images[name] = url(name, image)
    words[text] = [image.width / 2, image.height / 2]

wanted = {name: bounds for name, bounds in layout.items() if not name.startswith(("mpe", "mts", "select", "lock"))}
editor = os.path.join(os.path.dirname(os.path.abspath(__file__)), "editor")
with open(os.path.join(editor, "assets.ts"), "w") as file:
    file.write("// Written by assets.py from the default theme of OB-Xf by the Surge Synth Team (GPL-3.0-or-later)\n")
    file.write("export type Bounds = readonly [number, number, number, number]\n")
    file.write("export const Layout = " + json.dumps(wanted, separators=(",", ":")) + " as unknown as Readonly<Record<string, Bounds>>\n")
    file.write("// where the thumb of a slider is first and last, and its size\n")
    file.write("export const Travel: Readonly<Record<\"across\" | \"up\", ReadonlyArray<number>>> = " + json.dumps(travel) + "\n")
    file.write("export const Words: Readonly<Record<string, readonly [number, number]>> = " + json.dumps(words) + "\n")
    file.write("export const Images: Readonly<Record<string, string>> = " + json.dumps(images, separators=(",\n", ":")) + "\n")
print(sum(sizes.values()), gap, travel, sorted(sizes.items(), key=lambda entry: -entry[1])[:9])
if len(sys.argv) > 2:
    panel.convert("RGB").save(os.path.join(sys.argv[2], "panel.png"))
    show = Image.new("RGB", (400, 24 * len(texts)), (124, 128, 138))
    for index, image in enumerate(texts.values()):
        show.paste(image, (4, 24 * index), image)
    show.save(os.path.join(sys.argv[2], "words.png"))
