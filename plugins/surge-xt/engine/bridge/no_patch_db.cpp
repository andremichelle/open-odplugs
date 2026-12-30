// The patches are openDAW's presets, so the original's patch database (SQLite) is left out. The engine only asks it when it scans a folder.
#include "PatchDB.h"

namespace Surge::PatchStorage
{
struct PatchDB::WriterWorker {};
PatchDB::PatchDB(SurgeStorage *storage) : storage(storage) {}
PatchDB::~PatchDB() = default;
void PatchDB::initialize() {}
void PatchDB::prepareForWrites() {}
void PatchDB::considerFXPForLoad(const fs::path &, const std::string &, const std::string &, const CatType) const {}
void PatchDB::addRootCategory(const std::string &, CatType) {}
void PatchDB::addSubCategory(const std::string &, const std::string &, CatType) {}
void PatchDB::erasePatchByID(int) {}
std::vector<std::string> PatchDB::readUserFavorites() { return {}; }
std::unordered_map<std::string, std::pair<int, int64_t>> PatchDB::readAllPatchPathsWithIdAndModTime() { return {}; }
}
