# cmake -DSOURCE=<engine>/runner/steps -DDIR=<folder> -DCC=<compiler> -DGENERATOR=<cmake generator> -DMAKE=<its program>
#       -P build_steps.cmake
# Builds the step library in DIR, or finds it up to date. Several ports may ask at once: one builds, the others wait.
file(MAKE_DIRECTORY "${DIR}")
file(LOCK "${DIR}" DIRECTORY GUARD PROCESS TIMEOUT 1800)
if(NOT EXISTS "${DIR}/CMakeCache.txt" OR NOT EXISTS "${DIR}/configured")
    execute_process(COMMAND "${CMAKE_COMMAND}" -S "${SOURCE}" -B "${DIR}" -G "${GENERATOR}" "-DCMAKE_MAKE_PROGRAM=${MAKE}"
        "-DCMAKE_C_COMPILER=${CC}" -DCMAKE_BUILD_TYPE=Release RESULT_VARIABLE r OUTPUT_VARIABLE o ERROR_VARIABLE o)
    if(r)
        message(FATAL_ERROR "The step library could not be configured:\n${o}")
    endif()
    file(WRITE "${DIR}/configured" "")
endif()
cmake_host_system_information(RESULT jobs QUERY NUMBER_OF_LOGICAL_CORES)
if(jobs GREATER 16)
    set(jobs 16)
endif()
execute_process(COMMAND "${CMAKE_COMMAND}" --build "${DIR}" --target genesis_steps --parallel ${jobs}
    RESULT_VARIABLE r OUTPUT_VARIABLE o ERROR_VARIABLE o)
if(r)
    message(FATAL_ERROR "The step library could not be built:\n${o}")
endif()
