// The native build only: no chance from the machine, so the original and the port can be compared sample by sample.
#pragma once
#ifdef __cplusplus
#include <random>
namespace std
{
struct fixed_device { unsigned operator()() { return 20261230u; } };
}
#define random_device fixed_device
#endif
