"""Writes editor/assets.ts, the graphics of the original and where its controls stand: python3 assets.py <folder of cmajor>

The original's panel stays as it is, only its Programmer goes: new ground is laid over it, sewn together from pieces of the
panel's own. The panel of the device is made of the original's sections. All pictures have the size of the original.
"""
import base64, io, json, os, re, sys
import numpy as np
from PIL import Image

gui = os.path.join(sys.argv[1], "examples/patches/Pro54/gui")
page = open(os.path.join(gui, "index.js")).read()
PLACES = {name: (int(x), int(y)) for name, x, y in re.findall(r"#(\w+)\s*\{ left: (\d+)px;\s*top: (\d+)px;", page)}
sizes = {}


def load(name):
    return np.array(Image.open(os.path.join(gui, "assets", name)).convert("RGBA"))


source = load("background.png")[:, :, :3]


# GROUND: patches of a clean piece of the panel, each cut to its neighbours where they differ least
PATCH, OVERLAP = 16, 6
clean = source[157:195, 86:156].astype(float)
random = np.random.default_rng(54)


def seam(difference):
    cost = difference.copy()
    for row in range(1, len(cost)):
        above = np.pad(cost[row - 1], 1, constant_values=1e18)
        cost[row] += np.minimum(np.minimum(above[:-2], above[1:-1]), above[2:])
    column = int(cost[-1].argmin())
    path = [column]
    for row in range(len(cost) - 2, -1, -1):
        first = max(0, column - 1)
        column = first + int(cost[row][first:column + 2].argmin())
        path.append(column)
    return path[::-1]


def ground(height, width):
    out = np.zeros((height + PATCH, width + PATCH, 3))
    patches = np.stack([clean[y:y + PATCH, x:x + PATCH] for y in range(clean.shape[0] - PATCH) for x in range(clean.shape[1] - PATCH)])
    for y in range(0, height, PATCH - OVERLAP):
        for x in range(0, width, PATCH - OVERLAP):
            there = out[y:y + PATCH, x:x + PATCH]
            rows, columns = there.shape[:2]
            error = np.zeros(len(patches))
            if x:
                error += ((patches[:, :rows, :OVERLAP] - there[:, :OVERLAP]) ** 2).sum((1, 2, 3))
            if y:
                error += ((patches[:, :OVERLAP, :columns] - there[:OVERLAP]) ** 2).sum((1, 2, 3))
            piece = patches[random.choice(np.argsort(error)[:6])][:rows, :columns]
            new = np.ones((rows, columns), bool)
            if x:
                for row, cut in enumerate(seam(((piece[:, :OVERLAP] - there[:, :OVERLAP]) ** 2).sum(2))):
                    new[row, :cut] = False
            if y:
                for column, cut in enumerate(seam(((piece[:OVERLAP] - there[:OVERLAP]) ** 2).sum(2).T)):
                    new[:cut, column] = False
            there[new] = piece[new]
    return out[:height, :width].round().astype(np.uint8)


# WINDOW
PROGRAMMER = (158, 150, 599, 197)
window = source.copy()
left, top, right, bottom = PROGRAMMER
window[top:bottom, left:right] = ground(bottom - top, right - left)

# PANEL of the device: a section of the original and where it goes
SECTIONS = [((303, 12, 420, 58), (4, 1), ["MixerOscALevel", "MixerOscBLevel", "MixerNoiseLevel"]),
            ((676, 152, 711, 195), (129, 3), ["Volume"]),
            ((422, 103, 595, 150), (4, 46), ["AmplifierAttack", "AmplifierDecay", "AmplifierSustain", "AmplifierRelease", "Drone"]),
            ((422, 12, 595, 104), (182, 1), ["FilterCutoff", "FilterResonance", "FilterEnvAmt", "FilterKeyboardTracking", "FilterHPF", "FilterAttack",
                                            "FilterDecay", "FilterSustain", "FilterRelease", "FilterInvertEnv", "BPF"])]
panel, panel_places = ground(94, 360), {}
for (left, top, right, bottom), (x, y), names in SECTIONS:
    part = source[top:bottom, left:right][:94 - y]
    panel[y:y + part.shape[0], x:x + part.shape[1]] = part
    for name in names:
        panel_places[name] = (PLACES[name][0] - left + x, PLACES[name][1] - top + y)
wood = source[205:240, 208:748].copy()
wood[0] = (20, 14, 10)

# the button that opens the window, framed as a display, in the original's letters
LETTERS = {"E": (386, 390, 95), "D": (366, 370, 95), "I": (215, 216, 95), "T": (397, 400, 95), "O": (315, 319, 49), "R": (176, 180, 49)}
plate = ground(15, 52)
plate[0] = plate[-1] = plate[:, 0] = plate[:, -1] = (12, 10, 9)
plate[1, 1:-1] = plate[1:-1, 1] = (104, 99, 95)
x = 11
for letter in "EDITOR":
    first, last, y = LETTERS[letter]
    glyph = source[y:y + 5, first:last]
    ink = glyph.mean(2) > 90
    plate[5:10, x:x + last - first][ink] = glyph[ink]
    x += last - first + 2


def url(name, pixels):
    image = Image.fromarray(pixels)
    if image.mode == "RGBA" and image.getextrema()[3][0] == 255:
        image = image.convert("RGB")
    data = io.BytesIO()
    image.save(data, "WEBP", lossless=True, quality=100, method=6)
    sizes[name] = len(data.getvalue())
    return "data:image/webp;base64," + base64.b64encode(data.getvalue()).decode()


def grid(strip, frames, columns):
    """The frames of a strip side by side, a picture of 3200 pixels height is more than some graphics cards like"""
    height, width = strip.shape[0] // frames, strip.shape[1]
    out = np.zeros((height * (frames // columns), width * columns, 4), np.uint8)
    for frame in range(frames):
        row, column = divmod(frame, columns)
        out[row * height:(row + 1) * height, column * width:(column + 1) * width] = strip[frame * height:(frame + 1) * height]
    return out


images = {name: url(name, pixels) for name, pixels in {
    "window": window, "panel": panel, "wood": wood, "editor": plate,
    "knob": grid(load("knob_black.png"), 128, 16), "metal": grid(load("knob_metal.png"), 128, 16), "wheel": grid(load("wheel.png"), 64, 16),
    "voices": load("voices.png"), "filter": load("filter.png"), "button": load("button_black.png"), "grey": load("button_grey.png"),
    "bpf": load("BPF.png"), "light": load("midi_blink.png")}.items()}
used = {name: place for name, place in PLACES.items() if not name.startswith(("Digit", "Program", "PatchName"))}
editor = os.path.join(os.path.dirname(os.path.abspath(__file__)), "editor")
with open(os.path.join(editor, "assets.ts"), "w") as file:
    file.write("// Written by assets.py from the graphics of Pro54 by Cmajor Software (GPL-3.0)\n")
    file.write("export type Places = Readonly<Record<string, readonly [x: number, y: number]>>\n")
    for name, places in (("Window", used), ("Panel", panel_places)):
        file.write(f"export const {name}Places: Places = " + json.dumps(places, separators=(",", ":")) + "\n")
    file.write("export const Images: Readonly<Record<string, string>> = " + json.dumps(images, separators=(",\n", ":")) + "\n")
print(sum(sizes.values()), sizes)
print(sorted(used))
