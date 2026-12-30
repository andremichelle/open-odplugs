#include "instance.h"
#include "FormulaModulationHelper.h"
#include "LuaSupport.h"
#include "SurgeMemoryPools.h"
#include "airwindows/AirWindowsEffect.h"
#include "heap.h"
#include "sst/waveshapers/WaveshaperConfiguration.h"
#include <cmath>

namespace odplug
{
namespace
{
struct Layer final : SurgeSynthesizer::PluginLayer
{
    void surgeParameterUpdated(const SurgeSynthesizer::ID &, float) override {}
    void surgeMacroUpdated(long, float) override {}
};
Layer layer;
std::vector<Field> *table = nullptr;

// what an effect takes, measured. Those not named here stay below a megabyte
size_t roomOf(int effect)
{
    switch (effect)
    {
    case fxt_neuron: return 9 << 20;
    case fxt_spring_reverb: return 6 << 20;
    case fxt_convolution: case fxt_floaty_delay: case fxt_reverb2: return 5 << 20;
    case fxt_ensemble: return 4 << 20;
    case fxt_delay: case fxt_reverb: case fxt_freqshift: return 3 << 20;
    case fxt_off: return 0;
    default: return 2 << 20;
    }
}

// A static inside of a function is made when it is first reached, which would be in the memory of the first instance, and is broken once
// that is gone. All of the engine that allocate are reached here, for the memory all instances share. (A search for the guards of such
// statics, _ZGV, in the object files lists them. Those of the texts of parameters are left out: only the worker of the editor asks for them.)
void prime()
{
    static bool done = false;
    if (done) return;
    done = true;
    ArenaScope shared(nullptr);
    Surge::Storage::getSurgeCommonBinaryResource("windows.wt");
    AirWindowsEffect::fxreg();
    AirWindowsEffect::fxregOrdering();
    sst::waveshapers::WaveshaperGroupName();
    fs::path("/").root_directory();
}
}

const std::vector<Field> &fields() { return *table; }

Instance::Instance(float sampleRate)
{
    prime();
    synth = new SurgeSynthesizer(&layer, SurgeStorage::skipPatchLoadDataPathSentinel);
    synth->setSamplerate(sampleRate);
    synth->audio_processing_active = true;
    synth->time_data.tempo = 120.0;
    synth->time_data.ppqPos = 0.0;
    synth->time_data.timeSigNumerator = 4;
    synth->time_data.timeSigDenominator = 4;
    synth->resetStateFromTimeData();
    // the constant list of the fields is shared, its first instance describes it
    if (table == nullptr)
    {
        ArenaScope shared(nullptr);
        table = new std::vector<Field>(makeFields(synth->storage.getPatch()));
    }
    const size_t count = table->size();
    values.resize(count);
    texts.resize(count);
    dirty.resize(count);
    held.reserve(128);
    for (auto &stage : pending) stage.reserve(count);
    for (size_t index = 0; index < count; index++) if ((*table)[index].role == Role::Modulation) modulationIndex = int(index);
}

Instance::Stage Instance::stageOf(const Field &field) const
{
    if (field.param >= 0 && field.kind == Kind::Integer)
    {
        const int type = synth->storage.getPatch().param_ptr[field.param]->ctrltype;
        if (type == ct_osctype || type == ct_fxtype) return Types;
        if (type == ct_filtertype) return Options;
        return Values;
    }
    if (field.kind == Kind::Options) return Options;
    if (field.kind == Kind::Switch && field.param >= 0 &&
        synth->storage.getPatch().param_ptr[field.param]->ctrltype == ct_bool_relative_switch) return Options;
    if (field.role == Role::FilterOffset) return Values;
    if (field.role == Role::Modulation || field.role == Role::TableFlags || field.role == Role::Script) return Late;
    if (field.kind == Kind::Text) return Texts;
    return field.param >= 0 || field.kind == Kind::Play ? Values : Settings;
}

void Instance::touch(int index)
{
    if (dirty[index]) return;
    dirty[index] = 1;
    pending[stageOf(fields()[index])].push_back(index);
}

void Instance::number(int index, float value)
{
    values[index] = value;
    touch(index);
}

void Instance::text(int index, const char *text)
{
    if (texts[index] == text) return;
    texts[index] = text;
    touch(index);
}

float Instance::value(int index, int kind, float value, float modulation) const
{
    const auto &field = fields()[index];
    const float range = field.max - field.min;
    float unit = value;
    if (kind != 0)
    {
        const float engine = kind == 2 ? toEngine(field, value) : value;
        if (!(std::fabs(modulation) > 0.f)) return engine;
        unit = (engine - field.min) / range;
    }
    if (std::fabs(modulation) > 0.f) unit += modulation;
    unit = std::min(std::max(unit, 0.f), 1.f);
    if (field.kind == Kind::Switch || field.role == Role::MacroBipolar) return unit >= 0.5f ? 1.f : 0.f;
    if (field.kind == Kind::Integer) return field.min + std::round(unit * range);
    return field.min + unit * range;
}

void Instance::flush()
{
    bool any = false;
    for (auto &stage : pending) any |= !stage.empty();
    if (!any) return;
    auto &storage = synth->storage;
    auto &patch = storage.getPatch();
    // a type decides what its parameters are, so they are all told again
    bool oscillators = false;
    if (refused != 0 && !pending[Types].empty()) // maybe there is room now
        for (int index = 0; index < int(fields().size()); index++)
        {
            const auto &field = fields()[index];
            if (field.param < 0 || field.kind != Kind::Integer) continue;
            const auto &param = *patch.param_ptr[field.param];
            if (param.ctrltype == ct_fxtype && (refused >> param.ctrlgroup_entry & 1) != 0) touch(index);
        }
    for (int index : pending[Types]) // the old ones go first
    {
        const auto &param = *patch.param_ptr[fields()[index].param];
        if (param.ctrltype != ct_fxtype || int(values[index]) == param.val.i) continue;
        for (auto &p : patch.fx[param.ctrlgroup_entry].p) p.clear_user_data();
        synth->fx[param.ctrlgroup_entry].reset();
    }
    size_t room = arena_room();
    for (int index : pending[Types])
    {
        const auto &field = fields()[index];
        dirty[index] = 0;
        auto &param = *patch.param_ptr[field.param];
        int type = std::min(std::max(int(values[index]), param.val_min.i), param.val_max.i);
        if (param.ctrltype == ct_fxtype)
        {
            const uint32_t bit = 1u << param.ctrlgroup_entry;
            refused &= ~bit;
            // twice, it is made once more to learn its parameters
            if (type != param.val.i && 2 * roomOf(type) > room)
            {
                type = fxt_off;
                refused |= bit;
            }
            if (type != param.val.i) room -= roomOf(type);
        }
        if (type == param.val.i) continue;
        const bool isOscillator = param.ctrltype == ct_osctype;
        if (isOscillator)
        {
            changeOscillator(storage, param.scene - 1, param.ctrlgroup_entry, type);
            oscillators = true;
        }
        else
        {
            const int slot = param.ctrlgroup_entry;
            changeEffect(storage, synth->fxsync[slot], type);
            synth->fx_reload[slot] = true;
            synth->load_fx_needed = true;
        }
        for (int other = 0; other < int(fields().size()); other++)
        {
            const auto &candidate = fields()[other];
            if (candidate.role == Role::Extra && isOscillator && candidate.scene == param.scene - 1 && candidate.index == param.ctrlgroup_entry) touch(other);
            if (candidate.param < 0 || (candidate.kind != Kind::Unit && candidate.kind != Kind::Options)) continue;
            const auto &p = *patch.param_ptr[candidate.param];
            if (p.ctrlgroup == param.ctrlgroup && p.ctrlgroup_entry == param.ctrlgroup_entry && p.scene == param.scene) touch(other);
        }
    }
    pending[Types].clear();
    if (oscillators) storage.memoryPools->resetOscillatorPools(&storage);
    auto run = [this](Stage stage) {
        for (size_t at = 0; at < pending[stage].size(); at++)
        {
            const int index = pending[stage][at];
            dirty[index] = 0;
            apply(fields()[index], index);
        }
        pending[stage].clear();
    };
    run(Options);
    run(Values);
    if (synth->load_fx_needed)
    {
        // takes the parameters over and drops the modulation of an effect that changed
        synth->loadFx(false, false);
        touch(modulationIndex);
    }
    run(Settings);
    run(Texts);
    run(Late);
    // a wavetable oscillator that was given no table that exists plays the first one, it cannot play without
    if (oscillators)
        for (int s = 0; s < n_scenes; s++) for (int o = 0; o < n_oscs; o++)
        {
            auto &osc = patch.scene[s].osc[o];
            if (uses_wavetabledata(osc.type.val.i) && !osc.wt.everBuilt && libraryCount() > 0) loadLibraryTable(storage, s, o, libraryAt(0).name);
        }
    if (oscillators) synth->switch_toggled_queued = true;
    started = true;
}

void Instance::apply(const Field &field, int index)
{
    auto &storage = synth->storage;
    auto &patch = storage.getPatch();
    if (field.kind == Kind::Text)
    {
        switch (field.role)
        {
        case Role::Scale: scale = texts[index]; retune(); return;
        case Role::Mapping: mapping = texts[index]; retune(); return;
        case Role::Wavetable: loadTable(field.scene, field.index); return;
        case Role::Script:
        {
            readText(storage, field, texts[index].c_str());
            auto &script = scripts[field.scene][field.index];
            script.wanted = !texts[index].empty();
            if (script.wanted || script.data.empty()) return;
            std::vector<float>().swap(script.data);
            loadTable(field.scene, field.index);
            return;
        }
        case Role::Formula:
            Surge::Formula::removeFunctionsAssociatedWith(&storage, &patch.formulamods[field.scene][field.index]);
            readText(storage, field, texts[index].c_str());
            return;
        default: readText(storage, field, texts[index].c_str()); return;
        }
    }
    const float value = values[index];
    if (field.param >= 0 && (field.kind == Kind::Unit || field.kind == Kind::Options))
    {
        auto *param = patch.param_ptr[field.param];
        // an effect that is about to be made takes its values from here
        if (param->ctrlgroup == cg_FX && synth->fx_reload[param->ctrlgroup_entry])
        {
            auto &fx = synth->fxsync[param->ctrlgroup_entry];
            const int at = int(param - patch.fx[param->ctrlgroup_entry].p);
            param = at >= 0 && at < n_fx_params ? &fx.p[at] : param;
        }
        if (param->ctrltype == ct_none) return;
        if (field.kind == Kind::Options) applyOptions(*param, int(value));
        // not by set_value_f01, which moves a value in tempo sync to a note length near it
        else if (param->valtype == vt_float) param->val.f = param->val_min.f + value * (param->val_max.f - param->val_min.f);
        else param->set_value_f01(value);
        return;
    }
    if (field.param >= 0) applyNumber(field, value);
    else if (field.role == Role::FrameSize) loadTable(field.scene, field.index);
    else if (field.kind == Kind::Play)
    {
        auto wheel = [&](int source, float target) {
            for (auto &scene : patch.scene)
            {
                auto *controller = static_cast<ControllerModulationSource *>(scene.modsources[source]);
                if (started) controller->set_target(target);
                else controller->init(target);
            }
        };
        switch (field.role)
        {
        case Role::Macro: case Role::MacroBipolar:
        {
            auto *macro = static_cast<ControllerModulationSource *>(patch.scene[0].modsources[ms_ctrl1 + field.index]);
            const int valueIndex = field.role == Role::Macro ? index : index - 2; // value, name, bipolar
            macro->set_bipolar(values[valueIndex + 2] >= 0.5f);
            macro->set_target01(values[valueIndex]);
            if (!started) macro->init(macro->is_bipolar() ? 2.f * values[valueIndex] - 1.f : values[valueIndex]);
            break;
        }
        case Role::ModWheel: synth->modwheelCC = int(value * 127.f); wheel(ms_modwheel, value); break;
        case Role::PitchBend: storage.pitch_bend = value; wheel(ms_pitchbend, value); break;
        case Role::Aftertouch: synth->channelState[0].pressure = value; wheel(ms_aftertouch, value); break;
        case Role::Breath: wheel(ms_breath, value); break;
        case Role::Expression: wheel(ms_expression, value); break;
        case Role::Sustain:
            if ((value > 0.5f) != synth->channelState[0].hold) synth->channelController(0, 64, value > 0.5f ? 127 : 0);
            wheel(ms_sustain, value);
            break;
        default: break;
        }
    }
    else
    {
        applySetting(storage, field, int(value));
        const bool ofScript = field.role == Role::ScriptFrames || field.role == Role::ScriptSize;
        if (ofScript && !patch.scene[field.scene].osc[field.index].wavetable_script.empty()) scripts[field.scene][field.index].wanted = true;
    }
}

void Instance::applyNumber(const Field &field, float value)
{
    auto &storage = synth->storage;
    auto &patch = storage.getPatch();
    auto &param = *patch.param_ptr[field.param];
    if (param.valtype == vt_float)
    {
        // the cutoff of filter 2 has two fields, and only one of them counts
        if (param.ctrlgroup == cg_FILTER && param.scene > 0)
        {
            auto &scene = patch.scene[param.scene - 1];
            if (&param == &scene.filterunit[1].cutoff && scene.f2_cutoff_is_offset.val.b != (field.role == Role::FilterOffset)) return;
        }
        param.val.f = std::min(std::max(value, param.val_min.f), param.val_max.f);
        return;
    }
    const int before = param.valtype == vt_bool ? int(param.val.b) : param.val.i;
    const int now = std::min(std::max(int(value), param.val_min.i), param.val_max.i);
    if (param.valtype == vt_bool) param.val.b = now != 0;
    else param.val.i = now;
    switch (param.ctrltype)
    {
    case ct_scenemode:
        synth->release_if_latched[0] = synth->release_if_latched[1] = true;
        synth->release_anyway[0] = synth->release_anyway[1] = false;
        break;
    case ct_polymode:
        if (before == pm_latch && now != pm_latch)
        {
            const int s = param.scene - 1;
            synth->release_if_latched[s] = synth->release_anyway[s] = true;
            for (auto *voice : synth->voices[s]) synth->channelState[voice->state.channel].keyState[voice->state.key].keystate = 0;
        }
        break;
    case ct_filtersubtype:
    {
        const int type = patch.param_ptr[param.id - 1]->val.i;
        int count = sst::filters::fut_subcount[type];
        if (type == sst::filters::fut_cytomic_svf) count = sst::filters::st_cytomic_allpass + 1;
        param.val.i = count == 0 ? 0 : std::min(count - 1, now);
        storage.subtypeMemory[param.scene - 1][param.ctrlgroup_entry][type] = param.val.i;
        synth->switch_toggled_queued = true;
        break;
    }
    case ct_filtertype:
        // its subtype may have been too high for the last one
        for (int index = 0; index < int(fields().size()); index++) if (fields()[index].param == param.id + 1 && fields()[index].kind == Kind::Integer) touch(index);
        synth->switch_toggled_queued = true;
        break;
    case ct_wstype: case ct_bool_mute: case ct_bool_solo: case ct_fbconfig: synth->switch_toggled_queued = true; break;
    case ct_bool_relative_switch:
    {
        if (before == now) break;
        auto &cutoff = patch.scene[param.scene - 1].filterunit[1].cutoff;
        cutoff.set_type(now ? ct_freq_mod : ct_freq_audible_with_tunability);
        cutoff.set_name(now ? "Offset" : "Cutoff");
        for (int index = 0; index < int(fields().size()); index++) if (fields()[index].param == cutoff.id) touch(index);
        break;
    }
    default: break;
    }
    if (&param == &patch.fx_disable) synth->fx_suspend_bitmask |= now & ~before;
}

void Instance::loadTable(int s, int o)
{
    auto &osc = synth->storage.getPatch().scene[s].osc[o];
    const auto &channels = tableSamples[s][o];
    int nameIndex = -1, sizeIndex = -1;
    for (int index = 0; index < int(fields().size()); index++)
    {
        const auto &field = fields()[index];
        if (field.scene != s || field.index != o) continue;
        if (field.role == Role::Wavetable) nameIndex = index;
        if (field.role == Role::FrameSize) sizeIndex = index;
        if (field.role == Role::TableFlags && values[index] >= 0.f) touch(index); // over those of the table
    }
    const auto &script = scripts[s][o];
    if (channels.empty() && !script.data.empty())
    {
        wt_header header{};
        memcpy(header.tag, "vawt", 4);
        header.n_samples = script.size;
        header.n_tables = uint16_t(script.data.size() / size_t(script.size));
        const size_t frame = (size_t(header.n_samples) * 2 + 32 * 13) * 6, most = arena_room() / frame;
        if (most < 8) return;
        header.n_tables = uint16_t(std::min(size_t(header.n_tables), most - 4));
        osc.wt.BuildWT(const_cast<float *>(script.data.data()), header, false);
        osc.wt.queue_id = -1;
        osc.wavetable_display_name = "Scripted Wavetable";
        return;
    }
    if (channels.empty())
    {
        loadLibraryTable(synth->storage, s, o, texts[nameIndex].c_str());
        return;
    }
    // a wavetable of frames, or a sample when it does not come in frames
    const int frames = int(channels[0].size());
    int bits = int(values[sizeIndex]);
    const bool automatic = bits < 2;
    if (automatic) bits = frames % 2048 == 0 && frames <= 2048 * 256 ? 11 : 0;
    wt_header header{};
    memcpy(header.tag, "vawt", 4);
    if (bits > 0)
    {
        header.n_samples = 1 << bits;
        header.n_tables = uint16_t(std::min(max_subtables, frames >> bits));
    }
    else
    {
        int window = 1024;
        while (window * 4 > frames && window > 8) window /= 2;
        header.n_samples = window;
        header.n_tables = uint16_t(std::min(max_subtables - 3, frames / window));
        header.flags = wtf_is_sample;
    }
    if (header.n_tables == 0) return;
    // of what the memory has no room for, only the start
    const size_t frame = (size_t(header.n_samples) * 2 + 32 * 13) * 6, most = arena_room() / frame;
    if (most < 8) return;
    header.n_tables = uint16_t(std::min(size_t(header.n_tables), most - 4));
    osc.wt.BuildWT(const_cast<float *>(channels[0].data()), header, bits == 0);
    osc.wt.queue_id = -1;
    osc.wavetable_display_name = "Sample";
}

const std::string &Instance::scriptQuestion()
{
    auto &job = scriptJob;
    job.question.clear();
    if (job.scene >= 0)
    {
        job.question = "part " + std::to_string(job.id) + " " + std::to_string(job.loaded);
        return job.question;
    }
    for (int s = 0; s < n_scenes; s++) for (int o = 0; o < n_oscs; o++)
    {
        const auto &osc = synth->storage.getPatch().scene[s].osc[o];
        if (!scripts[s][o].wanted || !uses_wavetabledata(osc.type.val.i)) continue;
        scripts[s][o].wanted = false;
        job.scene = s;
        job.osc = o;
        job.id = 0;
        job.question = "table " + std::to_string(osc.wavetable_script_nframes) + " " + std::to_string(osc.wavetable_script_res_base) + " " + osc.wavetable_script;
        return job.question;
    }
    return job.question;
}

void Instance::scriptAnswer(const uint8_t *data, size_t size)
{
    auto &job = scriptJob;
    if (job.scene < 0) return;
    auto end = [&] {
        job.scene = -1;
        std::vector<float>().swap(job.data);
    };
    auto &script = scripts[job.scene][job.osc];
    if (!data || size == 0 || script.wanted) return end(); // another text came meanwhile
    if (job.id == 0)
    {
        int32_t head[3];
        if (size != sizeof head) return end();
        memcpy(head, data, sizeof head);
        const size_t count = size_t(head[1]) * size_t(head[2]);
        if (count == 0 || arena_room() < count * sizeof(float) * 4) return end();
        job.id = head[0];
        job.size = head[1];
        job.loaded = 0;
        job.data.resize(count);
        return;
    }
    const size_t bytes = std::min(size, job.data.size() * sizeof(float) - job.loaded);
    memcpy(reinterpret_cast<uint8_t *>(job.data.data()) + job.loaded, data, bytes);
    job.loaded += bytes;
    if (job.loaded < job.data.size() * sizeof(float)) return;
    script.size = job.size;
    script.data = std::move(job.data);
    const int scene = job.scene, osc = job.osc;
    end();
    loadTable(scene, osc);
}

void Instance::sample(int index, std::vector<std::vector<float>> &&channels, float sampleRate)
{
    const auto &field = fields()[index];
    if (field.role == Role::WavetableSample)
    {
        tableSamples[field.scene][field.index] = std::move(channels);
        loadTable(field.scene, field.index);
        return;
    }
    auto &patch = synth->storage.getPatch();
    std::unordered_map<std::string, std::shared_ptr<std::vector<uint8_t>>> data;
    if (!channels.empty())
    {
        data["irname"] = ArbitraryBlockStorage::from_string("Impulse");
        data["samplerate"] = ArbitraryBlockStorage::from_float(sampleRate);
        data["left"] = ArbitraryBlockStorage::from_floats(channels[0]);
        if (channels.size() > 1) data["right"] = ArbitraryBlockStorage::from_floats(channels[1]);
    }
    synth->fxsync[field.index].user_data = data;
    patch.fx[field.index].user_data = data;
    synth->fx_reload_user_data[field.index] = true;
    synth->load_fx_needed = true;
}

void Instance::tuneTo(float frequency)
{
    if (std::fabs(frequency - baseFrequency) < 0.001f) return;
    baseFrequency = frequency;
    retune();
}

void Instance::retune()
{
    auto &storage = synth->storage;
    storage.getPatch().patchTuning.tuningStoredInPatch = false;
    try
    {
        if (scale.empty() && mapping.empty() && baseFrequency == 440.f)
        {
            storage.retuneTo12TETScaleC261Mapping();
            return;
        }
        const auto notes = scale.empty() ? Tunings::evenTemperament12NoteScale() : Tunings::parseSCLData(scale);
        const auto keys = mapping.empty() ? Tunings::startScaleOnAndTuneNoteTo(60, 69, baseFrequency) : Tunings::parseKBMData(mapping);
        storage.retuneAndRemapToScaleAndMapping(notes, keys);
    }
    catch (const std::exception &)
    {
        storage.retuneTo12TETScaleC261Mapping();
    }
}

void Instance::noteOn(int id, int key, float velocity, float cent)
{
    if (key < 0 || key > 127) return;
    if (held.size() < held.capacity()) held.push_back({id, key});
    synth->playNote(0, char(key), char(std::min(std::max(int(std::lround(velocity * 127.f)), 1), 127)), 0, id);
    if (cent != 0.f) synth->setNoteExpression(SurgeVoice::PITCH, id, int16_t(key), -1, cent / 100.f);
}

void Instance::noteOff(int id)
{
    int key = -1, others = 0;
    for (size_t at = 0; at < held.size(); at++)
    {
        if (held[at].id != id) continue;
        key = held[at].key;
        held.erase(held.begin() + long(at));
        break;
    }
    if (key < 0) return;
    for (const auto &note : held) others += note.key == key;
    // by its id where the same key sounds twice, by its key otherwise: a voice that was taken over goes by the first id
    if (others > 0) synth->releaseNoteByHostNoteID(id, 0);
    else synth->releaseNote(0, char(key), 0);
}

void Instance::choke()
{
    held.clear();
    synth->allNotesOff();
    for (auto &voices : synth->voices) for (auto *voice : voices) voice->uber_release();
}

void Instance::reset()
{
    held.clear();
    synth->stopSound();
}

void Instance::transport(double quarters, float tempo, bool playing, bool jumped)
{
    auto &time = synth->time_data;
    time.tempo = tempo;
    if (playing)
    {
        time.ppqPos = quarters;
        if (jumped) synth->resetStateFromTimeData();
    }
    else time.ppqPos += double(BLOCK_SIZE) * tempo / (60.0 * synth->storage.samplerate);
}
}
