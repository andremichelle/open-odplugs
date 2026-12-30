// What sst-plugininfra asks an operating system for. A plugin in openDAW has no files: every path is one that does not exist.

#include "filesystem/import.h"
#include "sst/plugininfra/cpufeatures.h"
#include "sst/plugininfra/misc_platform.h"
#include "sst/plugininfra/paths.h"

#include <cerrno>
#include <cstring>

namespace sst::plugininfra
{
namespace paths
{
std::string CMAKE_INSTALL_PREFIX{"/"};

fs::path homePath() { return fs::path{"/user"}; }

fs::path sharedLibraryBinaryPath() { return fs::path{"/ui.wasm"}; }

fs::path bestDocumentsVendorFolderPathFor(const std::string &, const std::string &)
{
    return fs::path{"/user"};
}

fs::path bestLibrarySharedVendorFolderPathFor(const std::string &, const std::string &, bool userLevel)
{
    return userLevel ? fs::path{"/factory-local"} : fs::path{"/factory"};
}
fs::path createTemporaryDirectory(const std::string &) { return {}; }
} // namespace paths

namespace misc_platform
{
bool isDarkMode() { return true; }
void allocateConsole() {}
std::string toOSCase(const std::string &text) { return text; }
std::string stackTraceToString(int) { return {}; }
std::string getLastSystemError() { return std::string(strerror(errno)); }
} // namespace misc_platform

namespace cpufeatures
{
std::string brand() { return "WebAssembly"; }
bool isArm() { return false; }
bool isX86() { return false; }
bool hasSSE2() { return false; }
bool hasAVX() { return false; }
FPUStateGuard::FPUStateGuard() : priorS(0) {}
FPUStateGuard::~FPUStateGuard() = default;
} // namespace cpufeatures
} // namespace sst::plugininfra
