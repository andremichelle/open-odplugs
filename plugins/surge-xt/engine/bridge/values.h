#pragma once
#include "instance.h"

namespace odplug
{
std::string json(const std::string &text);
std::string digits(double value);
float read(SurgeSynthesizer &synth, const Field &field);
}
