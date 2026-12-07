@echo off
setlocal
powershell.exe -NoLogo -NoProfile -ExecutionPolicy Bypass -File "%~dp0Start-P01.ps1"
if errorlevel 1 (
    echo P01 could not start. See README.md or download the release ZIP.
    pause
    exit /b 1
)
