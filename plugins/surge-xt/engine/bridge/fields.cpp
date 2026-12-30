#include "fields.h"
#include "ModulationSource.h"
#include "MSEGModulationHelper.h"
#include "FormulaModulationHelper.h"
#include "Effect.h"
#include "Oscillator.h"
#include <cmath>
#include <cstdio>
#include <cstring>
#include <map>

namespace odplug
{
namespace
{
struct Meaning { Scaling scaling; const char *unit; };

Meaning meaningOf(int type)
{
    switch (type)
    {
    case ct_freq_audible: case ct_freq_audible_deactivatable: case ct_freq_audible_deactivatable_hp:
    case ct_freq_audible_deactivatable_lp: case ct_freq_audible_with_tunability: case ct_freq_audible_very_low_minval: case ct_freq_hpf:
        return {Scaling::Note, "Hz"};
    case ct_envtime: case ct_envtime_deformable: case ct_envtime_deactivatable: case ct_envtime_lfodecay: case ct_portatime:
        return {Scaling::Octave, "s"};
    case ct_lforate: case ct_lforate_deactivatable:
        return {Scaling::Octave, "Hz"};
    case ct_decibel: case ct_decibel_narrow: case ct_decibel_narrow_extendable: case ct_decibel_attenuation: case ct_decibel_attenuation_clipper:
    case ct_decibel_attenuation_large: case ct_decibel_fmdepth: case ct_decibel_extendable: case ct_decibel_narrow_short_extendable:
        return {Scaling::Linear, "dB"};
    case ct_pitch: case ct_pitch_semi7bp: case ct_pitch_semi7bp_absolutable: case ct_freq_mod:
        return {Scaling::Linear, "st"};
    default: return {Scaling::Linear, "%"};
    }
}

bool hasOptions(const Parameter &p)
{
    return p.can_temposync() || p.can_extend_range() || p.can_be_absolute() || p.can_deactivate() || p.has_deformoptions() || p.has_portaoptions();
}

struct Maker
{
    SurgePatch &patch;
    std::vector<Field> fields{};
    std::string path{};
    std::vector<uint16_t> keys{};

    struct Group
    {
        Group(Maker &maker, const std::string &name, uint16_t key) : maker(maker), path(maker.path)
        {
            maker.path += name + ".";
            maker.keys.push_back(key);
        }
        ~Group()
        {
            maker.path = path;
            maker.keys.pop_back();
        }
        Maker &maker;
        std::string path;
    };

    Field &add(uint16_t key, const std::string &name, Kind kind, Role role = Role::None, int scene = 0, int index = 0, int slot = 0)
    {
        auto all = keys;
        all.push_back(key);
        fields.push_back({kind, role, path + name, all, -1, scene, index, slot, Scaling::Linear, 0.f, 1.f, ""});
        return fields.back();
    }

    void setting(uint16_t key, const std::string &name, Role role, float min, float max, int scene = 0, int index = 0)
    {
        auto &field = add(key, name, max > 1.f || min < 0.f ? Kind::Integer : Kind::Switch, role, scene, index);
        field.min = min;
        field.max = max;
    }

    void param(uint16_t key, const std::string &name, Parameter &p)
    {
        const auto meaning = meaningOf(p.ctrltype);
        auto &field = add(key, name, p.valtype == vt_float ? Kind::Number : p.valtype == vt_bool ? Kind::Switch : Kind::Integer);
        field.param = p.id;
        field.scene = p.scene;
        if (p.valtype == vt_float)
        {
            field.scaling = meaning.scaling;
            field.unit = meaning.unit;
            field.min = p.val_min.f;
            field.max = p.val_max.f;
            if (p.can_extend_range())
            {
                // some ranges grow, a value has to fit into its field either way
                const bool before = p.extend_range;
                for (bool extended : {true, false})
                {
                    p.set_extend_range(extended);
                    field.min = std::min(field.min, p.val_min.f);
                    field.max = std::max(field.max, p.val_max.f);
                }
                p.set_extend_range(before);
            }
        }
        else if (p.valtype == vt_int)
        {
            field.min = p.val_min.i;
            field.max = p.val_max.i;
        }
        if (hasOptions(p)) options(key + 100, name, p.id);
    }

    void options(uint16_t key, const std::string &name, int id)
    {
        auto &field = add(key, name + "Options", Kind::Options);
        field.param = id;
        field.max = 16777215.f;
    }

    void unit(uint16_t key, const std::string &name, Parameter &p)
    {
        add(key, name, Kind::Unit).param = p.id;
        options(key + 100, name, p.id);
    }

    void scene(int s)
    {
        auto &sc = patch.scene[s];
        Group group(*this, s == 0 ? "a" : "b", 20 + s);
        param(1, "octave", sc.octave);
        param(2, "pitch", sc.pitch);
        param(3, "portamento", sc.portamento);
        param(4, "playMode", sc.polymode);
        param(5, "fmRouting", sc.fm_switch);
        param(6, "fmDepth", sc.fm_depth);
        param(7, "drift", sc.drift);
        param(8, "noiseColor", sc.noise_colour);
        param(9, "keytrackRoot", sc.keytrack_root);
        param(10, "volume", sc.volume);
        param(11, "pan", sc.pan);
        param(12, "width", sc.width);
        for (int i = 0; i < n_send_slots; i++) param(13 + i, "send" + std::to_string(i + 1), sc.send_level[i]);
        param(17, "preFilterGain", sc.level_pfg);
        param(18, "bendUp", sc.pbrange_up);
        param(19, "bendDown", sc.pbrange_dn);
        param(20, "gain", sc.vca_level);
        param(21, "velocity", sc.vca_velsense);
        param(22, "feedback", sc.feedback);
        param(23, "filterConfiguration", sc.filterblock_configuration);
        param(24, "filterBalance", sc.filter_balance);
        param(25, "highpass", sc.lowcut);
        param(26, "waveshaper", sc.wsunit.type);
        param(27, "waveshaperDrive", sc.wsunit.drive);
        param(28, "filter2Offset", sc.f2_cutoff_is_offset);
        param(29, "filter2LinkResonance", sc.f2_link_resonance);
        setting(200, "monoPriority", Role::MonoPriority, 0, 3, s);
        setting(201, "monoEnvelope", Role::MonoEnvelope, 0, 1, s);
        setting(202, "onePerKey", Role::RepeatedKey, 0, 1, s);
        setting(203, "hardClip", Role::SceneClip, 1, 3, s);
        for (int o = 0; o < n_oscs; o++) oscillator(s, o);
        struct Channel { const char *name; Parameter &level, &mute, &solo, &route; };
        Channel channels[] = {{"osc1", sc.level_o1, sc.mute_o1, sc.solo_o1, sc.route_o1}, {"osc2", sc.level_o2, sc.mute_o2, sc.solo_o2, sc.route_o2},
            {"osc3", sc.level_o3, sc.mute_o3, sc.solo_o3, sc.route_o3}, {"ring12", sc.level_ring_12, sc.mute_ring_12, sc.solo_ring_12, sc.route_ring_12},
            {"ring23", sc.level_ring_23, sc.mute_ring_23, sc.solo_ring_23, sc.route_ring_23}, {"noise", sc.level_noise, sc.mute_noise, sc.solo_noise, sc.route_noise}};
        {
            Group mixer(*this, "mixer", 40);
            uint16_t key = 1;
            for (auto &channel : channels)
            {
                Group one(*this, channel.name, key++);
                param(1, "level", channel.level);
                param(2, "mute", channel.mute);
                param(3, "solo", channel.solo);
                param(4, "route", channel.route);
            }
        }
        for (int f = 0; f < n_filterunits_per_scene; f++)
        {
            Group filter(*this, "filter" + std::to_string(f + 1), 41 + f);
            auto &unit = sc.filterunit[f];
            param(1, "type", unit.type);
            param(2, "subtype", unit.subtype);
            param(3, "cutoff", unit.cutoff);
            param(4, "resonance", unit.resonance);
            param(5, "envelope", unit.envmod);
            param(6, "keytrack", unit.keytrack);
            if (f == 1)
            {
                // the cutoff of filter 2 as a distance to filter 1, a value of its own as its unit is another
                auto &offset = add(7, "offset", Kind::Number, Role::FilterOffset, s, 0);
                offset.param = unit.cutoff.id;
                offset.unit = "st";
                offset.min = -96.f;
                offset.max = 96.f;
            }
        }
        for (int e = 0; e < n_egs; e++)
        {
            Group envelope(*this, e == 0 ? "ampEnvelope" : "filterEnvelope", 43 + e);
            auto &adsr = sc.adsr[e];
            param(1, "attack", adsr.a);
            param(2, "decay", adsr.d);
            param(3, "sustain", adsr.s);
            param(4, "release", adsr.r);
            param(5, "attackShape", adsr.a_s);
            param(6, "decayShape", adsr.d_s);
            param(7, "releaseShape", adsr.r_s);
            param(8, "mode", adsr.mode);
        }
        for (int l = 0; l < n_lfos; l++)
        {
            Group lfo(*this, l < n_lfos_voice ? "lfo" + std::to_string(l + 1) : "sceneLfo" + std::to_string(l - n_lfos_voice + 1), 50 + l);
            auto &unit = sc.lfo[l];
            param(1, "type", unit.shape);
            param(2, "rate", unit.rate);
            param(3, "phase", unit.start_phase);
            param(4, "amplitude", unit.magnitude);
            param(5, "deform", unit.deform);
            param(6, "trigger", unit.trigmode);
            param(7, "unipolar", unit.unipolar);
            param(8, "delay", unit.delay);
            param(9, "attack", unit.attack);
            param(10, "hold", unit.hold);
            param(11, "decay", unit.decay);
            param(12, "sustain", unit.sustain);
            param(13, "release", unit.release);
            add(20, "steps", Kind::Text, Role::Steps, s, l);
            add(21, "mseg", Kind::Text, Role::Mseg, s, l);
            add(22, "formula", Kind::Text, Role::Formula, s, l);
            add(23, "names", Kind::Text, Role::LfoNames, s, l);
            setting(24, "extraRange", Role::LfoRange, 0, 1, s, l);
        }
    }

    void oscillator(int s, int o)
    {
        Group group(*this, "osc" + std::to_string(o + 1), 30 + o);
        auto &osc = patch.scene[s].osc[o];
        param(1, "type", osc.type);
        param(2, "octave", osc.octave);
        param(3, "pitch", osc.pitch);
        for (int i = 0; i < n_osc_params; i++) unit(10 + i, "p" + std::to_string(i + 1), osc.p[i]);
        param(20, "keytrack", osc.keytrack);
        param(21, "retrigger", osc.retrigger);
        add(30, "wavetable", Kind::Text, Role::Wavetable, s, o);
        add(31, "sample", Kind::Sample, Role::WavetableSample, s, o);
        auto &size = add(32, "frameSize", Kind::Integer, Role::FrameSize, s, o);
        size.min = 0;
        size.max = 12;
        add(33, "script", Kind::Text, Role::Script, s, o);
        add(34, "extra", Kind::Text, Role::Extra, s, o);
        setting(35, "tableFlags", Role::TableFlags, -1, 255, s, o);
        setting(36, "scriptFrames", Role::ScriptFrames, 1, 256, s, o);
        setting(37, "scriptSize", Role::ScriptSize, 1, 8, s, o);
    }

    void all()
    {
        param(10, "volume", patch.volume);
        param(11, "activeScene", patch.scene_active);
        param(12, "sceneMode", patch.scenemode);
        param(13, "splitPoint", patch.splitpoint);
        param(14, "polyphony", patch.polylimit);
        param(15, "fxBypass", patch.fx_bypass);
        param(16, "character", patch.character);
        auto &off = add(17, "fxDisabled", Kind::Integer);
        off.param = patch.fx_disable.id;
        off.max = 65535;
        scene(0);
        scene(1);
        for (int i = 0; i < n_customcontrollers; i++)
        {
            Group macro(*this, "macro" + std::to_string(i + 1), 30 + i);
            add(1, "value", Kind::Play, Role::Macro, 0, i); // 0 to 1, a bipolar one is in its middle at 0.5
            add(2, "title", Kind::Text, Role::MacroName, 0, i);
            add(3, "bipolar", Kind::Play, Role::MacroBipolar, 0, i);
        }
        for (int i = 0; i < n_fx_slots; i++)
        {
            Group slot(*this, "fx" + std::to_string(i + 1), 40 + i);
            auto &fx = patch.fx[i];
            param(1, "type", fx.type);
            if (i == fxslot_send1 || i == fxslot_send2 || i == fxslot_send3 || i == fxslot_send4) param(2, "return", fx.return_level);
            for (int j = 0; j < n_fx_params; j++) unit(10 + j, "p" + std::to_string(j + 1), fx.p[j]);
            add(30, "impulse", Kind::Sample, Role::ImpulseSample, 0, i);
        }
        add(60, "modulation", Kind::Text, Role::Modulation);
        add(61, "scale", Kind::Text, Role::Scale);
        add(62, "keyboardMapping", Kind::Text, Role::Mapping);
        setting(63, "tuneAll", Role::TuneAll, 0, 1);
        setting(64, "combTuning", Role::CombTuning, 0, 1);
        setting(65, "hardClip", Role::OutputClip, 1, 2);
        setting(66, "pedalDetached", Role::PedalDetached, 0, 1);
        add(70, "wheel", Kind::Play, Role::ModWheel);
        add(71, "bend", Kind::Play, Role::PitchBend).min = -1.f;
        add(72, "aftertouch", Kind::Play, Role::Aftertouch);
        add(73, "breath", Kind::Play, Role::Breath);
        add(74, "expression", Kind::Play, Role::Expression);
        add(75, "sustain", Kind::Play, Role::Sustain);
        add(80, "input", Kind::Input, Role::AudioInput);
    }
};

std::string printed(const TiXmlElement &element)
{
    std::string out;
    out << element;
    return out;
}

bool parsed(TiXmlDocument &document, const char *text)
{
    document.Parse(text);
    return !document.Error() && document.RootElement() != nullptr;
}

std::map<std::string, int> parameterNames(SurgePatch &patch)
{
    std::map<std::string, int> names;
    for (auto *p : patch.param_ptr) names[p->get_storage_name()] = p->id;
    return names;
}
}

std::vector<Field> makeFields(SurgePatch &patch)
{
    Maker maker{patch};
    maker.fields.reserve(1800);
    maker.all();
    return std::move(maker.fields);
}

float toEngine(const Field &field, float value)
{
    float result = value;
    if (field.scaling == Scaling::Note) result = 12.f * std::log2(std::max(value, 1e-4f) / 440.f);
    if (field.scaling == Scaling::Octave) result = std::log2(std::max(value, 1e-6f));
    return std::min(std::max(result, field.min), field.max);
}

float toField(const Field &field, float value)
{
    if (field.scaling == Scaling::Note) return 440.f * std::exp2(value / 12.f);
    if (field.scaling == Scaling::Octave) return std::exp2(value);
    return value;
}

bool isPlain(const Field &field)
{
    if (field.kind == Kind::Options || field.kind == Kind::Text) return true;
    return (field.kind == Kind::Integer || field.kind == Kind::Switch) && field.role != Role::None;
}

void changeOscillator(SurgeStorage &storage, int s, int o, int type)
{
    auto &osc = storage.getPatch().scene[s].osc[o];
    osc.type.val.i = type;
    for (auto &p : osc.p) p.set_type(ct_none);
    unsigned char memory alignas(16)[oscillator_buffer_size];
    if (auto *spawned = spawn_osc(type, &storage, &osc, nullptr, nullptr, memory))
    {
        spawned->init_ctrltypes(s, o);
        spawned->init_default_values();
        spawned->init_extra_config();
        spawned->~Oscillator();
    }
}

void changeEffect(SurgeStorage &storage, FxStorage &fx, int type)
{
    for (auto &p : fx.p)
    {
        p.set_type(ct_none);
        p.val.i = 0;
        p.clear_flags();
    }
    fx.type.val.i = type;
    if (auto *spawned = spawn_effect(type, &storage, &fx, nullptr))
    {
        spawned->init_ctrltypes();
        spawned->init_default_values();
        delete spawned;
    }
}

int settingOf(SurgeStorage &storage, const Field &field)
{
    auto &patch = storage.getPatch();
    auto &scene = patch.scene[field.scene];
    switch (field.role)
    {
    case Role::MonoPriority: return scene.monoVoicePriorityMode;
    case Role::MonoEnvelope: return scene.monoVoiceEnvelopeMode;
    case Role::RepeatedKey: return scene.polyVoiceRepeatedKeyMode;
    case Role::SceneClip: return storage.sceneHardclipMode[field.scene];
    case Role::OutputClip: return storage.hardclipMode;
    case Role::PedalDetached: return storage.useSustainAsModulatorOnly;
    case Role::TuneAll: return storage.tuningApplicationMode == SurgeStorage::RETUNE_ALL;
    case Role::CombTuning: return patch.correctlyTuneCombFilter;
    case Role::LfoRange: return scene.lfo[field.index].lfoExtraAmplitude != LFOStorage::UNSCALED;
    case Role::TableFlags: return -1;
    case Role::ScriptFrames: return scene.osc[field.index].wavetable_script_nframes;
    case Role::ScriptSize: return scene.osc[field.index].wavetable_script_res_base;
    default: return 0;
    }
}

void applySetting(SurgeStorage &storage, const Field &field, int value)
{
    auto &patch = storage.getPatch();
    auto &scene = patch.scene[field.scene];
    value = std::min(std::max(value, int(field.min)), int(field.max));
    switch (field.role)
    {
    case Role::MonoPriority: scene.monoVoicePriorityMode = MonoVoicePriorityMode(value); break;
    case Role::MonoEnvelope: scene.monoVoiceEnvelopeMode = MonoVoiceEnvelopeMode(value); break;
    case Role::RepeatedKey: scene.polyVoiceRepeatedKeyMode = PolyVoiceRepeatedKeyMode(value); break;
    case Role::SceneClip: storage.sceneHardclipMode[field.scene] = SurgeStorage::HardClipMode(value); break;
    case Role::OutputClip: storage.hardclipMode = SurgeStorage::HardClipMode(value); break;
    case Role::PedalDetached: storage.useSustainAsModulatorOnly = value != 0; break;
    case Role::TuneAll: storage.setTuningApplicationMode(value ? SurgeStorage::RETUNE_ALL : SurgeStorage::RETUNE_MIDI_ONLY); break;
    case Role::CombTuning: patch.correctlyTuneCombFilter = value != 0; break;
    case Role::LfoRange: scene.lfo[field.index].lfoExtraAmplitude = value ? LFOStorage::SCALED : LFOStorage::UNSCALED; break;
    case Role::TableFlags: if (value >= 0) scene.osc[field.index].wt.flags = value; break;
    case Role::ScriptFrames: scene.osc[field.index].wavetable_script_nframes = value; break;
    case Role::ScriptSize: scene.osc[field.index].wavetable_script_res_base = value; break;
    default: break;
    }
}

int optionsOf(const Parameter &p)
{
    int options = 0;
    if (p.can_temposync() && p.temposync) options |= TempoSync;
    if (p.can_extend_range() && p.extend_range) options |= Extended;
    if (p.can_be_absolute() && p.absolute) options |= Absolute;
    if (p.can_deactivate() && p.deactivated) options |= Deactivated;
    if (p.has_portaoptions())
    {
        if (p.porta_constrate) options |= ConstantRate;
        if (p.porta_gliss) options |= Glissando;
        if (p.porta_retrigger) options |= Retrigger;
        options |= (p.porta_curve + 1) << 7;
    }
    if (p.has_deformoptions()) options |= p.deform_type << 10;
    return options;
}

void applyOptions(Parameter &p, int options)
{
    if (p.can_temposync()) p.temposync = (options & TempoSync) != 0;
    if (p.can_extend_range()) p.set_extend_range((options & Extended) != 0);
    if (p.can_be_absolute()) p.absolute = (options & Absolute) != 0;
    if (p.can_deactivate()) p.deactivated = (options & Deactivated) != 0;
    if (p.has_portaoptions())
    {
        p.porta_constrate = (options & ConstantRate) != 0;
        p.porta_gliss = (options & Glissando) != 0;
        p.porta_retrigger = (options & Retrigger) != 0;
        p.porta_curve = ((options >> 7) & 3) - 1;
    }
    if (p.has_deformoptions()) p.deform_type = options >> 10;
}

// a line for each: source, parameter, depth in the unit of the engine, then what is not the usual: #output, @scene, off
std::string writeModulation(SurgePatch &patch)
{
    std::string out;
    auto write = [&](const std::vector<ModulationRouting> &list, int scene) {
        for (const auto &routing : list)
        {
            int id = routing.destination_id;
            if (scene >= 0) id += patch.scene_start[scene];
            if (id < 0 || id >= int(patch.param_ptr.size()) || routing.source_id <= 0 || routing.source_id >= n_modsources) continue;
            char line[160];
            snprintf(line, sizeof(line), "%s %s %.7g", modsource_names_tag[routing.source_id], patch.param_ptr[id]->get_storage_name(), routing.depth);
            if (!out.empty()) out += "\n";
            out += line;
            if (routing.source_index != 0) out += " #" + std::to_string(routing.source_index);
            if (scene < 0 && routing.source_scene > 0) out += " @b";
            if (routing.muted) out += " off";
        }
    };
    write(patch.modulation_global, -1);
    for (int s = 0; s < n_scenes; s++)
    {
        write(patch.scene[s].modulation_scene, s);
        write(patch.scene[s].modulation_voice, s);
    }
    return out;
}

void readModulation(SurgePatch &patch, const char *text)
{
    patch.modulation_global.clear();
    for (auto &scene : patch.scene)
    {
        scene.modulation_scene.clear();
        scene.modulation_voice.clear();
    }
    if (*text == 0) return;
    const auto names = parameterNames(patch);
    const char *at = text;
    while (*at)
    {
        const char *end = strchr(at, '\n');
        const std::string line(at, end ? size_t(end - at) : strlen(at));
        at = end ? end + 1 : at + line.size();
        char source[40], target[80], rest[3][16] = {"", "", ""};
        float depth = 0.f;
        if (sscanf(line.c_str(), "%39s %79s %f %15s %15s %15s", source, target, &depth, rest[0], rest[1], rest[2]) < 3) continue;
        int id = 1;
        while (id < n_modsources && strcmp(source, modsource_names_tag[id]) != 0) id++;
        const auto found = names.find(target);
        if (id == n_modsources || found == names.end() || !std::isfinite(depth)) continue;
        auto *param = patch.param_ptr[found->second];
        ModulationRouting routing;
        routing.source_id = id;
        routing.depth = depth;
        routing.source_scene = param->scene > 0 ? param->scene - 1 : 0;
        for (const char *word : rest)
        {
            if (word[0] == '#') routing.source_index = std::min(std::max(atoi(word + 1), 0), max_lfo_indices - 1);
            if (strcmp(word, "@b") == 0) routing.source_scene = 1;
            if (strcmp(word, "off") == 0) routing.muted = true;
        }
        if (param->scene == 0)
        {
            routing.destination_id = param->id;
            patch.modulation_global.push_back(routing);
        }
        else
        {
            routing.destination_id = param->param_id_in_scene;
            auto &scene = patch.scene[param->scene - 1];
            (isScenelevel(modsources(id)) ? scene.modulation_scene : scene.modulation_voice).push_back(routing);
        }
    }
}

std::string textOf(SurgePatch &patch, MSEGStorage &mseg)
{
    TiXmlElement element("mseg");
    patch.msegToXMLElement(&mseg, element);
    return printed(element);
}
std::string textOf(SurgePatch &patch, StepSequencerStorage &steps, bool triggers)
{
    TiXmlElement element("steps");
    patch.stepSeqToXmlElement(&steps, element, triggers);
    return printed(element);
}

std::string writeText(SurgeStorage &storage, const Field &field)
{
    auto &patch = storage.getPatch();
    const int s = field.scene, i = field.index;
    switch (field.role)
    {
    case Role::Modulation: return writeModulation(patch);
    case Role::Scale: return patch.patchTuning.tuningStoredInPatch ? patch.patchTuning.scaleContents : "";
    case Role::Mapping: return patch.patchTuning.tuningStoredInPatch ? patch.patchTuning.mappingContents : "";
    case Role::MacroName: return patch.CustomControllerLabel[i];
    case Role::Steps: return patch.scene[s].lfo[i].shape.val.i == lt_stepseq ? textOf(patch, patch.stepsequences[s][i], i < n_lfos_voice) : "";
    case Role::Mseg: return patch.scene[s].lfo[i].shape.val.i == lt_mseg ? textOf(patch, patch.msegs[s][i]) : "";
    case Role::Formula:
    {
        if (patch.scene[s].lfo[i].shape.val.i != lt_formula) return "";
        const auto &formula = patch.formulamods[s][i];
        return (formula.interpreter == FormulaModulatorStorage::LUA ? "" : "?") + formula.formulaString;
    }
    case Role::LfoNames:
    {
        std::string names;
        int last = -1;
        for (int n = 0; n < max_lfo_indices; n++) if (patch.LFOBankLabel[s][i][n][0]) last = n;
        for (int n = 0; n <= last; n++) names += (n ? "\n" : "") + std::string(patch.LFOBankLabel[s][i][n]);
        return names;
    }
    case Role::Script: return patch.scene[s].osc[i].wavetable_script;
    case Role::Extra:
    {
        const auto &extra = patch.scene[s].osc[i].extraConfig;
        std::string out;
        for (int n = 0; n < extra.nData; n++)
        {
            char number[24];
            snprintf(number, sizeof(number), n ? " %.6g" : "%.6g", extra.data[n]);
            out += number;
        }
        return out;
    }
    default: return "";
    }
}

void readText(SurgeStorage &storage, const Field &field, const char *text)
{
    auto &patch = storage.getPatch();
    const int s = field.scene, i = field.index;
    switch (field.role)
    {
    case Role::Modulation: readModulation(patch, text); break;
    case Role::MacroName: snprintf(patch.CustomControllerLabel[i], CUSTOM_CONTROLLER_LABEL_SIZE, "%s", *text ? text : "-"); break;
    case Role::Steps:
    {
        auto &steps = patch.stepsequences[s][i];
        steps = StepSequencerStorage();
        TiXmlDocument document;
        if (*text && parsed(document, text)) patch.stepSeqFromXmlElement(&steps, document.RootElement());
        break;
    }
    case Role::Mseg:
    {
        auto &mseg = patch.msegs[s][i];
        TiXmlDocument document;
        if (*text && parsed(document, text)) patch.msegFromXMLElement(&mseg, document.RootElement(), true);
        else if (s >= 0 && i >= n_lfos_voice) Surge::MSEG::createInitSceneMSEG(&mseg);
        else Surge::MSEG::createInitVoiceMSEG(&mseg);
        Surge::MSEG::rebuildCache(&mseg);
        break;
    }
    case Role::Formula:
    {
        auto &formula = patch.formulamods[s][i];
        if (*text) formula.setFormula(text);
        else Surge::Formula::createInitFormula(&formula);
        break;
    }
    case Role::LfoNames:
    {
        for (int n = 0; n < max_lfo_indices; n++)
        {
            const char *end = strchr(text, '\n');
            const int length = int(end ? end - text : strlen(text));
            snprintf(patch.LFOBankLabel[s][i][n], CUSTOM_CONTROLLER_LABEL_SIZE, "%.*s", length, text);
            text += length + (end ? 1 : 0);
        }
        break;
    }
    case Role::Script: patch.scene[s].osc[i].wavetable_script = text; break;
    case Role::Extra:
    {
        auto &extra = patch.scene[s].osc[i].extraConfig;
        if (!*text)
        {
            // the standard of the oscillator, if it has one
            extra.nData = 0;
            auto &osc = patch.scene[s].osc[i];
            unsigned char memory alignas(16)[oscillator_buffer_size];
            if (auto *spawned = spawn_osc(osc.type.val.i, &storage, &osc, nullptr, nullptr, memory))
            {
                spawned->init_extra_config();
                spawned->~Oscillator();
            }
            break;
        }
        int count = 0;
        while (*text && count < int(extra.max_config))
        {
            char *end;
            const float value = strtof(text, &end);
            if (end == text) break;
            extra.data[count++] = std::isfinite(value) ? value : 0.f;
            text = end;
        }
        extra.nData = count;
        break;
    }
    case Role::Wavetable: loadLibraryTable(storage, s, i, text); break;
    default: break;
    }
}

namespace
{
// u32 count, then for each: u32 offset of the name, u32 size, u32 tables, u32 flags, u32 offset of the samples (16 bit)
const uint8_t *library = nullptr;

uint32_t word(size_t offset)
{
    uint32_t value;
    memcpy(&value, library + offset, 4);
    return value;
}
}

void setLibrary(const uint8_t *data, size_t) { library = data; }
int libraryCount() { return library ? int(word(0)) : 0; }

TableInfo libraryAt(int index)
{
    const size_t at = 4 + size_t(index) * 20;
    return {reinterpret_cast<const char *>(library + word(at)), int(word(at + 4)), int(word(at + 8)), int(word(at + 12)),
            reinterpret_cast<const int16_t *>(library + word(at + 16))};
}

int libraryFind(const char *name)
{
    for (int index = 0; index < libraryCount(); index++) if (strcmp(libraryAt(index).name, name) == 0) return index;
    return -1;
}

bool loadLibraryTable(SurgeStorage &storage, int scene, int osc, const char *name)
{
    auto &target = storage.getPatch().scene[scene].osc[osc];
    const int index = libraryFind(name);
    if (index < 0) return false;
    const auto info = libraryAt(index);
    wt_header header{};
    memcpy(header.tag, "vawt", 4);
    header.n_samples = info.size;
    header.n_tables = uint16_t(info.count);
    header.flags = uint16_t(info.flags);
    if (!target.wt.BuildWT(const_cast<int16_t *>(info.data), header, false)) return false;
    const char *slash = strrchr(name, '/');
    target.wavetable_display_name = slash ? slash + 1 : name;
    target.wt.queue_id = -1;
    target.wt.current_id = index;
    target.wt.refresh_display = true;
    return true;
}
}
