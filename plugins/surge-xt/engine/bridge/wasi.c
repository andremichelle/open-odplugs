// The files and the environment of WASI: none. In C without its header, which declares the same functions with types of its own.
#ifdef __EMSCRIPTEN__
enum { BadFile = 8 };
int __wasi_fd_close(int file) { return BadFile; }
int __wasi_fd_read(int file, const void *vectors, unsigned long count, unsigned long *read) { return BadFile; }
int __wasi_fd_seek(int file, long long offset, int whence, long long *position) { return BadFile; }
int __wasi_environ_sizes_get(unsigned long *count, unsigned long *size) { *count = *size = 0; return 0; }
int __wasi_environ_get(char **entries, char *buffer) { return 0; }
// what is printed is dropped
int __wasi_fd_write(int file, const void *vectors, unsigned long count, unsigned long *written)
{
    unsigned long total = 0;
    for (unsigned long index = 0; index < count; index++) total += ((const unsigned long *)vectors)[index * 2 + 1];
    *written = total;
    return 0;
}
#endif
