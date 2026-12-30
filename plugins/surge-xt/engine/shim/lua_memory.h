// Lua gets a null when the memory of the instance runs out, and reports that as an error of the script
#include <stdlib.h>
void *surge_try_realloc(void *pointer, size_t size);
#define realloc surge_try_realloc
