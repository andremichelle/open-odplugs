// The memory of the engine. An odPlug has no heap, only the state of each instance. The end of that state is the arena all C++ of this
// instance allocates from. Before the first instance (constructors of statics) and for what all instances share there is a static arena.
#pragma once
#include <cstddef>

namespace odplug
{
struct Arena;
Arena *create_arena(void *memory, size_t size);
Arena *use_arena(Arena *arena); // nullptr is the shared one, returns the one before
size_t arena_peak(const Arena *arena);
size_t arena_room(); // what the arena in use can still give, less a reserve for what the engine makes on its own

struct ArenaScope
{
    explicit ArenaScope(Arena *arena) : before(use_arena(arena)) {}
    ~ArenaScope() { use_arena(before); }
    Arena *before;
};
}
