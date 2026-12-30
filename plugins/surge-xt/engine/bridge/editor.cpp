// The functions of the editor's worker. It keeps an instance with the values of the device, so every text, menu and curve comes from the
// engine itself. Questions and answers are text: JSON out, lines in.
#include "heap.h"
#include "scripts.h"
#include "values.h"
#include "FilterConfiguration.h"
#include "MSEGModulationHelper.h"
#include "WavetableScriptEvaluator.h"
#include "tables.h"
#include "ModulationSource.h"
#include "sst/filters/FilterPlotter.h"
#include "sst/filters/HalfRateFilter.h"
#include <cmath>
#include <cstring>
#include <map>

using namespace odplug;

namespace
{
struct Desk
{
    Instance *instance;
    std::vector<std::string> told; // what the editor knows of each field
    int airwindows[n_fx_slots];
    std::string answer, fault; // of the formula that was drawn last
    std::map<std::string, std::string> faults;
};
Desk *desk = nullptr;
Arena *memory = nullptr;

SurgeSynthesizer &synth() { return *desk->instance->synth; }
SurgePatch &patch() { return synth().storage.getPatch(); }

enum Flag
{
    CanSync = 1, CanExtend = 2, CanBeAbsolute = 4, CanDeactivate = 8, HasPortamento = 16, HasDeform = 32, IsBipolar = 64, IsOff = 128,
    IsNumber = 256, IsUsed = 512, CanModulate = 1024, PerVoice = 2048, IsPitch = 4096
};

std::string describe(const Field &field)
{
    const auto &p = *patch().param_ptr[field.param];
    int flags = 0;
    if (p.can_temposync()) flags |= CanSync;
    if (p.can_extend_range()) flags |= CanExtend;
    if (p.can_be_absolute()) flags |= CanBeAbsolute;
    if (p.can_deactivate()) flags |= CanDeactivate;
    if (p.has_portaoptions()) flags |= HasPortamento;
    if (p.has_deformoptions()) flags |= HasDeform;
    if (p.is_bipolar()) flags |= IsBipolar;
    if (p.appears_deactivated()) flags |= IsOff;
    for (const auto &scene : patch().scene)
        if (p.id == scene.fm_depth.id && scene.fm_switch.val.i == 0) flags |= IsOff;
    if (p.valtype == vt_float) flags |= IsNumber;
    if (p.ctrltype != ct_none) flags |= IsUsed;
    if (p.modulateable && p.valtype == vt_float && p.ctrltype != ct_none) flags |= CanModulate;
    if (p.per_voice_processing) flags |= PerVoice;
    if (p.ctrltype == ct_pitch_semi7bp || p.ctrltype == ct_pitch_semi7bp_absolutable) flags |= IsPitch;
    const bool number = p.valtype == vt_float;
    std::string out = "[" + json(p.get_name()) + "," + json(p.get_display()) + "," + std::to_string(flags) + "," + digits(p.get_default_value_f01());
    out += "," + digits(number ? p.val_max.f - p.val_min.f : p.valtype == vt_int ? p.val_max.i - p.val_min.i : 1);
    out += "," + std::to_string(p.ctrltype) + "," + json(p.get_full_name());
    out += "," + std::to_string(p.posy_offset);
    return out + "]";
}

const Field *fieldAt(int index) { return index >= 0 && index < int(fields().size()) ? &fields()[index] : nullptr; }
Parameter *parameterAt(int index)
{
    const auto *field = fieldAt(index);
    return field && field->param >= 0 ? patch().param_ptr[field->param] : nullptr;
}

int answer(uint8_t *out, size_t capacity)
{
    if (desk->answer.size() > capacity) return -1;
    memcpy(out, desk->answer.data(), desk->answer.size());
    return int(desk->answer.size());
}

int curve(const std::vector<float> &points, uint8_t *out, size_t capacity)
{
    const size_t size = points.size() * sizeof(float);
    if (size > capacity) return -1;
    memcpy(out, points.data(), size);
    return int(size);
}

// "a b c" into numbers
std::vector<double> numbers(const std::string &text)
{
    std::vector<double> list;
    const char *at = text.c_str();
    for (char *end; ; at = end)
    {
        const double value = strtod(at, &end);
        if (end == at) return list;
        list.push_back(value);
    }
}

// The parameters of an Airwindows effect belong to the one that is chosen, and the engine asks for them when it plays
void learn()
{
    auto &fields = odplug::fields();
    bool any = false;
    for (int slot = 0; slot < n_fx_slots; slot++)
    {
        auto &fx = patch().fx[slot];
        const int chosen = fx.type.val.i == fxt_airwindows ? fx.p[0].val.i : -1;
        if (chosen == desk->airwindows[slot]) continue;
        desk->airwindows[slot] = chosen;
        if (chosen < 0 || !synth().fx[slot]) continue;
        synth().fx[slot]->updateAfterReload();
        for (int index = 0; index < int(fields.size()); index++)
        {
            if (fields[index].param < 0 || (fields[index].kind != Kind::Unit && fields[index].kind != Kind::Options)) continue;
            const auto &p = *patch().param_ptr[fields[index].param];
            if (p.ctrlgroup == cg_FX && p.ctrlgroup_entry == slot) desk->instance->touch(index);
        }
        any = true;
    }
    if (any) desk->instance->flush();
}

void open(float rate)
{
    delete desk;
    desk = new Desk{new Instance(rate), {}, {}, {}, {}};
    desk->told.resize(fields().size());
    std::string out = "{\"fields\":[";
    for (size_t index = 0; index < fields().size(); index++)
    {
        const auto &field = fields()[index];
        out += std::string(index ? "," : "") + "[" + json(field.path) + "," + std::to_string(int(field.kind));
        if (field.param >= 0) out += "," + json(patch().param_ptr[field.param]->get_storage_name());
        out += "]";
    }
    out += "],\"tables\":[";
    for (int index = 0; index < libraryCount(); index++)
    {
        const auto table = libraryAt(index);
        out += std::string(index ? "," : "") + "[" + json(table.name) + "," + std::to_string(table.size) + "," + std::to_string(table.count) + "]";
    }
    desk->answer = out + "]}";
}

// "<index> <value or text>" ended by a zero, any number of them. The answer describes the parameters that are not as they were
void sync(const char *input, size_t length)
{
    const char *end = input + length;
    while (input < end)
    {
        const size_t size = strnlen(input, size_t(end - input));
        std::string entry(input, size);
        input += size + 1;
        const size_t gap = entry.find(' ');
        const int index = atoi(entry.c_str());
        const auto *field = fieldAt(index);
        if (!field || gap == std::string::npos) continue;
        if (field->kind == Kind::Text) desk->instance->text(index, entry.c_str() + gap + 1);
        else if (field->kind == Kind::Number) desk->instance->number(index, toEngine(*field, float(atof(entry.c_str() + gap + 1))));
        else desk->instance->number(index, float(atof(entry.c_str() + gap + 1)));
    }
    desk->instance->flush();
    learn();
    std::string out = "{";
    for (size_t index = 0; index < fields().size(); index++)
    {
        const auto &field = fields()[index];
        if (field.param < 0 || field.kind == Kind::Options) continue;
        std::string now = describe(field);
        if (now == desk->told[index]) continue;
        out += (out.size() > 1 ? ",\"" : "\"") + std::to_string(index) + "\":" + now;
        desk->told[index] = std::move(now);
    }
    desk->answer = out + "}";
}

// the values of a parameter in the groups of its menu
void menu(int index)
{
    auto *p = parameterAt(index);
    std::string out = "[";
    if (p && p->valtype == vt_int)
    {
        const auto *mapper = dynamic_cast<ParameterDiscreteIndexRemapper *>(p->user_data);
        std::vector<int> order;
        if (mapper && mapper->supportsTotalIndexOrdering()) order = mapper->totalIndexOrdering();
        else for (int value = p->val_min.i; value <= p->val_max.i; value++) order.push_back(value);
        if (p->ctrltype == ct_filtersubtype)
        {
            const int type = patch().param_ptr[p->id - 1]->val.i;
            order.resize(size_t(std::max(1, type == sst::filters::fut_cytomic_svf ? sst::filters::st_cytomic_allpass + 1 : sst::filters::fut_subcount[type])));
        }
        const int before = p->val.i;
        for (int value : order)
        {
            if (value < p->val_min.i || value > p->val_max.i) continue;
            p->val.i = value;
            const std::string name = mapper ? mapper->nameAtStreamedIndex(value) : p->get_display();
            const std::string group = mapper && mapper->hasGroupNames() ? mapper->groupNameAtStreamedIndex(value) : "";
            out += std::string(out.size() > 1 ? "," : "") + "[" + std::to_string(value) + "," + json(name) + "," + json(group) + "," + digits(p->get_value_f01()) + "]";
        }
        p->val.i = before;
    }
    desk->answer = out + "]";
}

// the values a new type of an oscillator or an effect starts with, as [field, value] in the units of the fields
void defaults(int index, int type)
{
    const auto *field = fieldAt(index);
    desk->answer = "[]";
    if (!field || field->param < 0) return;
    auto &storage = synth().storage;
    auto &param = *patch().param_ptr[field->param];
    const bool oscillator = param.ctrltype == ct_osctype, airwindow = param.ctrltype == ct_airwindows_fx;
    const int slot = param.ctrlgroup_entry, s = param.scene - 1;
    auto &fields = odplug::fields();
    auto belongs = [&](const Field &candidate) {
        if (candidate.param < 0 || (candidate.kind != Kind::Unit && candidate.kind != Kind::Options)) return false;
        const auto &p = *patch().param_ptr[candidate.param];
        if (p.ctrlgroup != param.ctrlgroup || p.ctrlgroup_entry != slot || p.scene != param.scene) return false;
        return !oscillator || &p != &patch().scene[s].osc[slot].pitch;
    };
    // made in a storage of its own, the device's is left as it is
    static auto *fresh = new Instance(48000.f);
    auto &there = fresh->synth->storage;
    if (oscillator) changeOscillator(there, s, slot, type);
    else
    {
        const int kind = airwindow ? int(fxt_airwindows) : type;
        auto &fx = there.getPatch().fx[slot];
        changeEffect(there, fx, kind);
        if (kind == fxt_airwindows)
        {
            fx.p[0].val.i = airwindow ? type : 0;
            alignas(16) float left[BLOCK_SIZE]{}, right[BLOCK_SIZE]{};
            auto *effect = spawn_effect(kind, &there, &fx, there.getPatch().globaldata);
            effect->init_ctrltypes();
            static ParamUserData mark;
            fx.p[0].user_data = &mark; // not from a file, so its own defaults are taken
            effect->process(left, right);
            fx.p[0].user_data = nullptr;
            delete effect;
        }
    }
    std::string out = "[";
    for (size_t other = 0; other < fields.size(); other++)
    {
        const auto &candidate = fields[other];
        if (!belongs(candidate)) continue;
        const auto &p = *there.getPatch().param_ptr[candidate.param];
        const float value = p.ctrltype == ct_none ? 0.f : candidate.kind == Kind::Unit ? p.get_value_f01() : read(*fresh->synth, candidate);
        out += std::string(out.size() > 1 ? "," : "") + "[" + std::to_string(other) + "," + digits(value) + "]";
    }
    desk->answer = out + "]";
}

// text into the value of a parameter, 0 to 1
void parse(int index, const std::string &text)
{
    auto *p = parameterAt(index);
    std::string error;
    if (!p) { desk->answer = "{}"; return; }
    if (p->valtype == vt_float && text.find_first_of("0123456789") == std::string::npos)
    {
        desk->answer = "{\"error\":\"This is not a value\"}";
        return;
    }
    const pdata before = p->val;
    if (p->set_value_from_string(text, error)) desk->answer = "{\"unit\":" + digits(p->get_value_f01()) + "}";
    else desk->answer = "{\"error\":" + json(error) + "}";
    p->val = before;
}
void print(int index, float unit)
{
    auto *p = parameterAt(index);
    desk->answer = p ? p->get_display(true, unit) : "";
}

// what a routing does, for its text in the popup and in the list. `depth` is in the unit of the engine
void depth(int index, float value, bool bipolar)
{
    auto *p = parameterAt(index);
    if (!p) { desk->answer = "{}"; return; }
    char text[TXT_SIZE];
    ModulationDisplayInfoWindowStrings strings;
    p->get_display_of_modulation_depth(text, value, bipolar, Parameter::InfoWindow, &strings);
    std::string out = "{\"text\":" + json(text) + ",\"value\":" + json(strings.val) + ",\"up\":" + json(strings.valplus) + ",\"down\":" + json(strings.valminus) +
                      ",\"by\":" + json(strings.dvalplus) + ",\"byDown\":" + json(strings.dvalminus);
    p->get_display_of_modulation_depth(text, value, bipolar, Parameter::TypeIn);
    desk->answer = out + ",\"typed\":" + json(text) + "}";
}
void parseDepth(int index, const std::string &text)
{
    auto *p = parameterAt(index);
    std::string error;
    bool valid = false;
    const float value = p ? p->calculate_modulation_value_from_string(text, error, valid) : 0.f;
    desk->answer = valid ? "{\"depth\":" + digits(p->set_modulation_f01(value)) + "}" : "{\"error\":" + json(error) + "}";
}

std::vector<float> oscillator(int s, int o, int width)
{
    auto &storage = synth().storage;
    auto &osc = patch().scene[s].osc[o];
    pdata values[n_scene_params]{};
    values[osc.pitch.param_id_in_scene].f = 0;
    for (auto &p : osc.p) values[p.param_id_in_scene].i = p.val.i;
    alignas(16) static unsigned char room[oscillator_buffer_size];
    auto *shown = spawn_osc(osc.type.val.i, &storage, &osc, values, values, room);
    std::vector<float> line;
    if (!shown) return line;
    const float pitch = 90.15f - 48.f + 12.f * float(std::log2(storage.dsamplerate / 44100.0));
    if (shown->allow_display())
    {
        shown->init(pitch, true, true);
        alignas(16) float block[2][BLOCK_SIZE_OS];
        sst::filters::HalfRate::HalfRateFilter half(6, true);
        half.load_coefficients();
        half.reset();
        constexpr int Average = 4;
        for (int at = 0, position = BLOCK_SIZE; at < width * 8; at += Average)
        {
            if (position >= BLOCK_SIZE)
            {
                shown->process_block(pitch);
                memcpy(block[0], shown->output, sizeof(block[0]));
                memcpy(block[1], shown->output, sizeof(block[1]));
                half.process_block_D2(block[0], block[1], BLOCK_SIZE_OS);
                position = 0;
            }
            float sum = 0;
            for (int n = 0; n < Average; n++) sum += block[0][position++];
            line.push_back(sum / Average);
        }
    }
    shown->~Oscillator();
    return line;
}

// An envelope of segments after `op`: its text for the field, what the editor draws, and the values of the curve
void envelope(int s, int l, const std::string &op, const std::vector<double> &n)
{
    namespace M = Surge::MSEG;
    auto mseg = patch().msegs[s][l];
    auto at = [&](size_t index) { return index < n.size() ? float(n[index]) : 0.f; };
    const int which = std::min(std::max(int(at(0)), 0), std::max(mseg.n_activeSegments - 1, 0));
    auto &segment = mseg.segments[size_t(which)];
    const bool cycle = mseg.editMode == MSEGStorage::LFO;
    const bool room = mseg.n_activeSegments < max_msegs - 1;
    if (op == "split" && room) M::splitSegment(&mseg, at(0), at(1));
    else if (op == "extend" && room) M::extendTo(&mseg, at(0), at(1));
    else if (op == "after" && room) M::insertAfter(&mseg, at(0));
    else if (op == "before" && room) M::insertBefore(&mseg, at(0));
    else if (op == "unsplit") M::unsplitSegment(&mseg, at(0), true);
    else if (op == "delete") M::deleteSegment(&mseg, which);
    else if (op == "type") M::changeTypeAt(&mseg, mseg.segmentStart[size_t(which)] + 0.001f * segment.duration, MSEGStorage::segment::Type(int(at(1))));
    else if (op == "move") // the point at the start of a segment, or the end: its value and the length before it
    {
        const int point = std::min(std::max(int(at(0)), 0), mseg.n_activeSegments);
        const float value = std::min(std::max(at(2), -1.f), 1.f);
        if (point < mseg.n_activeSegments) mseg.segments[size_t(point)].v0 = value;
        else
        {
            mseg.segments[size_t(point - 1)].nv1 = value;
            if (mseg.endpointMode == MSEGStorage::LOCKED) mseg.segments[0].v0 = value;
        }
        if (point == 0 && mseg.endpointMode == MSEGStorage::LOCKED) mseg.segments[size_t(mseg.n_activeSegments - 1)].nv1 = value;
        if (point > 0 && !(cycle && point == mseg.n_activeSegments))
        {
            auto &before = mseg.segments[size_t(point - 1)];
            const float change = at(1) - mseg.segmentStart[size_t(point - 1)] - before.duration;
            if (cycle || at(3) == 1.f) // the point after it stays
            {
                const float most = point < mseg.n_activeSegments ? mseg.segments[size_t(point)].duration : 1e6f;
                const float dt = std::min(std::max(change, -before.duration), most);
                before.duration += dt;
                if (point < mseg.n_activeSegments) mseg.segments[size_t(point)].duration -= dt;
            }
            else if (at(3) == 0.f) before.duration = std::max(before.duration + change, 0.f);
        }
    }
    else if (op == "control")
    {
        segment.cpduration = std::min(std::max(at(1), 0.f), 1.f);
        segment.cpv = std::min(std::max(at(2), -1.f), 1.f);
        M::constrainControlPointAt(&mseg, which);
    }
    else if (op == "reset") M::resetControlPoint(&mseg, which);
    else if (op == "flags")
    {
        segment.useDeform = (int(at(1)) & 1) != 0;
        segment.invertDeform = (int(at(1)) & 2) != 0;
        segment.retriggerFEG = (int(at(1)) & 4) != 0;
        segment.retriggerAEG = (int(at(1)) & 8) != 0;
    }
    else if (op == "from") M::setLoopStart(&mseg, int(at(0)));
    else if (op == "to") M::setLoopEnd(&mseg, int(at(0)));
    else if (op == "loop") mseg.loopMode = MSEGStorage::LoopMode(int(at(0)));
    else if (op == "edit") M::modifyEditMode(&mseg, MSEGStorage::EditMode(int(at(0))));
    else if (op == "ends")
    {
        mseg.endpointMode = MSEGStorage::EndpointMode(int(at(0)));
        if (mseg.endpointMode == MSEGStorage::LOCKED) mseg.segments[size_t(mseg.n_activeSegments - 1)].nv1 = mseg.segments[0].v0;
    }
    else if (op == "snap")
    {
        mseg.hSnap = at(0);
        mseg.vSnap = at(1);
        if (at(0) > 0) mseg.hSnapDefault = at(0);
        if (at(1) > 0) mseg.vSnapDefault = at(1);
    }
    else if (op == "values") M::scaleValues(&mseg, at(0));
    else if (op == "durations") M::scaleDurations(&mseg, at(0));
    else if (op == "even") M::setAllDurationsTo(&mseg, at(0));
    else if (op == "mirror") M::mirrorMSEG(&mseg);
    else if (op == "clear") M::clearMSEG(&mseg);
    else if (op == "voice") M::createInitVoiceMSEG(&mseg);
    else if (op == "scene") M::createInitSceneMSEG(&mseg);
    else if (op == "steps") M::createStepseqMSEG(&mseg, int(at(0)));
    else if (op == "saws") M::createSawMSEG(&mseg, int(at(0)), 0.5f);
    else if (op == "sines") M::createSinLineMSEG(&mseg, int(at(0)));
    M::rebuildCache(&mseg);
    std::string out = "{\"text\":" + (op == "get" ? std::string("null") : json(textOf(patch(), mseg)));
    out += ",\"total\":" + digits(mseg.totalDuration) + ",\"edit\":" + std::to_string(int(mseg.editMode)) + ",\"loop\":" + std::to_string(int(mseg.loopMode));
    out += ",\"ends\":" + std::to_string(int(mseg.endpointMode)) + ",\"from\":" + std::to_string(mseg.loop_start == MSEGStorage::kLoopPointUnset ? 0 : mseg.loop_start);
    out += ",\"to\":" + std::to_string(mseg.loop_end == MSEGStorage::kLoopPointUnset ? mseg.n_activeSegments - 1 : mseg.loop_end);
    out += ",\"snap\":[" + digits(mseg.hSnap) + "," + digits(mseg.vSnap) + "," + digits(mseg.hSnapDefault) + "," + digits(mseg.vSnapDefault) + "],\"segments\":[";
    for (int index = 0; index < mseg.n_activeSegments; index++)
    {
        const auto &it = mseg.segments[size_t(index)];
        const int flags = int(it.useDeform) | int(it.invertDeform) << 1 | int(it.retriggerFEG) << 2 | int(it.retriggerAEG) << 3;
        out += std::string(index ? "," : "") + "[" + digits(mseg.segmentStart[size_t(index)]) + "," + digits(it.duration) + "," + std::to_string(int(it.type)) + "," + digits(it.v0) +
               "," + digits(it.nv1) + "," + digits(it.cpduration) + "," + digits(it.cpv) + "," + std::to_string(flags) + "]";
    }
    out += "],\"curve\":[";
    M::EvaluatorState state(42), shaped(42);
    const float deform = patch().scene[s].lfo[l].deform.val.f;
    constexpr int Points = 600;
    std::string bent;
    for (int index = 0; index <= Points; index++)
    {
        const float time = std::min(mseg.totalDuration * float(index) / float(Points), mseg.totalDuration * 0.99999f);
        out += (index ? "," : "") + digits(M::valueAt(int(time), time - std::floor(time), 0.f, &mseg, &state, true));
        if (deform != 0.f) bent += (index ? "," : "") + digits(M::valueAt(int(time), time - std::floor(time), deform, &mseg, &shaped, true));
    }
    desk->answer = out + "],\"deformed\":[" + bent + "]}";
}

// the step sequence, with `n`: from, to, shuffle, the three masks of the triggers, 16 values
void sequence(int s, int l, const std::vector<double> &n)
{
    auto steps = patch().stepsequences[s][l];
    std::string text = "null";
    if (n.size() >= 6 + size_t(n_stepseqsteps))
    {
        steps.loop_start = std::min(std::max(int(n[0]), 0), n_stepseqsteps - 1);
        steps.loop_end = std::min(std::max(int(n[1]), 0), n_stepseqsteps - 1);
        steps.shuffle = float(n[2]);
        steps.trigmask = uint64_t(n[3]) | uint64_t(n[4]) << 16 | uint64_t(n[5]) << 32;
        for (int step = 0; step < n_stepseqsteps; step++) steps.steps[step] = std::min(std::max(float(n[6 + size_t(step)]), -1.f), 1.f);
        text = json(textOf(patch(), steps, l < n_lfos_voice));
    }
    std::string out = "{\"text\":" + text + ",\"from\":" + std::to_string(steps.loop_start) + ",\"to\":" + std::to_string(steps.loop_end) + ",\"shuffle\":" + digits(steps.shuffle);
    out += ",\"triggers\":[" + std::to_string(steps.trigmask & 65535) + "," + std::to_string((steps.trigmask >> 16) & 65535) + "," + std::to_string((steps.trigmask >> 32) & 65535) + "],\"steps\":[";
    for (int step = 0; step < n_stepseqsteps; step++) out += (step ? "," : "") + digits(steps.steps[step]);
    desk->answer = out + "]}";
}

// the tuning: its tones, the frequency of each key, or what is wrong with a text ("scale" or "keys" and the text)
void tuning(const std::string &kind, const std::string &text)
{
    try
    {
        if (kind == "scale" && !text.empty()) Tunings::parseSCLData(text);
        if (kind == "keys" && !text.empty()) Tunings::parseKBMData(text);
    }
    catch (const std::exception &error)
    {
        desk->answer = "{\"error\":" + json(error.what()) + "}";
        return;
    }
    const auto &now = synth().storage.currentTuning;
    std::string out = "{\"name\":" + json(now.scale.description) + ",\"tones\":[";
    for (size_t index = 0; index < now.scale.tones.size(); index++)
        out += std::string(index ? "," : "") + "[" + json(now.scale.tones[index].stringRep) + "," + digits(now.scale.tones[index].cents) + "]";
    out += "],\"standard\":" + std::string(synth().storage.isStandardTuning ? "true" : "false") + ",\"scale\":" + json(now.scale.rawText) + ",\"mapping\":" + json(now.keyboardMapping.rawText) + ",\"keys\":[";
    for (int key = 0; key < 128; key++)
        out += (key ? "," : "") + std::string("[") + digits(now.frequencyForMidiNote(key)) + "," + std::to_string(now.scalePositionForMidiNote(key)) + "]";
    desk->answer = out + "]}";
}

// the headlines between the parameters of an effect
void headlines(int slot)
{
    std::string out = "[";
    if (auto *effect = slot >= 0 && slot < n_fx_slots ? synth().fx[slot].get() : nullptr)
        for (int index = 0; index < n_fx_params; index++)
            if (const char *label = effect->group_label(index)) out += std::string(out.size() > 1 ? "," : "") + "[" + json(label) + "," + std::to_string(effect->group_label_ypos(index)) + "]";
    desk->answer = out + "]";
}

// What the menu of a parameter offers besides its value, as [section, label, field, value to write, whether it is on]
void options(int index)
{
    std::string out = "[";
    auto *p = parameterAt(index);
    auto fieldOf = [&](const Parameter *param) {
        for (int other = 0; other < int(fields().size()); other++)
            if (fields()[other].kind == Kind::Options && patch().param_ptr[fields()[other].param] == param) return other;
        return -1;
    };
    auto add = [&](const char *section, const std::string &label, const Parameter *param, int value, bool on) {
        const int field = fieldOf(param);
        if (field >= 0)
            out += std::string(out.size() > 1 ? "," : "") + "[" + json(section) + "," + json(label) + "," + std::to_string(field) + "," + std::to_string(value) + "," + (on ? "true]" : "false]");
    };
    if (!p || p->ctrltype == ct_none) { desk->answer = "[]"; return; }
    const int now = optionsOf(*p);
    auto flag = [&](const char *section, const std::string &label, int bit) { add(section, label, p, now ^ bit, (now & bit) != 0); };
    auto deform = [&](const char *section, const std::string &label, int value, bool on) { add(section, label, p, (now & 1023) | value << 10, on); };
    const int bent = p->deform_type;
    if (p->can_temposync()) flag("", "Tempo Sync", TempoSync);
    if (p->has_portaoptions())
    {
        flag("Portamento", "Constant Rate", ConstantRate);
        flag("Portamento", "Glissando", Glissando);
        flag("Portamento", "Retrigger at Scale Degrees", Retrigger);
        const char *curves[] = {"Logarithmic Curve", "Linear Curve", "Exponential Curve"};
        for (int curve = -1; curve <= 1; curve++) add("Portamento", curves[curve + 1], p, (now & ~(3 << 7)) | (curve + 1) << 7, p->porta_curve == curve);
    }
    if (p->has_deformoptions())
        switch (p->ctrltype)
        {
        case ct_syncpitch_deformable: deform("", "Economy Mode", bent ? 0 : 1, bent != 0); break;
        case ct_freq_hpf: for (int slope = 0; slope < 4; slope++) deform("Slope", std::to_string(12 * (slope + 1)) + " dB/oct", slope, bent == slope); break;
        case ct_lfodeform:
        {
            const int types = lt_num_deforms[patch().scene[p->scene - 1].lfo[p->ctrlgroup_entry - ms_lfo1].shape.val.i];
            for (int type = 0; type < types && types > 1; type++) deform("Deform", "Type " + std::to_string(type + 1), type, bent == type);
            break;
        }
        case ct_alias_mask: deform("", "Ramp Not Masked Above Threshold", bent ? 0 : 1, bent != 0); break;
        case ct_tape_drive:
        {
            const char *names[] = {"Normal", "Medium", "High", "Very High"};
            for (int mode = 0; mode < 4; mode++) deform("Precision", names[mode], mode, bent == mode);
            break;
        }
        case ct_envtime_delay_line_mode: case ct_envtime_linkable_delay:
            deform("Mode", "Clean", 0, bent == 0);
            deform("Mode", "Tape", 1, bent == 1);
            break;
        case ct_dly_fb_clippingmodes:
        {
            const char *names[] = {"Disabled (Danger!)", "Soft Clip (cubic)", "Soft Clip (tanh)", "Hard Clip at 0 dBFS", "Hard Clip at +18 dBFS"};
            for (int mode = 0; mode < 5; mode++) deform("Limiting", names[mode], mode, bent == mode);
            break;
        }
        case ct_percent_with_string_deform_hook:
            deform("Oversampling", "1x", (bent & ~6) | 2, (bent & 2) != 0);
            deform("Oversampling", "2x", (bent & ~6) | 4, (bent & 4) != 0);
            deform("Interpolation", "Zero Order Hold", (bent & ~56) | 8, (bent & 8) != 0);
            deform("Interpolation", "Linear", (bent & ~56) | 16, (bent & 16) != 0);
            deform("Interpolation", "Sinc", (bent & ~56) | 32, (bent & 32) != 0);
            break;
        case ct_percent_bipolar_with_string_filter_hook:
            deform("Stiffness Filter", "Static", (bent & ~448) | 64, (bent & 64) != 0);
            deform("Stiffness Filter", "Keytracked", (bent & ~448) | 128, (bent & 128) != 0);
            deform("Stiffness Filter", "Keytracked and Pitch Compensated", (bent & ~448) | 256, (bent & 256) != 0);
            break;
        case ct_noise_color:
            if (patch().scene[p->scene - 1].filterblock_configuration.val.i == fc_wide)
            {
                deform("Noise Generator Mode", "Mono", bent | 1, (bent & 1) != 0);
                deform("Noise Generator Mode", "Stereo", bent & ~1, (bent & 1) == 0);
            }
            deform("Noise Generator Type", "Legacy (<XT 1.4)", bent & ~2, (bent & 2) == 0);
            deform("Noise Generator Type", "Tilt Filter", bent | 2, (bent & 2) != 0);
            break;
        case ct_amplitude_ringmod:
            for (int mode = 0; mode < n_cxm_modes; mode++)
                deform(mode < cxm_cxor43_1 ? "Combinator Mode" : mode < cxm_cxor93_0 ? "4 Gradients" : "9 Gradients", combinator_mode_names[mode], mode, bent == mode);
            break;
        case ct_bonsai_bass_boost:
            deform("Routing", "Mono", 1, bent == 1);
            deform("Routing", "Stereo", 0, bent == 0);
            break;
        case ct_osccount_or_playcount:
            if (!Surge::Oscillator::wavetableIsSample(p)) break;
            deform("Mode", "Unison Voices", 0, bent == 0);
            deform("Mode", "Sample Loop Count", 1, bent == 1);
            break;
        case ct_osc_feedback_negative:
            deform("Feedback Type", "Surge", 0, bent == 0);
            deform("Feedback Type", "Vintage FM", 1, bent == 1);
            break;
        case ct_envtime_deformable: deform("", "Freeze Release at Sustain Level", bent ? 0 : 1, bent != 0); break;
        case ct_countedset_percent_extendable_wtdeform: deform("", "Legacy Mode", bent ? 0 : 1, bent == 0); break;
        default: break;
        }
    if (p->can_extend_range() && !(p->ctrltype == ct_fmratio && p->can_be_absolute() && p->absolute))
    {
        const char *label = "Extend Range";
        bool shown = true;
        switch (p->ctrltype)
        {
        case ct_reson_res_extendable: label = "Modulation Extends into Self-oscillation"; break;
        case ct_freq_audible_with_tunability: case ct_freq_audible_very_low_minval:
            label = "Apply Tuning to Filter Cutoff";
            shown = synth().storage.tuningApplicationMode == SurgeStorage::RETUNE_ALL;
            break;
        case ct_pitch_extendable_very_low_minval: label = "Absolute"; break;
        case ct_percent_oscdrift: label = "Randomize Initial Drift Phase"; break;
        case ct_twist_aux_mix: label = "Pan Main and Auxiliary Signals"; break;
        case ct_countedset_percent_extendable: case ct_countedset_percent_extendable_wtdeform: label = "Continuous Morph"; break;
        case ct_lfophaseshuffle: shown = patch().scene[p->scene - 1].lfo[p->ctrlgroup_entry - ms_lfo1].shape.val.i == lt_stepseq; break;
        default: break;
        }
        if (shown) flag("", label, Extended);
    }
    if (p->can_be_absolute()) flag("", "Absolute", Absolute);
    const auto *driver = p->can_deactivate() ? p : p->get_primary_deactivation_driver();
    if (driver)
    {
        const int its = optionsOf(*driver);
        const bool off = driver->deactivated, inverse = driver->ctrltype == ct_envtime_linkable_delay || driver->ctrltype == ct_amplitude_clipper;
        add("", driver->ctrltype == ct_envtime_linkable_delay ? "Link to Left Channel" : driver->ctrltype == ct_amplitude_clipper ? "Mute Scene" : "Enabled", driver,
            its ^ Deactivated, inverse ? off : !off);
    }
    desk->answer = out + "]";
}

// the fields a source can modulate
void targets(int source)
{
    std::string out = "[";
    for (int index = 0; index < int(fields().size()); index++)
    {
        const auto &field = fields()[index];
        if (field.param < 0 || field.kind == Kind::Options || patch().param_ptr[field.param]->ctrltype == ct_none) continue;
        if (synth().isValidModulation(field.param, modsources(source))) out += (out.size() > 1 ? "," : "") + std::to_string(index);
    }
    desk->answer = out + "]";
}

void extras(int s, int o)
{
    const auto &extra = patch().scene[s].osc[o].extraConfig;
    std::string out = "[";
    for (int index = 0; index < extra.nData; index++) out += (index ? "," : "") + digits(extra.data[index]);
    desk->answer = out + "]";
}

// [seconds drawn, whether there is an envelope, the ghost: 0 none, 1 the full amplitude, 2 without a rate], then per point: lowest and
// highest value, the envelope, lowest and highest value of the ghost
std::vector<float> modulator(int s, int l, int width, int output)
{
    auto &storage = synth().storage;
    auto &lfo = patch().scene[s].lfo[l];
    auto *steps = &patch().stepsequences[s][l];
    auto *segments = &patch().msegs[s][l];
    auto *formula = &patch().formulamods[s][l];
    pdata values[n_scene_params]{}, full[n_scene_params]{};
    for (auto *p : {&lfo.delay, &lfo.attack, &lfo.hold, &lfo.decay, &lfo.sustain, &lfo.release, &lfo.magnitude, &lfo.rate, &lfo.shape, &lfo.start_phase, &lfo.deform})
        values[p->param_id_in_scene].i = p->val.i;
    values[lfo.trigmode.param_id_in_scene].i = lm_keytrigger;
    const float rise = std::exp2(lfo.delay.val.f) + std::exp2(lfo.attack.val.f) + std::exp2(lfo.hold.val.f) + std::exp2(lfo.decay.val.f);
    float hold = 0.5f;
    if (lfo.shape.val.i == lt_mseg && segments->loopMode == MSEGStorage::GATED_LOOP && segments->editMode == MSEGStorage::ENVELOPE && segments->loop_end >= 0)
        hold = std::max(0.5f, segments->segmentEnd[segments->loop_end] - rise);
    float seconds = rise + std::min(std::exp2(lfo.release.val.f), 4.f) + 0.5f;
    float rate = std::exp2(lfo.rate.val.f);
    if (lfo.rate.temposync) rate *= storage.temposyncratio;
    seconds = std::min(seconds, 50.f / rate);
    auto make = [&](LFOStorage *from, pdata *with) {
        auto *source = new LFOModulationSource();
        source->setIsVoice(l < n_lfos_voice);
        source->assign(&storage, from, with, nullptr, steps, segments, formula, true);
        if (from->shape.val.i == lt_formula)
        {
            Surge::Formula::setupEvaluatorStateFrom(source->formulastate, patch(), s);
            source->formulastate.velocity = 100;
        }
        // the original tells an error once only, so it is kept with its formula
        auto learnFault = [&] {
            if (from->shape.val.i == lt_formula && source->formulastate.error && !source->formulastate.error->empty())
                desk->faults[formula->formulaString] = *source->formulastate.error;
        };
        if (desk->faults.size() > 64) desk->faults.clear();
        learnFault();
        source->attack();
        learnFault();
        return source;
    };
    auto *shown = make(&lfo, values);
    LFOStorage other = lfo;
    std::copy(std::begin(values), std::end(values), std::begin(full));
    LFOModulationSource *ghost = nullptr;
    int kind = 0;
    if (lfo.rate.deactivated && !(lfo.shape.val.i == lt_formula && !shown->formulastate.useRate))
    {
        const float slow = std::log2((lfo.shape.val.i == lt_mseg ? segments->totalDuration : 1.f) / seconds);
        other.rate.deactivated = false;
        other.rate.val.f = full[lfo.rate.param_id_in_scene].f = slow;
        other.start_phase.val.f = full[lfo.start_phase.param_id_in_scene].f = 0.f;
        kind = 2;
    }
    else if (lfo.magnitude.val.f != lfo.magnitude.val_max.f && !(lfo.shape.val.i == lt_formula && !shown->formulastate.useAmplitude))
    {
        other.magnitude.val.f = full[lfo.magnitude.param_id_in_scene].f = 1.f;
        kind = 1;
    }
    if (kind != 0) ghost = make(&other, full);
    if (lfo.shape.val.i == lt_formula && !shown->formulastate.useEnvelope) seconds = 5.5f;
    const int total = std::max(width, int(seconds * storage.samplerate / BLOCK_SIZE)), step = total / 1000 + 1;
    std::vector<float> line{total * storage.samplerate_inv * BLOCK_SIZE, lfo.delay.deactivated ? 0.f : 1.f, float(kind)};
    int left = -1;
    for (int at = 0; at < total; at += step)
    {
        float low = 1e6f, high = -1e6f, envelope = 0.f, ghostLow = 1e6f, ghostHigh = -1e6f;
        for (int n = 0; n < step; n++)
        {
            shown->process_block();
            if (ghost) ghost->process_block();
            if (left < 0 && shown->env_state == lfoeg_stuck) left = int(hold * storage.samplerate / BLOCK_SIZE);
            else if (left == 0 && shown->env_state == lfoeg_stuck)
            {
                shown->release();
                if (ghost) ghost->release();
            }
            else if (left > 0) left--;
            const float now = shown->get_output(output);
            low = std::min(low, now);
            high = std::max(high, now);
            envelope += shown->env_val * (lfo.shape.val.i == lt_formula && !shown->formulastate.useAmplitude ? 1.f : lfo.magnitude.get_extended(lfo.magnitude.val.f));
            if (ghost)
            {
                const float value = ghost->get_output(output);
                ghostLow = std::min(ghostLow, value);
                ghostHigh = std::max(ghostHigh, value);
            }
        }
        for (float value : {low, high, envelope / float(step), ghost ? ghostLow : 0.f, ghost ? ghostHigh : 0.f}) line.push_back(std::isfinite(value) ? value : 0.f);
    }
    if (lfo.shape.val.i == lt_formula)
    {
        line[1] = shown->formulastate.useEnvelope ? 1.f : 0.f;
        if (shown->formulastate.error && !shown->formulastate.error->empty()) desk->faults[formula->formulaString] = *shown->formulastate.error;
        const auto found = desk->faults.find(formula->formulaString);
        desk->fault = found == desk->faults.end() ? "" : found->second;
    }
    for (auto *source : {shown, ghost})
        if (source)
        {
            source->completedModulation();
            delete source;
        }
    return line;
}

// what the steps become with the rate, the deform and the envelope, over one round: pairs of the value and the envelope
std::vector<float> stepped(int s, int l)
{
    auto &storage = synth().storage;
    auto &lfo = patch().scene[s].lfo[l];
    pdata values[n_scene_params]{};
    for (auto *p : {&lfo.delay, &lfo.attack, &lfo.hold, &lfo.decay, &lfo.sustain, &lfo.release, &lfo.magnitude, &lfo.rate, &lfo.shape, &lfo.start_phase, &lfo.deform})
        values[p->param_id_in_scene].i = p->val.i;
    values[lfo.trigmode.param_id_in_scene].i = lm_keytrigger;
    float slowest = -1.2f;
    if (lfo.rate.temposync) slowest = std::max(slowest, float(std::log2(std::exp2(-1.2f) * storage.temposyncratio_inv)));
    const float rate = std::max(lfo.rate.val.f, slowest);
    values[lfo.rate.param_id_in_scene].f = rate;
    const float cycle = storage.samplerate / BLOCK_SIZE / (std::exp2(rate) * (lfo.rate.temposync ? storage.temposyncratio : 1.f));
    auto *source = new LFOModulationSource();
    source->assign(&storage, &lfo, values, nullptr, &patch().stepsequences[s][l], &patch().msegs[s][l], &patch().formulamods[s][l], true);
    source->setIsVoice(l < n_lfos_voice);
    source->attack();
    const int total = std::max(16 * 288, int(cycle * n_stepseqsteps)), step = total / 2000 + 1;
    int left = -1;
    std::vector<float> line{cycle * n_stepseqsteps / float(step)}; // points in a round
    for (int at = 0; at < total; at += step)
    {
        float value = 0.f, envelope = 0.f;
        for (int n = 0; n < step; n++)
        {
            source->process_block();
            if (left < 0 && source->env_state == lfoeg_stuck) left = int(4 * cycle);
            else if (left == 0 && source->env_state == lfoeg_stuck) source->release();
            else if (left > 0) left--;
            value += source->get_output(0);
            envelope += source->env_val * lfo.magnitude.get_extended(lfo.magnitude.val.f);
        }
        line.push_back(value / float(step));
        line.push_back(envelope / float(step));
    }
    delete source;
    return line;
}

// from -2 to 2, as in the small display of the waveshaper
std::vector<float> shaper(int type, float drive, bool wave)
{
    using namespace sst::waveshapers;
    const auto shape = WaveshaperType(type);
    auto *process = GetQuadWaveshaper(shape);
    float start alignas(16)[n_waveshaper_registers];
    initializeWaveshaperRegister(shape, start);
    QuadWaveshaperState state;
    auto fresh = [&]() {
        for (int at = 0; at < n_waveshaper_registers; at++) state.R[at] = SIMD_MM(set1_ps)(start[at]);
        state.init = SIMD_MM(cmpeq_ps)(SIMD_MM(setzero_ps)(), SIMD_MM(setzero_ps)());
    };
    fresh();
    const auto amount = SIMD_MM(set1_ps)(drive);
    std::vector<float> line;
    const int count = wave ? 256 : 84;
    for (int at = 0; at < count; at++)
    {
        const float x = wave ? std::sin(float(at) / 255.f * 4.f * float(M_PI)) : -2.15f + float(at) * 0.05f;
        alignas(16) float result[4]{x, x, x, x};
        if (process) SIMD_MM(store_ps)(result, process(&state, SIMD_MM(set1_ps)(x), amount));
        if (!wave) fresh();
        if (wave || at >= 3)
        {
            line.push_back(x);
            line.push_back(result[0]);
        }
    }
    return line;
}

// pairs of a frequency and a level in dB
std::vector<float> filter(int type, int subtype, float cutoff, float resonance, float gain)
{
    static auto *plotter = new sst::filters::FilterPlotter(15);
    auto settings = sst::filters::FilterPlotParameters();
    settings.inputAmplitude *= std::exp2(gain / 18.f);
    const auto [frequencies, levels] = plotter->plotFilterMagnitudeResponse(sst::filters::FilterType(type), sst::filters::FilterSubType(subtype), cutoff, resonance, settings);
    std::vector<float> line;
    float next = 12.f;
    for (size_t at = 0; at < frequencies.size(); at++)
        if (frequencies[at] >= next && frequencies[at] < 26000.f)
        {
            next = frequencies[at] * 1.01f;
            line.push_back(frequencies[at]);
            line.push_back(levels[at]);
        }
    return line;
}
}

// the scripts of the editor's own engine, which draws their tables
void makeTables()
{
    static std::vector<uint8_t> part(1 << 16);
    while (true)
    {
        const std::string question = desk->instance->scriptQuestion();
        if (question.empty()) return;
        const size_t gap = question.find(' ');
        const int size = askTable(question.substr(0, gap), question.substr(gap + 1), part.data(), part.size());
        desk->instance->scriptAnswer(size > 0 ? part.data() : nullptr, size > 0 ? size_t(size) : 0);
    }
}

extern "C"
{
void surge_library(const uint8_t *data, size_t size);

void surge_desk(void *room, size_t size)
{
    memory = create_arena(room, size);
    scriptLimit = 30000000;
}

// a question is "<name> <words>", its answer JSON or floats
int surge_ask(const char *input, size_t length, uint8_t *out, size_t capacity)
{
    ArenaScope scope(memory);
    const std::string question(input, strnlen(input, std::min(length, size_t(1 << 20))));
    const size_t gap = question.find(' ');
    const std::string name = question.substr(0, gap), rest = gap == std::string::npos ? "" : question.substr(gap + 1);
    if (name == "open") { open(float(atof(rest.c_str()))); return answer(out, capacity); }
    if (name == "table" || name == "part") return askTable(name, rest, out, capacity);
    if (!desk) return -2;
    if (name == "sync")
    {
        sync(input + 5, length - 5);
        makeTables();
        return answer(out, capacity);
    }
    const auto n = numbers(rest);
    auto at = [&](size_t index) { return index < n.size() ? n[index] : 0.0; };
    const size_t second = rest.find(' ');
    const std::string words = second == std::string::npos ? "" : rest.substr(second + 1);
    if (name == "menu") menu(int(at(0)));
    else if (name == "defaults") defaults(int(at(0)), int(at(1)));
    else if (name == "parse") parse(int(at(0)), words);
    else if (name == "print") print(int(at(0)), float(at(1)));
    else if (name == "depth") depth(int(at(0)), float(at(1)), at(2) != 0);
    else if (name == "parseDepth") parseDepth(int(at(0)), words);
    else if (name == "osc") return curve(oscillator(int(at(0)), int(at(1)), int(at(2))), out, capacity);
    else if (name == "lfo") return curve(modulator(int(at(0)), int(at(1)), int(at(2)), int(at(3))), out, capacity);
    else if (name == "steps") return curve(stepped(int(at(0)), int(at(1))), out, capacity);
    else if (name == "tempo")
    {
        synth().storage.temposyncratio = std::max(float(at(0)), 1.f) / 120.f;
        synth().storage.temposyncratio_inv = 1.f / synth().storage.temposyncratio;
        desk->answer = "";
    }
    else if (name == "shaper") return curve(shaper(int(at(0)), float(at(1)), at(2) != 0), out, capacity);
    else if (name == "filter") return curve(filter(int(at(0)), int(at(1)), float(at(2)), float(at(3)), float(at(4))), out, capacity);
    else if (name == "envelope")
    {
        const size_t third = words.find(' ');
        const std::string op = third == std::string::npos ? "get" : words.substr(third + 1);
        envelope(int(at(0)), int(at(1)), op.substr(0, op.find(' ')), op.find(' ') == std::string::npos ? std::vector<double>() : numbers(op.substr(op.find(' ') + 1)));
    }
    else if (name == "sequence") sequence(int(at(0)), int(at(1)), n.size() > 2 ? std::vector<double>(n.begin() + 2, n.end()) : std::vector<double>());
    else if (name == "tuning") tuning(rest.substr(0, second), words);
    else if (name == "headlines") headlines(int(at(0)));
    else if (name == "options") options(int(at(0)));
    else if (name == "targets") targets(int(at(0)));
    else if (name == "extras") extras(int(at(0)), int(at(1)));
    else if (name == "formula") desk->answer = patch().formulamods[int(at(0))][int(at(1))].formulaString;
    else if (name == "script") desk->answer = Surge::WavetableScript::LuaWTEvaluator::defaultWavetableScript();
    else if (name == "fault") desk->answer = desk->fault;
    else return -3;
    return answer(out, capacity);
}
}
