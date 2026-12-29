"""Writes editor/assets.ts, the graphics, the font and the layout of the original: python3 assets.py <folder of odin2>

The frames of a moving part and the states of a button lie in one picture each, so that nothing is loaded while it is used.
"""
import base64, io, json, os, sys
from PIL import Image

root = os.path.join(sys.argv[1], "assets")
graphics = os.path.join(root, "graphics")
OSCILLATORS = {2: "Analog", 3: "Wavetable", 4: "Multi", 5: "Vector", 6: "Chiptune", 7: "FM", 8: "PM", 15: "Noise", 20: "WaveDraw", 21: "ChipDraw", 22: "SpecDraw"}
FILTERS = {2: "Lowpass24", 3: "Lowpass12", 4: "Bandpass24", 5: "Bandpass12", 6: "Highpass24", 7: "Highpass12", 15: "SEM12", 19: "DiodeLadder",
           24: "KRG35LP", 25: "KRG35HP", 30: "Combfilter", 35: "Formant", 40: "Ringmod"}
KNOBS = ["4x4_a", "5x5_a", "6x6_a", "6x6_b", "8x8_a", "8x8_b"]
COLUMNS = 13
WHEEL_STEP = 4
BUTTONS = ["7x4", "7x5", "9x4", "10x4", "12x4", "13x4", "12x4_FX", "13x4_EnvLFO", "5x5", "5x5_arrow_L", "5x5_arrow_R", "4x4_power", "12x2_power", "dropdown_5x2", "loop",
           "4x2_arrow_up", "4x2_arrow_down", "select_bot_41x5"]
SCREENS = ["dropdown_12x4", "dropdown_13x4", "dropdown_14x4", "up_down_12x4_R", "up_down_13x4_R", "up_down_13x4_LR", "up_down_14x4_R", "up_down_14x4_LR", "up_down_16x4_R",
           "up_down_24x4_R", "up_down_8x4_L", "up_down_8x4_R", "dot"]
sizes = {}


def load(name):
    return Image.open(os.path.join(graphics, name + ".png")).convert("RGBA")


def url(name, image, quality):
    if image.getextrema()[3][0] == 255:
        image = image.convert("RGB")
    data = io.BytesIO()
    image.save(data, "WEBP", quality=quality, alpha_quality=90, method=6)
    sizes[name] = len(data.getvalue())
    return "data:image/webp;base64," + base64.b64encode(data.getvalue()).decode()


def grid(frames, columns):
    width, height = frames[0].size
    rows = -(-len(frames) // columns)
    sheet = Image.new("RGBA", (width * columns, height * rows))
    for index, frame in enumerate(frames):
        sheet.paste(frame, (index % columns * width, index // columns * height))
    return sheet


def states(name):
    folder = "buttons/bttn_" + name
    names = [folder + suffix for suffix in ("_off", "_off_hover", "_off_pressed", "_on", "_on_hover", "_on_pressed")]
    # one file of the original lacks its "off"
    return grid([load(path if os.path.exists(os.path.join(graphics, path + ".png")) else path.replace("_off_pressed", "_pressed")) for path in names], 1)


def switch(first, second):
    return grid([load("buttons/switch_" + name) for name in (first, first + "_hover", first + "_hover", second, second + "_hover", second + "_hover")], 1)


images = {"background": url("background", load("background"), 93)}
for prefix, names, file in (("osc", OSCILLATORS, "Oscillator_"), ("filter", FILTERS, "Filter_")):
    for kind, name in names.items():
        images[prefix + str(kind)] = url(prefix + str(kind), load(file + name), 93)
for name in ("Delay", "Phaser", "Chorus", "Flanger", "Reverb"):
    images[name.lower()] = url(name, load("FX_" + name), 93)
images["arp"] = url("arp", load("Arpeggiator_back"), 93)
images["matrix"] = url("matrix", load("ModMatrix_back"), 93)
for knob in KNOBS:
    images["knob_" + knob] = url("knob_" + knob, grid([load(f"animations/knob_{knob}_{index:04d}") for index in range(129)], COLUMNS), 84)
images["wheel"] = url("wheel", grid([load(f"animations/wheel_{index:04d}") for index in range(0, 257, WHEEL_STEP)], COLUMNS), 70)
images["cap"] = url("cap", load("fader_cap"), 90)
images["led"] = url("led", grid([load("LED_off")] * 3 + [load("LED_on")] * 3, 1), 90)
for name in BUTTONS:
    images["b" + name] = url("b" + name, states(name), 88)
close = [load("buttons/bttn_2x2_close" + suffix) for suffix in ("", "_hover", "_pressed")]
images["bclose"] = url("close", grid(close * 2, 1), 90)
images["bcomb"] = url("comb", switch("comb_neg", "comb_pos"), 90)
images["bexp"] = url("exp", switch("v_down", "v_up"), 90)
for name in SCREENS:
    images["s" + name] = url("s" + name, load("screen_" + name), 90)

with open(os.path.join(root, "GuiData.json")) as file:
    layout = {name: [entry["X"], entry["Y"], entry["SizeX"], entry["SizeY"]] for name, entry in json.load(file).items()}
editor = os.path.join(os.path.dirname(os.path.abspath(__file__)), "editor")
with open(os.path.join(root, "font", "aldrich_regular.ttf"), "rb") as file:
    font = base64.b64encode(file.read()).decode()
with open(os.path.join(editor, "assets.ts"), "w") as file:
    file.write("// Written by assets.py from the graphics of Odin 2 by TheWaveWarden (GPL-3.0-or-later) and the font Aldrich by Matthew Desmond (OFL-1.1)\n")
    file.write("export type Bounds = readonly [number, number, number, number]\n")
    file.write("export const Layout = " + json.dumps(layout, separators=(",", ":")) + " as unknown as Readonly<Record<string, Bounds>>\n")
    file.write("export const Images: Readonly<Record<string, string>> = " + json.dumps(images, separators=(",\n", ":")) + "\n")
    file.write(f"export const Aldrich = \"{font}\"\n")
print(sum(sizes.values()), sorted(sizes.items(), key=lambda entry: -entry[1])[:24])
