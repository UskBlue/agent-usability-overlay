@echo off
if exist "%~dp0files\overlay-setup.exe" "%~dp0files\overlay-setup.exe" uninstall
if not exist "%~dp0files\overlay-setup.exe" echo Some files are missing. Right-click the zip, choose Extract All, and run Uninstall from the new folder.
pause
