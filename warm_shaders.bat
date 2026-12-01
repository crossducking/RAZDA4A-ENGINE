@echo off
setlocal
set "ROOT=%~dp0"
if "%ROOT:~-1%"=="\" set "ROOT=%ROOT:~0,-1%"
call "%ROOT%\config.bat"
if not exist "%GAME_EXE%" (
    echo [ERROR] Edit config.bat first! Not found: "%GAME_EXE%"
    pause
    exit /b 1
)
echo ============================================================================
echo  Pre-warming used pipelines - RAZDA4A XEN (6 workers, Balanced + Wave 14.1)
echo  Make sure RAZDA4A_XEN.exe is NOT running!
echo ============================================================================
set "VICTORY_GAME_DIR=%GAME_DIR%"
set "VICTORY_CACHE_DIR=%ROOT%\cache"
set "VICTORY_DATA_DIR=%ROOT%\data"
set "VICTORY_SCALAR_SPLITS=0"
set "VICTORY_WATER_TILE_SLOTS=1"
set "VICTORY_SKIP_PIPELINES=240cb516c1af0bc3"
set "VICTORY_LIBRARY=1"
echo [1/2] Warming Balanced profile (VICTORY_PORT_CBV=0)...
set "VICTORY_PORT_CBV=0"
"%ROOT%\RAZDA4A_XEN.exe" warm --used --jobs 6
echo.
echo [2/2] Warming Wave 14.1 Ultra profile (VICTORY_PORT_CBV=1)...
set "VICTORY_PORT_CBV=1"
"%ROOT%\RAZDA4A_XEN.exe" warm --used --jobs 6
pause
