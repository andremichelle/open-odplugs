// The three things the plotter of the filters takes from JUCE
#pragma once
#include "pffft.h"
#include <algorithm>
#include <cmath>
#include <cstring>
#include <numeric>
#include <vector>

namespace juce
{
template <typename T> struct MathConstants { static constexpr T sqrt2 = T(1.4142135623730950488); };
struct Decibels { static float gainToDecibels(float gain) { return gain > 1e-5f ? 20.f * std::log10(gain) : -100.f; } };
namespace dsp
{
struct FFT
{
    explicit FFT(int order) : size(1 << order), setup(pffft_new_setup(size, PFFFT_REAL)) {}
    ~FFT() { pffft_destroy_setup(setup); }
    void performFrequencyOnlyForwardTransform(float *data, bool) const
    {
        auto *room = static_cast<float *>(pffft_aligned_malloc(size_t(size) * 3 * sizeof(float)));
        std::memcpy(room, data, size_t(size) * sizeof(float));
        pffft_transform_ordered(setup, room, room + size, room + 2 * size, PFFFT_FORWARD);
        const float *spectrum = room + size;
        data[0] = std::fabs(spectrum[0]);
        data[size / 2] = std::fabs(spectrum[1]);
        for (int bin = 1; bin < size / 2; bin++) data[bin] = std::hypot(spectrum[2 * bin], spectrum[2 * bin + 1]);
        pffft_aligned_free(room);
    }
    int size;
    PFFFT_Setup *setup;
};
}
}
