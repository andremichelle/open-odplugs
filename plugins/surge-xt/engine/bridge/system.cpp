// The system calls Emscripten's C library leaves to its page. There is no file, no clock and no process here: a plugin's module gets the
// functions of the odPlug's host only.
#ifdef __EMSCRIPTEN__
#include <cerrno>
#include <cstddef>
#include <cstdint>
#include <cstring>
#include <ctime>

// a locale asks for the names of the days and months when it is made
static size_t name(char *out, size_t size, const char *format, const struct tm *time)
{
    static const char *const days[] = {"Sunday", "Monday", "Tuesday", "Wednesday", "Thursday", "Friday", "Saturday"};
    static const char *const months[] = {"January", "February", "March", "April", "May", "June", "July", "August", "September", "October",
                                         "November", "December"};
    const char kind = format[0] == '%' ? format[1] : 0;
    const char *text = kind == 'A' || kind == 'a' ? days[unsigned(time->tm_wday) % 7]
                     : kind == 'B' || kind == 'b' ? months[unsigned(time->tm_mon) % 12]
                     : kind == 'p' ? (time->tm_hour < 12 ? "AM" : "PM") : "-";
    size_t length = kind == 'a' || kind == 'b' ? 3 : strlen(text);
    if (length >= size) return 0;
    memcpy(out, text, length);
    out[length] = 0;
    return length;
}

extern "C"
{
size_t strftime(char *out, size_t size, const char *format, const struct tm *time) { return name(out, size, format, time); }
size_t strftime_l(char *out, size_t size, const char *format, const struct tm *time, locale_t) { return name(out, size, format, time); }
[[noreturn]] void surge_abort(int reason); // panics to openDAW

[[noreturn]] void abort() { surge_abort(0); }
[[noreturn]] void exit(int) { surge_abort(0); }


double emscripten_get_now() { return 0.0; }
double emscripten_date_now() { return 0.0; }
double emscripten_get_now_res() { return 1.0; }
int _emscripten_get_now_is_monotonic() { return 1; }
size_t emscripten_get_heap_max() { return 0; }
void _gmtime_js(time_t, struct tm *time) { memset(time, 0, sizeof(*time)); }
void _localtime_js(time_t, struct tm *time) { memset(time, 0, sizeof(*time)); }
long long _mktime_js(struct tm *) { return 0; }
long long _timegm_js(struct tm *) { return 0; }
void _tzset_js(long *, int *, char **) {}
int system(const char *) { return -1; }

// seeds only, always the same
int getentropy(void *buffer, size_t length)
{
    static uint32_t state = 0x5075726eu;
    for (size_t index = 0; index < length; index++)
    {
        state = state * 1664525u + 1013904223u;
        static_cast<uint8_t *>(buffer)[index] = uint8_t(state >> 24);
    }
    return 0;
}

void emscripten_memcpy_js(void *to, const void *from, size_t size) { __builtin_memcpy(to, from, size); }

int __syscall_getcwd(intptr_t buffer, size_t size)
{
    if (size < 2) return -ERANGE;
    memcpy(reinterpret_cast<char *>(buffer), "/", 2);
    return 2;
}
int __syscall_dup3(int, int, int) { return -EBADF; }
int __syscall_fcntl64(int, int, ...) { return -EBADF; }
int __syscall_ioctl(int, int, ...) { return -EBADF; }
int __syscall_fstat64(int, intptr_t) { return -EBADF; }
int __syscall_stat64(intptr_t, intptr_t) { return -ENOENT; }
int __syscall_lstat64(intptr_t, intptr_t) { return -ENOENT; }
int __syscall_newfstatat(int, intptr_t, intptr_t, int) { return -ENOENT; }
int __syscall_openat(int, intptr_t, int, ...) { return -ENOENT; }
int __syscall_getdents64(int, intptr_t, size_t) { return -ENOENT; }
int __syscall_readlinkat(int, intptr_t, intptr_t, size_t) { return -ENOENT; }
int __syscall_mkdirat(int, intptr_t, int) { return -EROFS; }
int __syscall_unlinkat(int, intptr_t, int) { return -EROFS; }
int __syscall_rmdir(intptr_t) { return -EROFS; }
int __syscall_renameat(int, intptr_t, int, intptr_t) { return -EROFS; }
}
#endif
