# The compiled steps as a static library, the same for every game (docs/STEPS.md). cmake/build_steps.cmake builds it.
cmake_minimum_required(VERSION 3.19)
project(GenesisSteps C)
set(CMAKE_C_STANDARD 11)
set(engine "${CMAKE_CURRENT_LIST_DIR}/../..")
set(include_dirs "${engine}/runner" "${engine}/runner/include" "${engine}/runner/video" "${engine}/recompiler/src"
    "${engine}/external/m68k-recomp-core/common")
add_executable(m68k_steps_gen m68k_steps_gen.c "${engine}/recompiler/src/m68k_decoder.c" "${engine}/recompiler/src/rom_parser.c")
target_include_directories(m68k_steps_gen PRIVATE ${include_dirs})
set(out "${CMAKE_CURRENT_BINARY_DIR}/generated")
set(generated "${out}/m68k_steps_table.c")
foreach(i RANGE 0 127)
    string(LENGTH "${i}" n)
    math(EXPR n "3 - ${n}")
    string(REPEAT "0" ${n} zeros)
    list(APPEND generated "${out}/m68k_steps_${zeros}${i}.c")   # SHARDS in m68k_steps_gen.c
endforeach()
file(MAKE_DIRECTORY "${out}")
add_custom_command(OUTPUT ${generated} COMMAND m68k_steps_gen "${out}" DEPENDS m68k_steps_gen
    COMMENT "Writing the 68000 steps" VERBATIM)
add_library(genesis_steps STATIC ${generated} genesis_steps.c z80_steps_main.c z80_steps_cb.c z80_steps_ed.c z80_steps_dd.c
    z80_steps_fd.c z80_steps_dcb.c)
target_include_directories(genesis_steps PRIVATE "${CMAKE_CURRENT_LIST_DIR}" ${include_dirs})
target_compile_options(genesis_steps PRIVATE -O2 -w)
set_target_properties(genesis_steps PROPERTIES ARCHIVE_OUTPUT_DIRECTORY "${CMAKE_BINARY_DIR}/lib")
