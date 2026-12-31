# Local change: the compiled steps (docs/STEPS.md) for the runner's executables. The library is the same for every game,
# so it is built once in GENESIS_STEPS_DIR and shared.
option(GENESIS_STEPS "Run code without a recompiled function in compiled steps, not in the interpreters" ON)
if(IS_DIRECTORY "${CMAKE_CURRENT_LIST_DIR}/../.local")
    set(_genesis_steps_dir "${CMAKE_CURRENT_LIST_DIR}/../.local/steps")
else()
    set(_genesis_steps_dir "${CMAKE_BINARY_DIR}/steps")
endif()
get_filename_component(_genesis_steps_dir "${_genesis_steps_dir}" ABSOLUTE)
set(GENESIS_STEPS_DIR "${_genesis_steps_dir}" CACHE PATH "Where the step library is built (one folder per compiler)")

function(genesisrecomp_steps_target target)
    # QA builds stop on code without a recompiled function, so they get no steps. Cross builds have no host generator.
    if(NOT GENESIS_STEPS OR CMAKE_CROSSCOMPILING OR GENESIS_EXECUTION_PROFILE STREQUAL "qa-stop" OR
       NOT CMAKE_C_COMPILER_ID MATCHES "GNU|Clang")
        return()
    endif()
    get_target_property(_sources ${target} SOURCES)
    if(NOT _sources MATCHES "m68k_interp[.]c")
        return()
    endif()
    get_filename_component(_engine "${CMAKE_CURRENT_FUNCTION_LIST_DIR}/.." ABSOLUTE)
    string(MD5 _key "${CMAKE_C_COMPILER};${CMAKE_C_COMPILER_VERSION};${CMAKE_SIZEOF_VOID_P};${CMAKE_GENERATOR}")
    string(SUBSTRING "${_key}" 0 8 _key)
    set(_dir "${GENESIS_STEPS_DIR}/${_key}")
    set(_library "${_dir}/lib/${CMAKE_STATIC_LIBRARY_PREFIX}genesis_steps${CMAKE_STATIC_LIBRARY_SUFFIX}")
    if(NOT TARGET genesis_steps_library)
        add_custom_target(genesis_steps_library
            COMMAND "${CMAKE_COMMAND}" "-DSOURCE=${_engine}/runner/steps" "-DDIR=${_dir}" "-DCC=${CMAKE_C_COMPILER}"
                "-DGENERATOR=${CMAKE_GENERATOR}" "-DMAKE=${CMAKE_MAKE_PROGRAM}"
                -P "${_engine}/cmake/build_steps.cmake"
            BYPRODUCTS "${_library}"
            COMMENT "Checking the compiled 68000 and Z80 steps (the first build takes about a minute)" VERBATIM)
    endif()
    add_dependencies(${target} genesis_steps_library)
    target_link_libraries(${target} PRIVATE "${_library}")
    target_compile_definitions(${target} PRIVATE GENESIS_STEPS=1)
endfunction()
