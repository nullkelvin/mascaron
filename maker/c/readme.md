# Mascaron maker for C and C++

The [maker](../readme.md) as C code that needs nothing but the standard library. Swift, Dart and Android use the same files.

| File | |
|---|---|
| `include/mascaron_maker.hpp` | For C++17: `mascaron::make(mascaron::photo("portrait.jpg"))` |
| `include/mascaron_maker.h` | For C: two functions |
| `mascaron_maker.c`, `mascaron_maker_data.h` | The maker itself, written by [build.sh](../build.sh) from the Rust code |

Use it with [CMake](../readme.md#install), or add the `.c` file to your project and `include` to its paths. Compile the `.c` file with `-O2`, also in debug builds: a face takes about five times as long without. It takes about a minute.

In C:

```c
#include "mascaron_maker.h"

mascaron_answer *a = mascaron_make(photo, photo_size, 0, 0, "eyes=blue\nname=Ana");
if (a->ok) fwrite(a->masc, 1, a->masc_size, file);
else puts(a->text);          /* trouble=No face found. Use a photo that shows one face from the front. */
mascaron_done(a);
```
