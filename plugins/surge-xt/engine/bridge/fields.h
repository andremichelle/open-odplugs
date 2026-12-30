// The one table between Surge XT and the odPlug: which field of the device holds what of the patch. The DSP binds by it, the editor's
// worker describes by it, schema.json is written from it (tools/), and the patches of the original are turned into presets with it.
#pragma once
#include "SurgeStorage.h"
#include <cstdint>
#include <string>
#include <vector>

namespace odplug
{
enum class Kind : int
{
    Number, // a float parameter of a fixed type, in the unit of its field
    Integer,
    Switch,
    Unit, // a parameter whose type follows the oscillator or effect, 0 to 1 over its range
    Options, // the flags of a parameter, see optionsOf
    Text,
    Play, // the wheels, which reach a plugin as parameters only
    Sample,
    Input
};

enum class Role : int
{
    None, Modulation, Scale, Mapping, MacroName, Steps, Mseg, Formula, LfoNames, Wavetable, TableFlags, Script, ScriptFrames, ScriptSize, Extra, FrameSize,
    // what a patch holds besides its parameters
    MonoPriority, MonoEnvelope, RepeatedKey, SceneClip, OutputClip, PedalDetached, TuneAll, CombTuning, LfoRange, FilterOffset,
    Macro, MacroBipolar, ModWheel, PitchBend, Aftertouch, Breath, Expression, Sustain, WavetableSample, ImpulseSample, AudioInput
};

// how the value of a field becomes that of the engine
enum class Scaling : int { Linear, Note /* Hz to semitones */, Octave /* s or Hz to powers of two */ };

struct Field
{
    Kind kind;
    Role role;
    std::string path;
    std::vector<uint16_t> keys;
    int param; // of the engine, -1 without one
    int scene, index, slot; // what a role belongs to
    Scaling scaling;
    float min, max; // the engine's
    const char *unit;
};

std::vector<Field> makeFields(SurgePatch &patch);
bool isPlain(const Field &field); // a plain field, not a parameter
// what a new oscillator or effect type brings along
void changeOscillator(SurgeStorage &storage, int scene, int osc, int type);
void changeEffect(SurgeStorage &storage, FxStorage &fx, int type);

float toEngine(const Field &field, float value);
float toField(const Field &field, float value);

constexpr int TempoSync = 1, Extended = 2, Absolute = 4, Deactivated = 8, ConstantRate = 16, Glissando = 32, Retrigger = 64;
int optionsOf(const Parameter &param);
void applyOptions(Parameter &param, int options);

// the texts of a patch
std::string writeModulation(SurgePatch &patch);
void readModulation(SurgePatch &patch, const char *text);
int settingOf(SurgeStorage &storage, const Field &field);
void applySetting(SurgeStorage &storage, const Field &field, int value);
std::string writeText(SurgeStorage &storage, const Field &field);
void readText(SurgeStorage &storage, const Field &field, const char *text);
std::string textOf(SurgePatch &patch, MSEGStorage &mseg);
std::string textOf(SurgePatch &patch, StepSequencerStorage &steps, bool triggers);

// the wavetables of the library, made by tools/convert.cpp
struct TableInfo { const char *name; int size, count, flags; const int16_t *data; };
void setLibrary(const uint8_t *data, size_t size);
int libraryCount();
TableInfo libraryAt(int index);
int libraryFind(const char *name);
bool loadLibraryTable(SurgeStorage &storage, int scene, int osc, const char *name);
}
