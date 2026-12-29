@echo off
setlocal EnableExtensions EnableDelayedExpansion
rem Incrementally rebuilds the shared runner inside every Genesis port under
rem .local\ports.  Each port's b\ tree compiles the engine's runner\ sources
rem directly from this repo, so this recompiles only what changed - no wipe,
rem no full rebuild, and each port's settings, saves and states are preserved.
rem (Unlike tools\build_ports.py --force, which REPLACES ports and loses their saves.)
rem A cleaned port (only GenesisPort.exe, rom.bin and the player's files in its
rem folder) has no b\ tree: it is recompiled once from its rom.bin, keeping those
rem files (genesis_dragdrop.py restore), and is a normal port from then on.
rem
rem A save state (native_save_N.bin) loads only in the exact program that made it,
rem so a game that has any is held back, and listed, unless "all" is given.
rem Battery saves (rom.srm), settings and cheats are not affected.
rem
rem Usage:  UPDATE_RUNNERS.bat [jobs] [all] [nopause]
rem   jobs    parallel compile jobs per port (default: CPU count, capped at 16)
rem   all     update games with save states too; those states stop loading
rem   nopause do not pause at the end (for running from a terminal/agent)

set "HERE=%~dp0"
set "PORTS=%HERE%.local\ports"
set "JOBS=%NUMBER_OF_PROCESSORS%"
set "NOPAUSE="
set "ALL="

:argloop
if "%~1"=="" goto argsdone
if /i "%~1"=="nopause" (set "NOPAUSE=1") else if /i "%~1"=="all" (set "ALL=1") else (set "JOBS=%~1")
shift
goto argloop
:argsdone

rem Validate/normalize the job count.
echo %JOBS%|findstr /r "^[1-9][0-9]*$" >nul || set "JOBS=%NUMBER_OF_PROCESSORS%"
if %JOBS% GTR 16 set "JOBS=16"

where cmake >nul 2>nul || (echo CMake was not found on PATH.& exit /b 1)
rem Local change (SDL3, 2026-12-24): ports written before the SDL3 runner get their
rem CMakeLists.txt's SDL lines moved to SDL3 first (genesis_dragdrop.py sdl3-port).
set "PY="
where python >nul 2>nul && set "PY=python"
where ninja >nul 2>nul || (echo Ninja was not found on PATH.& exit /b 1)
if not exist "%PORTS%\" (echo No ports folder at %PORTS%.& exit /b 1)

echo Updating runners for ports in %PORTS%
echo   %JOBS% parallel job(s) per port; output is appended to each port's build.log
echo.

set "BUILT=0"
set "FAILEDLIST="
set "FAILURES=0"
set "SKIPPED=0"
set "HELDLIST="

for /d %%D in ("%PORTS%\*") do (
    set "HOLD="
    if not defined ALL if exist "%%~fD\native_save_*.bin" set "HOLD=1"
    if not defined ALL if exist "%%~fD\b\Release\native_save_*.bin" set "HOLD=1"
    if defined HOLD (
        set "HELDLIST=!HELDLIST! %%~nxD"
        echo [held] %%~nxD: has save states that only its present program loads
    ) else if exist "%%~fD\b\CMakeCache.txt" (
        set /a BUILT+=1
        echo [!BUILT!] %%~nxD
        >>"%%~fD\build.log" echo.
        >>"%%~fD\build.log" echo == UPDATE_RUNNERS.bat incremental runner rebuild %DATE% %TIME%
        if defined PY (
            "!PY!" "%HERE%dragdrop\genesis_dragdrop.py" sdl3-port "%%~fD" >>"%%~fD\build.log" 2>&1
        ) else (
            findstr /c:"find_package(SDL2" "%%~fD\CMakeLists.txt" >nul 2>nul && echo     Python not found: this port is still SDL2 and will not build
        )
        cmake --build "%%~fD\b" --config Release --parallel %JOBS% >>"%%~fD\build.log" 2>&1
        if errorlevel 1 (
            set /a FAILURES+=1
            set "FAILEDLIST=!FAILEDLIST! %%~nxD"
            echo     FAILED - see %%~fD\build.log
        ) else (
            echo     ok
        )
    ) else if exist "%%~fD\GenesisPort.exe" (
        set /a BUILT+=1
        echo [!BUILT!] %%~nxD: no build tree, recompiling from its rom.bin
        if not exist "%HERE%.local\build_ports" mkdir "%HERE%.local\build_ports"
        set "GENESIS_BUILD_JOBS=%JOBS%"
        if defined PY "!PY!" "%HERE%dragdrop\genesis_dragdrop.py" restore "%%~fD" >"%HERE%.local\build_ports\%%~nxD.log" 2>&1
        if not exist "%%~fD\b\Release\GenesisPort.exe" (
            set /a FAILURES+=1
            set "FAILEDLIST=!FAILEDLIST! %%~nxD"
            if defined PY (echo     FAILED, the old game is unchanged - see .local\build_ports\%%~nxD.log) else echo     Python was not found on PATH: not updated
        ) else (
            echo     ok
        )
    ) else (
        set /a SKIPPED+=1
        echo [skip] %%~nxD ^(no b\ build tree - not built yet^)
    )
)

echo.
echo Finished: !BUILT! port(s) built, !SKIPPED! skipped, !FAILURES! failed.
if defined FAILEDLIST echo Failed ports:!FAILEDLIST!
if defined HELDLIST echo Held back for their save states ("UPDATE_RUNNERS.bat all" updates them too):!HELDLIST!
if not defined NOPAUSE pause
if defined FAILEDLIST exit /b 1
exit /b 0