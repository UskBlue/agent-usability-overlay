@echo off
if exist "%~dp0files\uninstall.ps1" powershell -NoProfile -ExecutionPolicy Bypass -File "%~dp0files\uninstall.ps1"
if not exist "%~dp0files\uninstall.ps1" echo Some files are missing. Right-click the zip, choose Extract All, and run Uninstall from the new folder.
pause
