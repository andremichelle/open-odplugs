#pragma once
#include <cstddef>
#include <cstdint>
#include <string>

namespace odplug
{
int askTable(const std::string &name, const std::string &rest, uint8_t *out, size_t capacity);
}
