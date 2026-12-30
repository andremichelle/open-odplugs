// The functions the Rust crate calls.
#include "heap.h"
#include "instance.h"
#include <cstring>

using namespace odplug;

struct Handle
{
    Arena *arena;
    Instance *instance;
};

extern "C"
{
void surge_library(const uint8_t *data, size_t size) { setLibrary(data, size); }

void *surge_create(void *memory, size_t size, float rate)
{
    auto *arena = create_arena(memory, size);
    ArenaScope scope(arena);
    auto *self = new Handle{arena, nullptr};
    self->instance = new Instance(rate);
    return self;
}

// what a field is to the crate: 0 parameter, 1 plain field, 2 sample, 3 audio input. The path goes to `keys`, its length is returned
int surge_field(int index, int *kind, uint16_t *keys)
{
    if (index >= int(fields().size())) return 0;
    const auto &field = fields()[index];
    *kind = field.kind == Kind::Sample ? 2 : field.kind == Kind::Input ? 3 : isPlain(field) ? 1 : 0;
    for (size_t at = 0; at < field.keys.size(); at++) keys[at] = field.keys[at];
    return int(field.keys.size());
}

void surge_parameter(Handle *self, int index, int kind, float value, float modulation)
{
    ArenaScope scope(self->arena);
    self->instance->number(index, self->instance->value(index, kind, value, modulation));
}
void surge_number(Handle *self, int index, float value) { ArenaScope scope(self->arena); self->instance->number(index, value); }
void surge_text(Handle *self, int index, const char *text, size_t length)
{
    ArenaScope scope(self->arena);
    self->instance->text(index, std::string(text, length).c_str());
}
// planar samples, 16 bit or float
void surge_sample(Handle *self, int index, const void *data, int sixteen, int frames, int channels, float rate)
{
    ArenaScope scope(self->arena);
    std::vector<std::vector<float>> copy(size_t(std::min(channels, 2)));
    for (size_t channel = 0; channel < copy.size(); channel++)
    {
        const bool impulse = fields()[index].role == Role::ImpulseSample;
        const size_t room = arena_room() / (sizeof(float) * (impulse ? 16 : 4)); // the convolution keeps it several times
        const int most = int(std::min(room, size_t(impulse ? rate * 20.f : max_wtable_size * max_subtables)));
        copy[channel].resize(size_t(std::min(frames, most)));
        const size_t from = channel * size_t(frames);
        for (size_t at = 0; at < copy[channel].size(); at++)
            copy[channel][at] = sixteen ? float(static_cast<const int16_t *>(data)[from + at]) / 32768.f : static_cast<const float *>(data)[from + at];
        if (!impulse) { copy.resize(1); break; }
    }
    if (frames <= 0) copy.clear();
    self->instance->sample(index, std::move(copy), rate);
}

// what the worker of the scripts is asked next, 0 when nothing
size_t surge_question(Handle *self, const char **text)
{
    ArenaScope scope(self->arena);
    const auto &question = self->instance->scriptQuestion();
    *text = question.data();
    return question.size();
}
void surge_answer(Handle *self, const uint8_t *data, size_t size) { ArenaScope scope(self->arena); self->instance->scriptAnswer(data, size); }

void surge_note_on(Handle *self, int id, int key, float velocity, float cent)
{
    ArenaScope scope(self->arena);
    self->instance->flush(); // a note starts with the values it comes with
    self->instance->noteOn(id, key, velocity, cent);
}
void surge_note_off(Handle *self, int id) { ArenaScope scope(self->arena); self->instance->noteOff(id); }
void surge_choke(Handle *self) { ArenaScope scope(self->arena); self->instance->choke(); }
void surge_reset(Handle *self) { ArenaScope scope(self->arena); self->instance->reset(); }
void surge_transport(Handle *self, double quarters, float tempo, int playing, int jumped) { self->instance->transport(quarters, tempo, playing != 0, jumped != 0); }
void surge_tune(Handle *self, float frequency) { ArenaScope scope(self->arena); self->instance->tuneTo(frequency); }

// one block of BLOCK_SIZE, `input` two channels one after the other or null, `meter` gets the peaks and the voices
void surge_render(Handle *self, const float *input, float *output, float *meter)
{
    ArenaScope scope(self->arena);
    auto &synth = *self->instance->synth;
    self->instance->flush();
    synth.process_input = input != nullptr;
    if (input)
    {
        memcpy(synth.input[0], input, sizeof(float) * BLOCK_SIZE);
        memcpy(synth.input[1], input + BLOCK_SIZE, sizeof(float) * BLOCK_SIZE);
    }
    synth.process();
    memcpy(output, synth.output[0], sizeof(float) * BLOCK_SIZE);
    memcpy(output + BLOCK_SIZE, synth.output[1], sizeof(float) * BLOCK_SIZE);
    meter[0] = synth.vu_peak[0];
    meter[1] = synth.vu_peak[1];
    meter[2] = float(synth.storage.activeVoiceCount);
    meter[3] = float(self->instance->refused);
}
size_t surge_peak(Handle *self) { return arena_peak(self ? self->arena : nullptr); }
}
