cmake_minimum_required(VERSION 3.22.1)
project(mascaron_maker_android LANGUAGES C)

# The maker's data is a resource of the library, once for every kind of processor
add_library(mascaron_maker SHARED jni.c ../../../../c/mascaron_maker.c)
target_include_directories(mascaron_maker PRIVATE ../../../../c/include)
target_compile_definitions(mascaron_maker PRIVATE MASCARON_MAKER_DATA_OUTSIDE)
target_compile_options(mascaron_maker PRIVATE -O2 -g0 -ffp-contract=off -fvisibility=hidden -w)
target_link_options(mascaron_maker PRIVATE -Wl,--gc-sections -Wl,-z,max-page-size=16384)
target_link_libraries(mascaron_maker PRIVATE m)
