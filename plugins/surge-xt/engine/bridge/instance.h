// One instance of the synthesizer as the odPlug sees it: values come in by the index of their field, in any order, and reach the engine
// together before the next block in the order it needs them.
#pragma once
#include "fields.h"
#include "SurgeSynthesizer.h"

namespace odplug
{
const std::vector<Field> &fields(); // the same for every instance

struct Instance
{
    explicit Instance(float sampleRate);

    void number(int index, float value); // in the unit of the engine
    void text(int index, const char *text);
    void sample(int index, std::vector<std::vector<float>> &&channels, float sampleRate); // no channels: none
    float value(int index, int kind, float value, float modulation) const; // a parameter as openDAW hands it over

    void flush();
    void noteOn(int id, int key, float velocity, float cent);
    void noteOff(int id);
    void choke();
    void reset();
    void transport(double quarters, float tempo, bool playing, bool jumped);
    void tuneTo(float baseFrequency);

    // The tables of the scripts are made by a worker. The next thing to ask it, empty when there is none, and what it answered (null: it failed)
    const std::string &scriptQuestion();
    void scriptAnswer(const uint8_t *data, size_t size);

    SurgeSynthesizer *synth;
    uint32_t refused = 0; // a bit for each effect that is off because the memory has no room for it

    void touch(int index); // it is told to the engine again with the next flush

  private:
    enum Stage { Types, Options, Values, Settings, Texts, Late, StageCount };
    Stage stageOf(const Field &field) const;
    void apply(const Field &field, int index);
    void applyNumber(const Field &field, float value);
    void loadTable(int scene, int osc);
    void retune();

    struct Held { int id, key; };
    std::vector<float> values;
    std::vector<std::string> texts;
    std::vector<uint8_t> dirty;
    std::vector<int> pending[StageCount];
    std::vector<Held> held;
    std::vector<std::vector<float>> tableSamples[n_scenes][n_oscs];
    struct ScriptTable { bool wanted = false; int size = 0; std::vector<float> data; };
    ScriptTable scripts[n_scenes][n_oscs];
    struct { int scene = -1, osc = 0, id = 0, size = 0; std::vector<float> data; size_t loaded = 0; std::string question; } scriptJob;
    std::string scale, mapping;
    float baseFrequency = 440.f;
    double lastQuarters = -1.0;
    int modulationIndex = -1;
    bool started = false; // before that a wheel is where it is told, later it glides there
};
}
