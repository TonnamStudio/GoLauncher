@echo off
title GoLauncher 1.0.1
if exist "%~dp0src-tauri\target\release\go-launcher.exe" (
    start "" "%~dp0src-tauri\target\release\go-launcher.exe"
) else (
    echo Starting GoLauncher 1.0.1 in Dev Mode...
    set "PATH=%USERPROFILE%\.cargo\bin;%PATH%"
    call npm.cmd run tauri dev
)
