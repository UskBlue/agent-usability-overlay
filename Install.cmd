@echo off
if exist "%~dp0files\setup.ps1" powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0files\setup.ps1" install %*
if not exist "%~dp0files\setup.ps1" echo Some files are missing. Right-click the zip, choose Extract All, and run Install from the new folder.
pause
