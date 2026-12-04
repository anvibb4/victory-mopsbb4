@echo off
rem Darner, mops build: Series S, DLSS Quality, AMD FSR 3 frame generation, with this build's
rem tuning for 16 GB RAM PCs (see README.md). Build first: cargo build --release -p darner
rem GAME_EXE: path of game_scarlett_master.exe (default: the folder above this repository).
if not defined GAME_EXE set "GAME_EXE=%~dp0..\game_scarlett_master.exe"
if not defined DARNER_HOME set "DARNER_HOME=%~dp0..\darner-home"
taskkill /im darner.exe /f >nul 2>&1
cd /d "%~dp0"
powershell -NoProfile -ExecutionPolicy Bypass -Command "& '.\scripts\play-nvidia.ps1' -Exe '%GAME_EXE%' -SeriesS -Dlss quality -FrameGen -FgType fsr -NoPreloadWindow -More @{DARNER_UPDATE_CHECK='0';DARNER_DISPLAY_MODE='1920x1080';DARNER_QUIET_PARK='1';DARNER_PRELUDES_KEPT='256';DARNER_SUBMIT_SPLIT='2'}"
