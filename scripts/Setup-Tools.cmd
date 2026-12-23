@echo off
powershell.exe -NoProfile -File "%~dp0Setup-Tools.ps1"
if errorlevel 1 echo See docs\Build.md for manual setup.
pause
