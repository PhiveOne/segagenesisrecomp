@echo off
rem Drop a Genesis / Mega Drive ROM on this file (several at once work too). The game is made in .local\ports.
rem From a terminal, set RECOMP_NOPAUSE=1 first and it does not wait for a key at the end.
rem License: this project's, LICENSE.md (written by PhiveOne, 2026-12-26).
setlocal DisableDelayedExpansion
title Genesis recompiler
set "TOOL=%~dp0genesis_dragdrop.py"
set /a RESULT=0, GAMES=0, FAILURES=0
set "PYTHON=python"
python -c "import sys; sys.exit(sys.version_info < (3, 11))" >nul 2>nul && goto next
set "PYTHON=py -3"
py -3 -c "import sys; sys.exit(sys.version_info < (3, 11))" >nul 2>nul && goto next
echo Python 3.11 or newer is needed: https://www.python.org/downloads/
echo Tick "Add python.exe to PATH" when installing it, then try again.
set "RESULT=1"
goto finish
:next
if "%~1"=="" goto report
set /a GAMES+=1
echo [%GAMES%] "%~nx1"
%PYTHON% "%TOOL%" recompile "%~f1"
if not errorlevel 1 goto made
set /a FAILURES+=1, RESULT=1
echo NOT DONE: "%~nx1"
:made
echo(
shift
goto next
:report
if not %GAMES%==0 goto count
echo Drop a Genesis / Mega Drive ROM on this file, or several at once.
set "RESULT=2"
goto finish
:count
echo Games dropped: %GAMES%. Not done: %FAILURES%.
:finish
if not defined RECOMP_NOPAUSE pause
exit /b %RESULT%
