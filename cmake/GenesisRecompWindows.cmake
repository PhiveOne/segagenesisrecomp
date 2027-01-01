# Existing title lists may discover the legacy VC SDL package before including
# the engine. Bind those imported targets to the selected MinGW installation.
# Local change (SDL3, 2026-12-24; C:\agent\SDL3_UPGRADE.md): the runner is SDL3.
# SDL3 comes from GENESIS_SDL3_ROOT (default: this checkout's .local/sdl3); the
# GCC runtime DLLs still come from GENESIS_MINGW_ROOT (the compiler's prefix).
include_guard(GLOBAL)
if(NOT MINGW)
    return()
endif()
get_filename_component(_genesis_compiler_dir "${CMAKE_C_COMPILER}" DIRECTORY)
get_filename_component(_genesis_mingw_default "${_genesis_compiler_dir}/.." REALPATH)
set(GENESIS_MINGW_ROOT "${_genesis_mingw_default}" CACHE PATH "MinGW runtime prefix (also used by cross builds)")
get_filename_component(_genesis_sdl3_default "${CMAKE_CURRENT_LIST_DIR}/../.local/sdl3" ABSOLUTE)
set(GENESIS_SDL3_ROOT "${_genesis_sdl3_default}" CACHE PATH "MinGW SDL3 prefix (include/SDL3, lib/cmake/SDL3, bin/SDL3.dll)")
if(NOT TARGET SDL3::SDL3 AND EXISTS "${GENESIS_SDL3_ROOT}/lib/cmake/SDL3")
    find_package(SDL3 CONFIG QUIET NO_DEFAULT_PATH PATHS "${GENESIS_SDL3_ROOT}/lib/cmake/SDL3")
endif()

function(genesisrecomp_windows_runtime target)
    # Local change: the manifest with the UTF-8 code page (MinGW enables the RC language by itself).
    # A library of its own, as windres does not take the include folders of a project in a path with spaces.
    if(NOT TARGET genesis_port_manifest)
        add_library(genesis_port_manifest OBJECT "${GENESIS_RUNNER_ENGINE_ROOT}/runner/genesis_port.rc")
    endif()
    target_sources(${target} PRIVATE $<TARGET_OBJECTS:genesis_port_manifest>)
    # Do this after a legacy title's staging commands, so it cannot replace the
    # selected SDL runtime with the VC package's different version.
    foreach(_dll libgcc_s_seh-1.dll libstdc++-6.dll libwinpthread-1.dll)
        if(EXISTS "${GENESIS_MINGW_ROOT}/bin/${_dll}")
            add_custom_command(TARGET ${target} POST_BUILD
                COMMAND "${CMAKE_COMMAND}" -E copy_if_different
                    "${GENESIS_MINGW_ROOT}/bin/${_dll}" "$<TARGET_FILE_DIR:${target}>"
                VERBATIM)
        endif()
    endforeach()
    if(EXISTS "${GENESIS_SDL3_ROOT}/bin/SDL3.dll")
        add_custom_command(TARGET ${target} POST_BUILD
            COMMAND "${CMAKE_COMMAND}" -E copy_if_different
                "${GENESIS_SDL3_ROOT}/bin/SDL3.dll" "$<TARGET_FILE_DIR:${target}>"
            VERBATIM)
    endif()
    add_custom_command(TARGET ${target} POST_BUILD
        COMMAND "${CMAKE_COMMAND}"
            "-DGENESIS_RUNTIME_EXE=$<TARGET_FILE:${target}>"
            "-DGENESIS_RUNTIME_BIN=${GENESIS_MINGW_ROOT}/bin"
            "-DGENESIS_RUNTIME_SEARCH_DIRS=${GENESIS_SDL3_ROOT}/bin"
            "-DGENESIS_RUNTIME_OBJDUMP=${CMAKE_OBJDUMP}"
            -P "${GENESIS_RUNNER_ENGINE_ROOT}/cmake/GenesisStageRuntime.cmake"
        VERBATIM)
endfunction()
