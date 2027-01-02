@echo off
rem Builds NativeMD.exe into this folder. "toolkit" as an argument first makes assets\toolkit.zip again from
rem segagenesisrecomp, the folder above (after a change to its runner or recompiler; needs Python, CMake, Ninja and MinGW-w64 GCC).
setlocal
cd /d "%~dp0"
if /i "%~1"=="toolkit" goto toolkit
if exist assets\toolkit.zip goto build
:toolkit
python tools\make_toolkit.py || exit /b 1
:build
cargo build --release || exit /b 1
copy /y target\release\NativeMD.exe NativeMD.exe >nul || (echo NativeMD.exe is in use: close it first. & exit /b 1)
echo Built %~dp0NativeMD.exe
