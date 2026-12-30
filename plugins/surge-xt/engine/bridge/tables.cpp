#include "tables.h"
#include "heap.h"
#include "scripts.h"
#include "WavetableScriptEvaluator.h"
#include <algorithm>
#include <cstring>
#include <memory>
#include <vector>

namespace odplug
{
// The tables of the wavetable scripts, for the device and the editor: "table <frames> <resolution> <script>" answers with its number, size and count,
// or a text with the error, "part <number> <byte>" with the samples from there on. The last few are kept, all devices share the worker
struct Generated { int id; int size, count; std::unique_ptr<float[]> samples; };
int askTable(const std::string &name, const std::string &rest, uint8_t *out, size_t capacity)
{
    static std::vector<Generated> tables;
    static int next = 1;
    if (name == "part")
    {
        char *end;
        const int id = int(strtol(rest.c_str(), &end, 10));
        const size_t from = size_t(strtol(end, nullptr, 10));
        for (const auto &it : tables)
        {
            const size_t bytes = size_t(it.size) * size_t(it.count) * sizeof(float);
            if (it.id != id || from >= bytes) continue;
            const size_t length = std::min(bytes - from, capacity);
            memcpy(out, reinterpret_cast<const uint8_t *>(it.samples.get()) + from, length);
            return int(length);
        }
        return -3;
    }
    char *end;
    const int frames = std::clamp(int(strtol(rest.c_str(), &end, 10)), 1, 256), base = int(strtol(end, &end, 10));
    std::string error;
    const auto before = scriptLimit;
    scriptLimit = 1000000000; // off the audio thread it may take its time
    Surge::WavetableScript::LuaWTEvaluator evaluator;
    evaluator.setErrorOut(&error);
    evaluator.setScript(*end ? end + 1 : "");
    evaluator.setResolution(size_t(Surge::WavetableScript::resolutionForResBase(base)));
    evaluator.setFrameCount(size_t(frames));
    auto made = evaluator.populateWavetable();
    scriptLimit = before;
    if (!made.ok)
    {
        if (error.empty()) error = "The script made no table";
        error = "!" + error;
        if (error.size() > capacity) error.resize(capacity);
        memcpy(out, error.data(), error.size());
        return int(error.size());
    }
    const int32_t head[] = {next, int32_t(made.header.n_samples), int32_t(made.header.n_tables)};
    if (tables.size() > 3) tables.erase(tables.begin());
    tables.push_back({next++, head[1], head[2], std::move(made.samples)});
    memcpy(out, head, sizeof head);
    return sizeof head;
}
}

// the worker of the device has these alone
extern "C" int surge_table(void *room, size_t size, const char *input, size_t length, uint8_t *out, size_t capacity)
{
    static odplug::Arena *memory = odplug::create_arena(room, size);
    odplug::ArenaScope scope(memory);
    const std::string question(input, length);
    const size_t gap = question.find(' ');
    return odplug::askTable(question.substr(0, gap), gap == std::string::npos ? "" : question.substr(gap + 1), out, capacity);
}
