#include "heap.h"
#include <cstdint>
#include <cstring>

#ifdef __EMSCRIPTEN__
// Two level segregated lists: allocating and freeing take the same few steps whatever the arena holds, as the audio thread needs it.
namespace odplug
{
constexpr size_t Align = 16, Header = 16, MinBlock = 32;
constexpr int Fine = 4, Lists = 28;

struct Block
{
    uint32_t size; // of the whole block, bit 0: free
    uint32_t previous; // the size of the block before it in memory
    uint32_t pad[2];
    Block *next, *prior; // only while free
};

struct Arena
{
    uint32_t coarse;
    uint32_t fine[Lists];
    Block *heads[Lists][1 << Fine];
    uint8_t *begin, *end;
    size_t used, peak;
};

static size_t sizeOf(const Block *block) { return block->size & ~size_t(15); }
static bool isFree(const Block *block) { return (block->size & 1) != 0; }

static void indexOf(size_t size, int &coarse, int &fine)
{
    const int top = 31 - __builtin_clz(uint32_t(size));
    coarse = top - 4;
    fine = int((size >> (top - Fine)) & ((1 << Fine) - 1));
}

static Block *after(const Arena *arena, Block *block)
{
    auto *next = reinterpret_cast<uint8_t *>(block) + sizeOf(block);
    return next < arena->end ? reinterpret_cast<Block *>(next) : nullptr;
}

static void insert(Arena *arena, Block *block)
{
    int coarse, fine;
    indexOf(sizeOf(block), coarse, fine);
    block->size |= 1;
    block->prior = nullptr;
    block->next = arena->heads[coarse][fine];
    if (block->next) block->next->prior = block;
    arena->heads[coarse][fine] = block;
    arena->fine[coarse] |= 1u << fine;
    arena->coarse |= 1u << coarse;
}

static void remove(Arena *arena, Block *block)
{
    int coarse, fine;
    indexOf(sizeOf(block), coarse, fine);
    if (block->next) block->next->prior = block->prior;
    if (block->prior) block->prior->next = block->next;
    else
    {
        arena->heads[coarse][fine] = block->next;
        if (!block->next)
        {
            arena->fine[coarse] &= ~(1u << fine);
            if (arena->fine[coarse] == 0) arena->coarse &= ~(1u << coarse);
        }
    }
    block->size &= ~1u;
}

static void resize(Arena *arena, Block *block, size_t size)
{
    block->size = uint32_t(size) | (block->size & 1);
    if (auto *next = after(arena, block)) next->previous = uint32_t(size);
}

Arena *create_arena(void *memory, size_t size)
{
    auto address = (reinterpret_cast<uintptr_t>(memory) + 15) & ~uintptr_t(15);
    auto *arena = reinterpret_cast<Arena *>(address);
    memset(arena, 0, sizeof(Arena));
    arena->begin = reinterpret_cast<uint8_t *>((address + sizeof(Arena) + 15) & ~uintptr_t(15));
    const size_t length = (reinterpret_cast<uintptr_t>(memory) + size - reinterpret_cast<uintptr_t>(arena->begin)) & ~size_t(15);
    arena->end = arena->begin + length;
    auto *block = reinterpret_cast<Block *>(arena->begin);
    block->size = uint32_t(length);
    block->previous = 0;
    insert(arena, block);
    return arena;
}

static void *allocate(Arena *arena, size_t bytes)
{
    size_t need = (bytes + Header + Align - 1) & ~(Align - 1);
    if (need < MinBlock) need = MinBlock;
    // the next class up, every block in it is large enough
    size_t rounded = need;
    const int top = 31 - __builtin_clz(uint32_t(rounded));
    rounded += (size_t(1) << (top - Fine)) - 1;
    int coarse, fine;
    indexOf(rounded, coarse, fine);
    uint32_t mask = arena->fine[coarse] & (~0u << fine);
    if (mask == 0)
    {
        const uint32_t above = coarse + 1 < 32 ? arena->coarse & (~0u << (coarse + 1)) : 0;
        if (above == 0) return nullptr;
        coarse = __builtin_ctz(above);
        mask = arena->fine[coarse];
    }
    auto *block = arena->heads[coarse][__builtin_ctz(mask)];
    remove(arena, block);
    const size_t rest = sizeOf(block) - need;
    if (rest >= MinBlock)
    {
        auto *tail = reinterpret_cast<Block *>(reinterpret_cast<uint8_t *>(block) + need);
        block->size = uint32_t(need);
        tail->previous = uint32_t(need);
        tail->size = 0;
        resize(arena, tail, rest);
        insert(arena, tail);
    }
    arena->used += sizeOf(block);
    if (arena->used > arena->peak) arena->peak = arena->used;
    return reinterpret_cast<uint8_t *>(block) + Header;
}

static void release(Arena *arena, void *pointer)
{
    auto *block = reinterpret_cast<Block *>(static_cast<uint8_t *>(pointer) - Header);
    arena->used -= sizeOf(block);
    if (auto *next = after(arena, block); next && isFree(next))
    {
        remove(arena, next);
        resize(arena, block, sizeOf(block) + sizeOf(next));
    }
    if (block->previous != 0)
    {
        auto *prior = reinterpret_cast<Block *>(reinterpret_cast<uint8_t *>(block) - block->previous);
        if (isFree(prior))
        {
            remove(arena, prior);
            resize(arena, prior, sizeOf(prior) + sizeOf(block));
            block = prior;
        }
    }
    insert(arena, block);
}

constexpr size_t SharedSize = 5 << 18;
alignas(16) static uint8_t sharedMemory[SharedSize];
static Arena *shared = nullptr;
static Arena *current = nullptr;

static Arena *sharedArena()
{
    if (!shared) shared = create_arena(sharedMemory, SharedSize);
    return shared;
}

Arena *use_arena(Arena *arena)
{
    auto *before = current;
    current = arena;
    return before;
}

size_t arena_peak(const Arena *arena) { return arena ? arena->peak : sharedArena()->peak; }

size_t arena_room()
{
    constexpr size_t Reserve = 4 << 20;
    const auto *arena = current ? current : sharedArena();
    const size_t used = arena->used + Reserve, size = size_t(arena->end - arena->begin);
    return used < size ? size - used : 0;
}

// what the shared arena gave stays there, whoever frees it
static Arena *ownerOf(void *pointer)
{
    auto *byte = static_cast<uint8_t *>(pointer);
    return byte >= sharedMemory && byte < sharedMemory + SharedSize ? sharedArena() : current;
}
}

extern "C"
{
[[noreturn]] void surge_out_of_memory(size_t size);

void *malloc(size_t size)
{
    using namespace odplug;
    void *result = allocate(current ? current : sharedArena(), size);
    if (!result) surge_out_of_memory(size);
    return result;
}

void free(void *pointer)
{
    using namespace odplug;
    if (pointer) release(ownerOf(pointer), pointer);
}

void *calloc(size_t count, size_t size)
{
    void *result = malloc(count * size);
    memset(result, 0, count * size);
    return result;
}

void *realloc(void *pointer, size_t size)
{
    using namespace odplug;
    if (!pointer) return malloc(size);
    if (size == 0) { free(pointer); return nullptr; }
    const size_t had = sizeOf(reinterpret_cast<Block *>(static_cast<uint8_t *>(pointer) - Header)) - Header;
    if (had >= size) return pointer;
    void *result = malloc(size);
    memcpy(result, pointer, had);
    free(pointer);
    return result;
}

// for Lua, which makes an error of its own out of a null
extern bool surge_script_runs; // scripts.cpp
void *surge_try_realloc(void *pointer, size_t size)
{
    using namespace odplug;
    if (!surge_script_runs) return realloc(pointer, size); // outside of a script nothing would catch the error
    const size_t had = pointer ? sizeOf(reinterpret_cast<Block *>(static_cast<uint8_t *>(pointer) - Header)) - Header : 0;
    if (had >= size) return pointer;
    void *result = arena_room() < size ? nullptr : allocate(current, size);
    if (!result || !pointer) return result;
    memcpy(result, pointer, had);
    free(pointer);
    return result;
}

// blocks are aligned to 16, more is asked for nowhere
void *aligned_alloc(size_t, size_t size) { return malloc(size); }
void *memalign(size_t, size_t size) { return malloc(size); }
int posix_memalign(void **out, size_t, size_t size) { *out = malloc(size); return 0; }
size_t malloc_usable_size(void *pointer)
{
    return odplug::sizeOf(reinterpret_cast<odplug::Block *>(static_cast<uint8_t *>(pointer) - odplug::Header)) - odplug::Header;
}
void *emscripten_builtin_malloc(size_t size) { return malloc(size); }
void *emscripten_builtin_calloc(size_t count, size_t size) { return calloc(count, size); }
void *emscripten_builtin_memalign(size_t, size_t size) { return malloc(size); }
void emscripten_builtin_free(void *pointer) { free(pointer); }
void *__libc_malloc(size_t size) { return malloc(size); }
void *__libc_calloc(size_t count, size_t size) { return calloc(count, size); }
void __libc_free(void *pointer) { free(pointer); }
}
#else
#include <cstdlib>
namespace odplug
{
Arena *create_arena(void *, size_t) { return nullptr; }
Arena *use_arena(Arena *) { return nullptr; }
size_t arena_peak(const Arena *) { return 0; }
size_t arena_room() { return size_t(1) << 32; }
}
#endif
