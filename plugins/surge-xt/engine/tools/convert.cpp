// Native, next to the original's data folder:
//   convert describe <data>                every field with its range, default and names, for schema.json
//   convert library <data> <out>           all wavetables of the original and those that are only inside of patches
//   convert preview <library> <out>       the wavetables small enough for the displays of the editor
//   convert layout                         the interface of the original: where each control is, with its image and colours
//   convert presets <data> <library>       the factory patches as values of the fields
//   convert parts <data>                   the factory presets of the effects and the modulators
//   convert compare <data> <library> [n m] plays every patch with the original and as the preset, part n of m
#include "instance.h"
#include "values.h"
#include "SkinModel.h"
#include "FxPresetAndClipboardManager.h"
#include "ModulatorPresetManager.h"
#include "Effect.h"
#include <cmath>
#include <cstdio>
#include <cstring>
#include <filesystem>
#include <fstream>
#include <map>

using namespace odplug;
namespace stdfs = std::filesystem;

struct Layer : SurgeSynthesizer::PluginLayer
{
    void surgeParameterUpdated(const SurgeSynthesizer::ID &, float) override {}
    void surgeMacroUpdated(long, float) override {}
};
static Layer layer;
extern "C" [[noreturn]] void surge_abort(int) { std::abort(); }

// The device starts like the original does, with its "Init Saw". A patch older than Surge 1.9 has no volume and leaves that of the one before,
// here it is that of the start.
static SurgeSynthesizer *startup(const std::string &data)
{
    auto *synth = new SurgeSynthesizer(&layer, data);
    synth->setSamplerate(48000.f);
    return synth;
}

static void load(SurgeSynthesizer &synth, const std::string &path, const std::string &name)
{
    static const float volume = synth.storage.getPatch().volume.val.f;
    synth.storage.getPatch().volume.val.f = volume;
    synth.loadPatchByPath(path.c_str(), -1, name.c_str());
}

static int describe(const std::string &data)
{
    auto *instance = new Instance(48000.f); // makes the table
    (void)instance;
    auto &synth = *startup(data);
    auto &patch = synth.storage.getPatch();
    printf("[\n");
    for (size_t index = 0; index < fields().size(); index++)
    {
        const auto &field = fields()[index];
        printf("%s{\"path\":%s,\"keys\":[", index ? ",\n" : "", json(field.path).c_str());
        for (size_t at = 0; at < field.keys.size(); at++) printf("%s%d", at ? "," : "", field.keys[at]);
        printf("],\"kind\":%d,\"role\":%d,\"plain\":%s,\"scaling\":%d,\"min\":%s,\"max\":%s,\"unit\":%s,\"default\":%s", int(field.kind), int(field.role),
               isPlain(field) ? "true" : "false", int(field.scaling), digits(toField(field, field.min)).c_str(), digits(toField(field, field.max)).c_str(),
               json(field.unit).c_str(), field.kind == Kind::Text || field.kind == Kind::Sample || field.kind == Kind::Input ? "0" : digits(read(synth, field)).c_str());
        if (field.param >= 0)
        {
            auto &p = *patch.param_ptr[field.param];
            printf(",\"id\":%d,\"type\":%d,\"name\":%s,\"storage\":%s", p.id, p.ctrltype, json(p.get_full_name()).c_str(), json(p.get_storage_name()).c_str());
            if (field.kind == Kind::Integer && field.param != patch.fx_disable.id && int64_t(p.val_max.i) - p.val_min.i < 64)
            {
                printf(",\"labels\":[");
                const int before = p.val.i;
                for (int v = p.val_min.i; v <= p.val_max.i; v++)
                {
                    p.val.i = v;
                    printf("%s%s", v > p.val_min.i ? "," : "", json(p.get_display()).c_str());
                }
                p.val.i = before;
                printf("]");
            }
        }
        printf("}");
    }
    printf("\n]\n");
    return 0;
}

struct Entry
{
    std::string name;
    int size, count, flags;
    std::vector<uint8_t> data;
};

static Entry entryOf(const std::string &name, Wavetable &table)
{
    Entry entry{name, table.size, table.data_n_tables, table.flags, {}};
    const bool sixteen = (table.flags & wtf_int16) != 0;
    const size_t row = size_t(table.size) * (sixteen ? 2 : 4);
    entry.data.resize(row * size_t(entry.count));
    for (int j = 0; j < entry.count; j++)
        memcpy(entry.data.data() + row * size_t(j), sixteen ? (void *)&table.TableI16WeakPointers[0][j][FIRoffsetI16] : (void *)table.TableF32WeakPointers[0][j], row);
    return entry;
}

static bool sameSamples(const Entry &a, const Entry &b)
{
    return a.size == b.size && a.count == b.count && (a.flags & (wtf_int16 | wtf_int16_is_16)) == (b.flags & (wtf_int16 | wtf_int16_is_16)) && a.data == b.data;
}

struct PatchFile { std::string name, group; stdfs::path path; };

static std::vector<PatchFile> patches(const std::string &data)
{
    std::vector<PatchFile> list;
    const auto root = stdfs::path(data) / "patches_factory";
    for (const auto &item : stdfs::recursive_directory_iterator(root))
        if (item.path().extension() == ".fxp") list.push_back({item.path().stem().string(), stdfs::relative(item.path().parent_path(), root).string(), item.path()});
    std::sort(list.begin(), list.end(), [](const PatchFile &a, const PatchFile &b) { return a.group != b.group ? a.group < b.group : a.name < b.name; });
    return list;
}

static bool usesTable(SurgeSynthesizer &synth, int s, int o) { return uses_wavetabledata(synth.storage.getPatch().scene[s].osc[o].type.val.i); }

static int makeLibrary(const std::string &data, const std::string &out)
{
    auto *synth = new SurgeSynthesizer(&layer, data);
    synth->setSamplerate(48000.f);
    auto &storage = synth->storage;
    std::vector<Entry> entries;
    for (int id : storage.wtOrdering)
    {
        const auto &item = storage.wt_list[id];
        const auto path = item.path.string();
        const auto root = (stdfs::path(data) / "wavetables").string() + "/";
        if (path.rfind(root, 0) != 0) continue;
        auto &osc = storage.getPatch().scene[0].osc[0];
        osc.type.val.i = ot_wavetable;
        storage.load_wt(id, &osc.wt, &osc);
        auto entry = entryOf(stdfs::path(path.substr(root.size())).replace_extension().string(), osc.wt);
        fprintf(stderr, "%s %d x %d flags %d\n", entry.name.c_str(), entry.count, entry.size, entry.flags);
        entries.push_back(std::move(entry));
    }
    const size_t factory = entries.size();
    for (const auto &patch : patches(data))
    {
        load(*synth, patch.path.string(), patch.name);
        for (int s = 0; s < n_scenes; s++) for (int o = 0; o < n_oscs; o++)
        {
            auto &wt = storage.getPatch().scene[s].osc[o].wt;
            if (!usesTable(*synth, s, o) || !wt.everBuilt) continue;
            auto entry = entryOf("", wt);
            bool known = false;
            for (const auto &other : entries) known |= sameSamples(other, entry);
            if (known) continue;
            entry.name = "Patches/" + patch.name;
            int number = 1;
            for (const auto &other : entries) if (other.name.rfind(entry.name, 0) == 0) number++;
            if (number > 1) entry.name += " " + std::to_string(number);
            entries.push_back(std::move(entry));
        }
    }
    std::vector<uint8_t> bytes(4 + entries.size() * 20);
    auto put = [&](size_t at, uint32_t value) { memcpy(bytes.data() + at, &value, 4); };
    put(0, uint32_t(entries.size()));
    for (size_t index = 0; index < entries.size(); index++)
    {
        const auto &entry = entries[index];
        const size_t at = 4 + index * 20;
        put(at, uint32_t(bytes.size()));
        put(at + 4, uint32_t(entry.size));
        put(at + 8, uint32_t(entry.count));
        put(at + 12, uint32_t(entry.flags));
        bytes.insert(bytes.end(), entry.name.begin(), entry.name.end());
        bytes.push_back(0);
        while (bytes.size() % 4) bytes.push_back(0);
        put(at + 16, uint32_t(bytes.size()));
        bytes.insert(bytes.end(), entry.data.begin(), entry.data.end());
        while (bytes.size() % 4) bytes.push_back(0);
    }
    std::ofstream(out, std::ios::binary).write(reinterpret_cast<char *>(bytes.data()), long(bytes.size()));
    printf("%zu wavetables, %zu of them only in patches, %.2f MB\n", entries.size(), entries.size() - factory, double(bytes.size()) / 1e6);
    return 0;
}

static std::vector<uint8_t> file(const std::string &path);
static int makePreview(const std::string &from, const std::string &out)
{
    const auto library = file(from);
    setLibrary(library.data(), library.size());
    constexpr int MostSamples = 128, MostFrames = 16;
    std::vector<uint8_t> bytes(4 + size_t(libraryCount()) * 20);
    auto put = [&](size_t at, uint32_t value) { memcpy(bytes.data() + at, &value, 4); };
    put(0, uint32_t(libraryCount()));
    for (int index = 0; index < libraryCount(); index++)
    {
        const auto table = libraryAt(index);
        const int size = std::min(table.size, MostSamples), count = std::min(table.count, MostFrames), step = table.size / size;
        const size_t at = 4 + size_t(index) * 20;
        put(at, uint32_t(bytes.size()));
        put(at + 4, uint32_t(size));
        put(at + 8, uint32_t(count));
        put(at + 12, uint32_t(table.flags));
        bytes.insert(bytes.end(), table.name, table.name + strlen(table.name) + 1);
        while (bytes.size() % 4) bytes.push_back(0);
        put(at + 16, uint32_t(bytes.size()));
        for (int frame = 0; frame < count; frame++)
        {
            const int source = count > 1 ? int(std::lround(double(frame) * (table.count - 1) / (count - 1))) : 0;
            for (int sample = 0; sample < size; sample++)
            {
                long sum = 0;
                for (int n = 0; n < step; n++) sum += table.data[source * table.size + sample * step + n];
                const auto value = int16_t(sum / step);
                bytes.push_back(uint8_t(value & 255));
                bytes.push_back(uint8_t((value >> 8) & 255));
            }
        }
        while (bytes.size() % 4) bytes.push_back(0);
    }
    std::ofstream(out, std::ios::binary).write(reinterpret_cast<char *>(bytes.data()), long(bytes.size()));
    printf("%d previews, %.2f MB\n", libraryCount(), double(bytes.size()) / 1e6);
    return 0;
}

static int layout()
{
    using namespace Surge::Skin;
    printf("[\n");
    bool first = true;
    auto ids = Connector::allConnectorIDs();
    std::sort(ids.begin(), ids.end());
    for (const auto &id : ids)
    {
        auto it = Connector::connectorByID(id);
        float x = it.payload->posx, y = it.payload->posy;
        for (auto parent = it.payload->parentId; !parent.empty();)
        {
            auto group = Connector::connectorByID(parent);
            x += group.payload->posx;
            y += group.payload->posy;
            parent = group.payload->parentId;
        }
        const auto rows = it.getProperty(Component::ROWS), columns = it.getProperty(Component::COLUMNS);
        printf("%s{\"id\":%s,\"parent\":%s,\"component\":%s,\"x\":%g,\"y\":%g,\"w\":%g,\"h\":%g,\"style\":%d,\"image\":%d,\"rows\":%d,\"columns\":%d,\"offset\":%d}",
               first ? "" : ",\n", json(id).c_str(), json(it.payload->parentId).c_str(), json(it.payload->defaultComponent.payload->internalClassname).c_str(), x, y, it.payload->w, it.payload->h,
               it.payload->controlStyleFlags, atoi(it.getProperty(Component::BACKGROUND).c_str()), atoi(rows.c_str()), atoi(columns.c_str()),
               atoi(it.getProperty(Component::FRAME_OFFSET).c_str()));
        first = false;
    }
    printf("\n]\n");
    return 0;
}

static std::vector<uint8_t> file(const std::string &path)
{
    std::ifstream in(path, std::ios::binary);
    return {std::istreambuf_iterator<char>(in), {}};
}

static std::string tableName(SurgeSynthesizer &synth, int s, int o, int &flags)
{
    flags = -1;
    auto &wt = synth.storage.getPatch().scene[s].osc[o].wt;
    if (!usesTable(synth, s, o) || !wt.everBuilt) return "";
    const auto entry = entryOf("", wt);
    for (int index = 0; index < libraryCount(); index++)
    {
        const auto info = libraryAt(index);
        const int format = wtf_int16 | wtf_int16_is_16;
        if (info.size != entry.size || info.count != entry.count || (info.flags & format) != (entry.flags & format)) continue;
        if (memcmp(info.data, entry.data.data(), entry.data.size()) != 0) continue;
        if (info.flags != entry.flags) flags = entry.flags;
        return info.name;
    }
    return "?";
}

struct Value { bool isText; std::string text; float number; };

// the fields of a loaded patch that are not at their defaults
static std::map<int, Value> valuesOf(SurgeSynthesizer &synth, const std::vector<float> &defaults)
{
    std::map<int, Value> values;
    for (size_t index = 0; index < fields().size(); index++)
    {
        const auto &field = fields()[index];
        if (field.kind == Kind::Sample || field.kind == Kind::Input) continue;
        if (field.kind == Kind::Play && field.role != Role::Macro && field.role != Role::MacroBipolar) continue;
        int flags = -1;
        if (field.kind == Kind::Text)
        {
            const auto text = field.role == Role::Wavetable ? tableName(synth, field.scene, field.index, flags) : writeText(synth.storage, field);
            if (text == "?") fprintf(stderr, "a wavetable is missing in the library\n");
            std::string standard;
            if (field.role == Role::MacroName) standard = "-";
            if (!text.empty() && text != standard) values[int(index)] = {true, text, 0.f};
            continue;
        }
        float value = read(synth, field);
        if (field.role == Role::TableFlags)
        {
            tableName(synth, field.scene, field.index, flags);
            value = float(flags);
        }
        // as many digits as the file keeps
        value = strtof(digits(value).c_str(), nullptr);
        if (std::fabs(value - defaults[index]) > 1e-6f * std::max(1.f, std::fabs(value))) values[int(index)] = {false, "", value};
    }
    return values;
}

static std::vector<float> defaultValues(const std::string &data)
{
    auto *instance = new Instance(48000.f); // makes the table
    (void)instance;
    auto *synth = startup(data);
    std::vector<float> defaults;
    for (const auto &field : fields())
        defaults.push_back(field.kind == Kind::Text || field.kind == Kind::Sample || field.kind == Kind::Input ? 0.f : strtof(digits(read(*synth, field)).c_str(), nullptr));
    return defaults;
}

static int makePresets(const std::string &data)
{
    const auto defaults = defaultValues(data);
    auto *synth = new SurgeSynthesizer(&layer, data);
    synth->setSamplerate(48000.f);
    printf("[\n");
    bool first = true;
    for (const auto &patch : patches(data))
    {
        load(*synth, patch.path.string(), patch.name);
        printf("%s{\"name\":%s,\"group\":%s,\"author\":%s,\"license\":%s,\"comment\":%s,\"values\":{", first ? "" : ",\n", json(patch.name).c_str(), json(patch.group).c_str(),
               json(synth->storage.getPatch().author).c_str(), json(synth->storage.getPatch().license).c_str(), json(synth->storage.getPatch().comment).c_str());
        first = false;
        bool comma = false;
        for (const auto &[index, value] : valuesOf(*synth, defaults))
        {
            const auto &field = fields()[index];
            const bool isSwitch = field.kind == Kind::Switch || field.role == Role::MacroBipolar;
            printf("%s%s:%s", comma ? "," : "", json(field.path).c_str(), value.isText ? json(value.text).c_str() : isSwitch ? (value.number > 0.5f ? "true" : "false") : digits(value.number).c_str());
            comma = true;
        }
        printf("}}");
    }
    printf("\n]\n");
    return 0;
}

static void seed(SurgeSynthesizer &synth)
{
    static const int number = getenv("SURGE_SEED") ? atoi(getenv("SURGE_SEED")) : 1;
    srand(unsigned(number));
    synth.storage.rngGen.g.seed(unsigned(number));
}

// a chord with a second scene's range, then its release
template <typename Note, typename Block> static std::vector<float> play(Note note, Block block)
{
    std::vector<float> out;
    const int keys[] = {36, 48, 60, 64, 67};
    for (int at = 0; at < 1500; at++)
    {
        for (int n = 0; n < 5; n++)
        {
            if (at == 4 + n * 60) note(true, keys[n], n + 1);
            if (at == 900 + n * 20) note(false, keys[n], n + 1);
        }
        const float *samples = block();
        out.insert(out.end(), samples, samples + BLOCK_SIZE);
        out.insert(out.end(), samples + BLOCK_SIZE, samples + BLOCK_SIZE * 2);
    }
    return out;
}

static double level(const std::vector<float> &a)
{
    double sum = 0.0;
    for (float x : a) sum += double(x) * x;
    return 10.0 * std::log10(sum / double(a.size()) + 1e-12);
}

static double difference(const std::vector<float> &a, const std::vector<float> &b)
{
    double sum = 0.0;
    for (size_t at = 0; at < a.size(); at++) sum += double(a[at] - b[at]) * (a[at] - b[at]);
    return 10.0 * std::log10(sum / double(a.size()) + 1e-12);
}

static std::vector<float> original(const std::string &data, const PatchFile &patch)
{
    srand(1);
    auto *synth = new SurgeSynthesizer(&layer, data);
    synth->setSamplerate(48000.f);
    synth->audio_processing_active = true;
    synth->time_data.tempo = 120.0;
    synth->time_data.ppqPos = 0.0;
    synth->resetStateFromTimeData();
    load(*synth, patch.path.string(), patch.name);
    seed(*synth);
    float block[BLOCK_SIZE * 2];
    auto out = play([&](bool on, int key, int id) { on ? synth->playNote(0, char(key), 100, 0, id) : synth->releaseNote(0, char(key), 0); },
        [&]() {
            synth->time_data.ppqPos += double(BLOCK_SIZE) * 120.0 / (60.0 * 48000.0);
            synth->process();
            memcpy(block, synth->output[0], sizeof(float) * BLOCK_SIZE);
            memcpy(block + BLOCK_SIZE, synth->output[1], sizeof(float) * BLOCK_SIZE);
            return block;
        });
    delete synth;
    return out;
}

// says what differs inside, with SURGE_DIFF set
static void explain(SurgeSynthesizer &a, SurgeSynthesizer &b, const std::string &name)
{
    auto &p = a.storage.getPatch(), &q = b.storage.getPatch();
    auto say = [&](const std::string &what, double x, double y) { if (x != y) printf("  %s: %s %.9g %.9g\n", name.c_str(), what.c_str(), x, y); };
    for (size_t id = 0; id < p.param_ptr.size(); id++)
    {
        const auto &x = *p.param_ptr[id], &y = *q.param_ptr[id];
        const std::string at = x.get_storage_name();
        if (x.ctrltype != ct_osc_feedback) say(at + " type", x.ctrltype, y.ctrltype);
        if (x.ctrltype == ct_none) continue;
        const double u = x.valtype == vt_float ? x.val.f : x.valtype == vt_bool ? x.val.b : x.val.i, v = y.valtype == vt_float ? y.val.f : y.valtype == vt_bool ? y.val.b : y.val.i;
        if (std::fabs(u - v) > 2e-5 * std::max(1.0, std::fabs(u))) say(at, u, v);
        if (x.can_temposync()) say(at + " sync", x.temposync, y.temposync);
        if (x.can_extend_range()) say(at + " extend", x.extend_range, y.extend_range);
        if (x.can_be_absolute()) say(at + " absolute", x.absolute, y.absolute);
        if (x.can_deactivate()) say(at + " off", x.deactivated, y.deactivated);
        if (x.has_deformoptions()) say(at + " deform", x.deform_type, y.deform_type);
        say(at + " porta", x.porta_constrate + 2 * x.porta_gliss + 4 * x.porta_retrigger + 8 * x.porta_curve, y.porta_constrate + 2 * y.porta_gliss + 4 * y.porta_retrigger + 8 * y.porta_curve);
    }
    say("global routes", double(p.modulation_global.size()), double(q.modulation_global.size()));
    for (int s = 0; s < n_scenes; s++)
    {
        say("scene routes", double(p.scene[s].modulation_scene.size()), double(q.scene[s].modulation_scene.size()));
        say("voice routes", double(p.scene[s].modulation_voice.size()), double(q.scene[s].modulation_voice.size()));
        for (int m = 0; m < n_modsources; m++)
        {
            auto *x = p.scene[s].modsources[m], *y = q.scene[s].modsources[m];
            if (x && y && (m < ms_lfo1 || m > ms_slfo6) && m < ms_random_bipolar) say("source " + std::to_string(m), x->get_output(0), y->get_output(0));
        }
        for (int o = 0; o < n_oscs; o++)
        {
            const auto &x = p.scene[s].osc[o], &y = q.scene[s].osc[o];
            if (uses_wavetabledata(x.type.val.i))
            {
                say("table size", x.wt.size, y.wt.size);
                say("table count", x.wt.n_tables, y.wt.n_tables);
                say("table flags", x.wt.flags, y.wt.flags);
            }
            say("extra", x.extraConfig.nData, y.extraConfig.nData);
            for (int n = 0; n < x.extraConfig.nData; n++) if (std::fabs(x.extraConfig.data[n] - y.extraConfig.data[n]) > 1e-5) say("extra " + std::to_string(n), x.extraConfig.data[n], y.extraConfig.data[n]);
        }
    }
    for (const auto &field : fields())
    {
        if (field.role != Role::None && isPlain(field) && field.kind != Kind::Text) say(field.path, settingOf(a.storage, field), settingOf(b.storage, field));
        if (field.kind == Kind::Text && field.role != Role::Wavetable && writeText(a.storage, field) != writeText(b.storage, field)) printf("  %s: %s differs\n", name.c_str(), field.path.c_str());
    }
}

static int compare(const std::string &data, int part, int parts)
{
    const auto defaults = defaultValues(data);
    auto *loader = new SurgeSynthesizer(&layer, data);
    loader->setSamplerate(48000.f);
    const auto list = patches(data);
    for (size_t at = size_t(part); at < list.size(); at += size_t(parts))
    {
        const auto &patch = list[at];
        const auto first = original(data, patch), second = original(data, patch);
        load(*loader, patch.path.string(), patch.name);
        const auto values = valuesOf(*loader, defaults);
        srand(1);
        auto *instance = new Instance(48000.f);
        auto fill = [&](const std::map<int, Value> &preset) {
            for (int index = int(fields().size()) - 1; index >= 0; index--) // the order must not matter
            {
                const auto &field = fields()[index];
                const auto found = preset.find(index);
                if (field.kind == Kind::Text) { instance->text(index, found == preset.end() ? "" : found->second.text.c_str()); continue; }
                if (field.kind == Kind::Sample || field.kind == Kind::Input) continue;
                const float value = found == preset.end() ? defaults[index] : found->second.number;
                instance->number(index, instance->value(index, 2, value, 0.f));
            }
        };
        if (getenv("SURGE_SWITCH"))
        {
            // with another patch before, which must leave nothing behind
            const auto &other = list[(at + 100) % list.size()];
            load(*loader, other.path.string(), other.name);
            fill(valuesOf(*loader, defaults));
            instance->flush();
            instance->noteOn(1, 60, 0.8f, 0.f);
            for (int n = 0; n < 200; n++) instance->synth->process();
            load(*loader, patch.path.string(), patch.name);
            instance->reset();
        }
        fill(values);
        instance->flush();
        if (getenv("SURGE_SWITCH")) for (int n = 0; n < 200; n++) instance->synth->process();
        if (getenv("SURGE_DIFF")) explain(*loader, *instance->synth, patch.name);
        seed(*instance->synth);
        float block[BLOCK_SIZE * 2];
        const auto port = play([&](bool on, int key, int id) { on ? instance->noteOn(id, key, 100.f / 127.f, 0.f) : instance->noteOff(id); },
            [&]() {
                instance->transport(0.0, 120.f, false, false);
                instance->flush();
                instance->synth->process();
                memcpy(block, instance->synth->output[0], sizeof(float) * BLOCK_SIZE);
                memcpy(block + BLOCK_SIZE, instance->synth->output[1], sizeof(float) * BLOCK_SIZE);
                return block;
            });
        printf("%6.1f %6.1f %6.1f %6.1f  %s/%s\n", level(first), level(port), difference(first, second), difference(first, port), patch.group.c_str(), patch.name.c_str());
        fflush(stdout);
        delete instance->synth;
        delete instance;
    }
    return 0;
}

// the factory presets of the effects and of the modulators as values of the fields below one of them
static int makeParts(const std::string &data)
{
    const auto defaults = defaultValues(data);
    auto *synth = startup(data);
    auto &storage = synth->storage;
    auto below = [&](const std::string &prefix) {
        std::string out;
        for (int index = 0; index < int(fields().size()); index++)
        {
            const auto &field = fields()[index];
            if (field.path.rfind(prefix, 0) != 0 || field.kind == Kind::Sample || field.kind == Kind::Input) continue;
            const auto name = field.path.substr(prefix.size());
            if (name == "type" && prefix == "fx1.") continue;
            std::string value;
            if (field.kind == Kind::Text)
            {
                const auto values = valuesOf(*synth, defaults);
                const auto found = values.find(index);
                value = json(found == values.end() ? "" : found->second.text);
            }
            else if (field.kind == Kind::Switch) value = read(*synth, field) > 0.5f ? "true" : "false";
            else value = digits(read(*synth, field));
            // the editor writes these for what is not in the list
            if (value == "\"\"" || (field.kind == Kind::Options && value == "0")) continue;
            out += (out.empty() ? "" : ",") + json(name) + ":" + value;
        }
        return "{" + out + "}";
    };
    printf("{\"effects\":[");
    bool first = true;
    storage.fxUserPreset->doPresetRescan(&storage, true);
    for (int type = 1; type < n_fx_types; type++)
        for (const auto &preset : storage.fxUserPreset->getPresetsForSingleType(type))
        {
            if (!preset.isFactory) continue;
            auto &fx = storage.getPatch().fx[0];
            fx.type.val.i = type;
            storage.fxUserPreset->loadPresetOnto(preset, &storage, &fx);
                        printf("%s{\"type\":%d,\"name\":%s,\"values\":%s}", first ? "" : ",\n", type, json(preset.name).c_str(), below("fx1.").c_str());
            first = false;
        }
    printf("],\n\"modulators\":[");
    first = true;
    for (const auto &category : storage.modulatorPreset->getPresets(&storage, Surge::Storage::ModulatorPreset::PresetScanMode::FactoryOnly))
        for (const auto &preset : category.presets)
        {
            storage.modulatorPreset->loadPresetFrom(preset.path, &storage, 0, 0);
            printf("%s{\"group\":%s,\"name\":%s,\"values\":%s}", first ? "" : ",\n", json(category.path).c_str(), json(preset.name).c_str(), below("a.lfo1.").c_str());
            first = false;
        }
    printf("]}\n");
    return 0;
}

int main(int count, char **args)
{
    const std::string command = count > 1 ? args[1] : "";
    std::vector<uint8_t> library;
    if (command == "describe" && count > 2) return describe(args[2]);
    if (command == "layout") return layout();
    if (command == "parts" && count > 2) return makeParts(args[2]);
    if (command == "preview" && count > 3) return makePreview(args[2], args[3]);
    if (command == "library" && count > 3) return makeLibrary(args[2], args[3]);
    if (count > 3)
    {
        library = file(args[3]);
        setLibrary(library.data(), library.size());
        if (command == "presets") return makePresets(args[2]);
        if (command == "compare") return compare(args[2], count > 5 ? atoi(args[4]) : 0, count > 5 ? atoi(args[5]) : 1);
    }
    fprintf(stderr, "convert describe | library <data> <out> | presets <data> <library> | compare <data> <library> [part parts]\n");
    return 1;
}
