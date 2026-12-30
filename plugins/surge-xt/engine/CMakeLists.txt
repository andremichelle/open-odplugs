# The engine of Surge XT (src/common of the original, unchanged but for patches/) and the bridge to the odPlug, as one static library.
# Two builds: with emcmake for the plugin (position independent, linked by Cargo into the module) and native for tests and references.
cmake_minimum_required(VERSION 3.20)
project(surge-odplug LANGUAGES C CXX ASM)
set(CMAKE_CXX_STANDARD 20)
set(CMAKE_CXX_STANDARD_REQUIRED ON)
set(CMAKE_CXX_EXTENSIONS OFF)
set(CMAKE_POSITION_INDEPENDENT_CODE ON)
set(SURGE "" CACHE PATH "The source of Surge XT")
set(L "${SURGE}/libs")
set(GENERATED "${CMAKE_CURRENT_BINARY_DIR}/generated")

if(EMSCRIPTEN)
    add_compile_options(-fPIC -mbulk-memory -msimd128 -msse2 -msse3 -mssse3 -msse4.1 -fno-math-errno -fno-trapping-math -fvisibility=hidden
        -ffunction-sections -fdata-sections -fwasm-exceptions -sSUPPORT_LONGJMP=wasm)
else()
    add_compile_options(-fno-math-errno -fno-trapping-math $<$<COMPILE_LANGUAGE:CXX>:-include${CMAKE_CURRENT_LIST_DIR}/tools/fixed_random.h>)
endif()
add_compile_options($<$<COMPILE_LANGUAGE:CXX>:-fno-char8_t> $<$<NOT:$<COMPILE_LANGUAGE:ASM>>:-w>)

set(SURGE_FULL_VERSION "1.4.2")
set(SURGE_MAJOR_VERSION 1)
set(SURGE_SUB_VERSION 4)
set(SURGE_RELEASE_VERSION 2)
set(SURGE_RELEASE_NUMBER 0)
set(SURGE_BUILD_IS_RELEASE true)
configure_file("${SURGE}/src/common/version.cpp.in" "${GENERATED}/version.cpp")
include("${SURGE}/src/cmake/CmakeRC.cmake")
cmrc_add_resource_library(surge-common-binary ALIAS surge::common-binary NAMESPACE surge_common_binary
    WHENCE "${SURGE}/resources/surge-shared"
    "${SURGE}/resources/surge-shared/configuration.xml"
    "${SURGE}/resources/surge-shared/memoryWavetable.wt"
    "${SURGE}/resources/surge-shared/paramdocumentation.xml"
    "${SURGE}/resources/surge-shared/README_UserArea.txt"
    "${SURGE}/resources/surge-shared/oscspecification.html"
    "${SURGE}/resources/surge-shared/windows.wt")
add_custom_command(OUTPUT "${GENERATED}/LuaSources.cpp" "${GENERATED}/include/lua/LuaSources.h"
    COMMAND ${CMAKE_COMMAND} -P lua2cpp.cmake "${GENERATED}" LuaSources.cpp lua/LuaSources.h Surge::LuaSources
        formula_prelude.lua formula_prelude_test.lua wtse_prelude.lua
    WORKING_DIRECTORY "${SURGE}/src/lua")

add_subdirectory("${L}/airwindows" airwindows EXCLUDE_FROM_ALL)
add_subdirectory("${L}/eurorack" eurorack EXCLUDE_FROM_ALL)

file(GLOB LUA_SOURCES "${L}/lua/lua-5.2.4/src/*.c" "${L}/lua/luabitop-1.0.4/bit.c")
add_library(lua STATIC ${LUA_SOURCES} "${L}/lua/surge-lua-openlibs.c")
target_include_directories(lua PUBLIC "${L}/lua/lua-5.2.4/src")
target_compile_definitions(lua PUBLIC LUA_COMPAT_ALL=1)
if(EMSCRIPTEN)
    set_source_files_properties("${L}/lua/lua-5.2.4/src/lauxlib.c" PROPERTIES COMPILE_OPTIONS "-include;${CMAKE_CURRENT_SOURCE_DIR}/shim/lua_memory.h")
endif()

file(READ "${SURGE}/src/common/CMakeLists.txt" LIST)
string(REGEX MATCH "add_library\\(\\\${PROJECT_NAME}[^)]*\\)" LIST "${LIST}")
string(REGEX MATCHALL "[A-Za-z0-9_/]+\\.cpp" FILES "${LIST}")
list(REMOVE_ITEM FILES version.cpp PatchDB.cpp PatchDBQueryParser.cpp)
set(SOURCES "${GENERATED}/version.cpp" "${GENERATED}/LuaSources.cpp")
foreach(FILE IN LISTS FILES)
    list(APPEND SOURCES "${SURGE}/src/common/${FILE}")
endforeach()
file(GLOB ZSTD "${L}/zstd/lib/common/*.c" "${L}/zstd/lib/compress/*.c" "${L}/zstd/lib/decompress/*.c")
file(GLOB BRIDGE "${CMAKE_CURRENT_LIST_DIR}/bridge/*.cpp" "${CMAKE_CURRENT_LIST_DIR}/bridge/*.c")
if(EMSCRIPTEN)
    list(APPEND BRIDGE "${CMAKE_CURRENT_LIST_DIR}/bridge/longjmp.S")
endif()
add_library(surge STATIC ${SOURCES} ${ZSTD} ${BRIDGE}
    "${L}/binn/binn.c" "${L}/pffft/pffft.c" "${L}/pffft/fft_convolve.cpp" "${L}/r8brain-free-src/r8bbase.cpp" "${L}/fmt/src/format.cc"
    "${L}/sst/sst-plugininfra/libs/strnatcmp/strnatcmp.cpp"
    "${L}/sst/sst-plugininfra/libs/tinyxml/src/tinystr.cpp" "${L}/sst/sst-plugininfra/libs/tinyxml/src/tinyxml.cpp"
    "${L}/sst/sst-plugininfra/libs/tinyxml/src/tinyxmlerror.cpp" "${L}/sst/sst-plugininfra/libs/tinyxml/src/tinyxmlparser.cpp")
target_compile_definitions(surge PUBLIC LINUX=1 SURGE_COMPILE_BLOCK_SIZE=32 SURGE_SKIP_ODDSOUND_MTS=1 SURGE_ODPLUG=1 HAS_LUA=1 HAS_JUCE=0
    SURGE_SKIP_JUCE_FOR_RACK=1 SST_SIMD_OMIT_NATIVE_ALIASES=1 SST_BASIC_BLOCKS_SIMD_OMIT_NATIVE_ALIASES=1 EURORACK_CLOUDS_IS_CLOUDS=1
    SST_EFFECTS_EURORACK=1 SURGE_XT_1X_WST=1 TIXML_USE_STL=1 ZSTD_DISABLE_ASM=1 ZSTD_MULTITHREAD=0 _USE_MATH_DEFINES=1)
target_include_directories(surge PUBLIC "${CMAKE_CURRENT_LIST_DIR}/shim" "${L}/sst/sst-plugininfra/libs/filesystem/ghc-filesystem/include" "${CMAKE_CURRENT_LIST_DIR}/bridge" "${GENERATED}/include"
    "${SURGE}/src/common" "${SURGE}/src/common/dsp" "${SURGE}/src/common/dsp/effects" "${SURGE}/src/common/dsp/filters"
    "${SURGE}/src/common/dsp/modulators" "${SURGE}/src/common/dsp/oscillators" "${SURGE}/src/common/dsp/utilities"
    "${SURGE}/src/common/dsp/vembertech" "${SURGE}/src/platform"
    "${L}/tuning-library/include" "${L}/PEGTL/include" "${L}/r8brain-free-src" "${L}/fmt/include" "${L}/binn/include" "${L}/binn/include/binn"
    "${L}/zstd/lib" "${L}/pffft" "${L}/simde" "${L}/sqlite-3.23.3"
    "${L}/sst/sst-cpputils/include" "${L}/sst/sst-basic-blocks/include" "${L}/sst/sst-filters/include" "${L}/sst/sst-filters/include-extras"
    "${L}/sst/sst-waveshapers/include" "${L}/sst/sst-effects/include" "${L}/sst/sst-plugininfra/include"
    "${L}/sst/sst-plugininfra/libs/tinyxml/include" "${L}/sst/sst-plugininfra/libs/tinyxml/include/tinyxml"
    "${L}/sst/sst-plugininfra/libs/strnatcmp")
target_link_libraries(surge PUBLIC airwindows eurorack lua surge::common-binary)
# or the compiler makes a call of calloc from the malloc and memset in calloc
set_source_files_properties("${CMAKE_CURRENT_LIST_DIR}/bridge/heap.cpp" PROPERTIES COMPILE_OPTIONS "-fno-builtin")
if(NOT EMSCRIPTEN)
    add_executable(convert "${CMAKE_CURRENT_LIST_DIR}/tools/convert.cpp")
    target_link_libraries(convert surge)
endif()
