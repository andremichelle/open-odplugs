// The state of the engine as values of fields, for the converter and the editor's worker.
#include "values.h"
#include <cmath>
#include <cstdio>

namespace odplug
{
std::string json(const std::string &text)
{
    std::string out = "\"";
    for (unsigned char c : text)
    {
        if (c == '"' || c == '\\') { out += '\\'; out += char(c); }
        else if (c == '\n') out += "\\n";
        else if (c < 32) { char hex[8]; snprintf(hex, 8, "\\u%04x", c); out += hex; }
        else out += char(c);
    }
    return out + "\"";
}

std::string digits(double value)
{
    if (value == std::floor(value) && std::fabs(value) < 1e9) return std::to_string(long(value));
    char text[32];
    snprintf(text, 32, "%.7g", value);
    return text;
}

// what the engine holds in a field, as the field holds it
float read(SurgeSynthesizer &synth, const Field &field)
{
    auto &storage = synth.storage;
    auto &patch = storage.getPatch();
    if (field.param >= 0)
    {
        auto &p = *patch.param_ptr[field.param];
        // the feedback of an old patch only goes up, that of a new oscillator goes both ways
        if (field.kind == Kind::Unit && p.ctrltype == ct_osc_feedback) return 0.5f + 0.5f * p.val.f;
        if (field.kind == Kind::Unit) return p.ctrltype == ct_none ? 0.f : p.get_value_f01();
        if (field.kind == Kind::Options) return float(optionsOf(p));
        if (field.role == Role::FilterOffset) return patch.scene[field.scene].f2_cutoff_is_offset.val.b ? p.val.f : 0.f;
        if (&p == &patch.scene[0].filterunit[1].cutoff && patch.scene[0].f2_cutoff_is_offset.val.b) return 440.f * std::exp2(3.f / 12.f);
        if (&p == &patch.scene[1].filterunit[1].cutoff && patch.scene[1].f2_cutoff_is_offset.val.b) return 440.f * std::exp2(3.f / 12.f);
        if (p.valtype == vt_float) return toField(field, p.val.f);
        return p.valtype == vt_bool ? float(p.val.b) : float(p.val.i);
    }
    if (field.kind == Kind::Play)
    {
        auto *source = static_cast<ControllerModulationSource *>(patch.scene[0].modsources[ms_ctrl1 + field.index]);
        if (field.role == Role::Macro) return source->get_target01(0);
        if (field.role == Role::MacroBipolar) return source->is_bipolar();
        return field.role == Role::Expression ? 0.f : 0.f;
    }
    if (field.role == Role::FrameSize) return 0.f;
    return float(settingOf(storage, field));
}
}
