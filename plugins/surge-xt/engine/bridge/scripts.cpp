// The scripts of the formula modulator and of wavetables run on the audio thread of the studio and in a worker. One that never ends or
// takes all memory ends with an error of its own, as one with a mistake does.
#include "scripts.h"
#include "SurgeStorage.h"
#include "LuaSupport.h"

extern "C" {bool surge_script_runs = false;}
int odplug::scriptLimit = 3000000;

static void stop(lua_State *L, lua_Debug *) { luaL_error(L, "The script does not come to an end!"); }

int surge_protected_call(lua_State *L, int args, int results, int handler)
{
    const bool before = surge_script_runs;
    surge_script_runs = true;
    if (!before) lua_sethook(L, stop, LUA_MASKCOUNT, odplug::scriptLimit);
    const int result = lua_pcallk(L, args, results, handler, 0, nullptr);
    if (!before) lua_sethook(L, nullptr, 0, 0);
    surge_script_runs = before;
    return result;
}
