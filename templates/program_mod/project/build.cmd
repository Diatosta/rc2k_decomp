@echo off
rem Builds the program and puts it into the mod, in three steps:
rem
rem   1. cargo build --release
rem        makes target\wasm32-unknown-unknown\release\{{program}}.wasm
rem   2. copies that file to <the game's mods folder>\{{id}}\programs\{{program}}.wasm
rem   3. runs the game with --check-mod {{id}}, which says whether the game takes the mod
rem
rem Where the game's mods folder is: the one line of rc2k_mods_folder.txt, beside this script. The
rem game wrote it when it made the mod. It is this machine's own, so git does not keep it. If the
rem variable RC2K_MOD_DIR is set, it is used instead.
rem
rem Anything written after the script's name is passed on to cargo: build.cmd --offline
setlocal
rem Paths in rc2k_mods_folder.txt are written as UTF-8.
chcp 65001 >nul
cd /d "%~dp0"

set "MODS=%RC2K_MOD_DIR%"
if defined MODS goto have_mods
if exist "rc2k_mods_folder.txt" set /p MODS=<"rc2k_mods_folder.txt"
if defined MODS goto have_mods
echo build.cmd: the game's mods folder is not known. 1>&2
echo Write its path as the one line of rc2k_mods_folder.txt, beside this script, 1>&2
echo or set RC2K_MOD_DIR to it. 1>&2
exit /b 1

:have_mods
if exist "%MODS%\{{id}}\mod.toml" goto build
echo build.cmd: there is no mod {{id}} in "%MODS%" 1>&2
echo If the game was moved, write its mods folder's new path as the one line of 1>&2
echo rc2k_mods_folder.txt, or set RC2K_MOD_DIR to it. 1>&2
exit /b 1

:build
rem Step 1: build.
cargo build --release %*
if errorlevel 1 exit /b 1

rem Step 2: copy the program into the mod.
set "TARGET_DIR=%CARGO_TARGET_DIR%"
if not defined TARGET_DIR set "TARGET_DIR=target"
if not exist "%MODS%\{{id}}\programs" mkdir "%MODS%\{{id}}\programs"
copy /y "%TARGET_DIR%\wasm32-unknown-unknown\release\{{program}}.wasm" "%MODS%\{{id}}\programs\{{program}}.wasm" >nul
if errorlevel 1 exit /b 1
echo build.cmd: copied the program to "%MODS%\{{id}}\programs\{{program}}.wasm"

rem Step 3: the game checks the mod. The game's program is beside its mods folder.
for %%G in ("%MODS%\..") do set "GAME_DIR=%%~fG"
if exist "%GAME_DIR%\rc2k.exe" goto check
echo build.cmd: the game's program was not found in "%GAME_DIR%", so the mod was not checked.
echo Start the game and look at options, mods.
exit /b 0

:check
cd /d "%GAME_DIR%"
"%GAME_DIR%\rc2k.exe" --check-mod {{id}}
exit /b %errorlevel%
