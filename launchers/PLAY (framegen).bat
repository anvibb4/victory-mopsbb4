@echo off
rem Set GAME_DIR to the folder of your own dump (the one with game_scarlett_master.exe),
rem here or in the environment. By default: the folder above this repository.
if not defined GAME_DIR set "GAME_DIR=%~dp0..\.."
if not exist "%GAME_DIR%\game_scarlett_master.exe" (
  echo game_scarlett_master.exe not found in "%GAME_DIR%". Set GAME_DIR in this file.
  pause
  exit /b 1
)
rem DLSS upscaling and FSR 3 frame generation through OptiScaler (put OptiScaler, NVIDIA's DLSS and AMD's
rem amd_fidelityfx_dx12.dll into cool_fox\target\release\opti beside a copy of victory.exe). Insert: OptiScaler menu.
rem Presses Enter through the start screens for 4 minutes.
taskkill /im victory.exe /f >nul 2>&1
cd /d "%~dp0..\cool_fox"
for /f "tokens=1 delims==" %%v in ('set VICTORY_ 2^>nul') do set %%v=
set VICTORY_OVERLAY=0
set VICTORY_DISCORD=0
set VICTORY_CARD_BUFFERS_MB=1024
rem Windows go to video memory (was 256): shared GPU memory (half of RAM, 8 GB) ran out in 7-30 min
set VICTORY_CARD_WINDOWS_MB=1024
rem MIP_DROP=0: with 1 the faces' detailed level is dropped and skin renders black in the open world
set VICTORY_TEXTURE_MIP_DROP=0
set VICTORY_LEVELS_ON_DEMAND=0
set VICTORY_CARD_BUFFERS_MIN_KB=64
set VICTORY_RAW_VIEWS=0
set VICTORY_GROUP_SYNC=2
set VICTORY_PIPELINE_BOOK=1
set VICTORY_STAGING_KEPT=4
set VICTORY_AMBIENT=0.8
set VICTORY_AMBIENT_AIR=1.5
set VICTORY_TEXTURE_NO_WAIT=1
set VICTORY_RELAY=2
set VICTORY_RELAY_COPY=1
set VICTORY_WIDE_BACK=1
set VICTORY_CARD_REHASH_RUNS=1
set VICTORY_JOIN_COPIES=1
set VICTORY_INDIRECT_WINDOW=1
set VICTORY_INDIRECT_BATCH=2
set VICTORY_CARD_STEPS=2
set VICTORY_MAP_THREADS=1
set VICTORY_CARD_AWAKE=0
set VICTORY_COPY_BESIDE=1
set VICTORY_STORE_BESIDE=1
set VICTORY_FILL_TITLE=1
set VICTORY_TEXTURE_HASH_EVERY=24
set VICTORY_CARD_STEPS_MOST=65536
set VICTORY_GPU_BACK_MAX_KB=4096
set VICTORY_SHOW_AFTER=1
set VICTORY_UPLOAD_AHEAD=1
rem THIN=0: list calls translated on the title's thread (smoother here; THIN=1 is flagged for broken skin on NVIDIA)
rem THIN=1 + 6 threads (28.11): -7% frame time on the balcony, faces fine (they were broken by samplers, not THIN)
set VICTORY_THIN=1
set VICTORY_THIN_THREADS=6
set VICTORY_JOIN_PARTS=8
set VICTORY_LOG=info
rem 1 MiB memory windows instead of 4 MiB (4 MiB windows filled shared GPU memory in ~30 min of driving: broken sky, 5 fps)
rem WINDOW_KB: 4096 was tried 28.11 (less shared memory on the balcony, none in the city: bigger
rem windows cover more unused memory); 1024 kept.
set VICTORY_WINDOW_KB=1024
set VICTORY_WINDOW_TAILS=1
rem WINDOW_CELLS=1 (28.11): windows of one 4 MiB cell share one heap - city drive without out-of-memory
set VICTORY_WINDOW_CELLS=1
rem WINDOW_IDLE_MS=2500 (VIctory-LITE): unused windows let go after 2.5 s (2 s at 70% shared memory)
set VICTORY_WINDOW_IDLE_MS=2500
rem The write guard misses the title's writes to skin textures: black grainy faces. Off = every check hashes again (some CPU)
rem TEXTURE_GUARD back on (28.11): with it off every texture was re-read each frame (271 MB/frame); faces were broken by samplers, not the guard. -10% frame time.
set VICTORY_TEXTURE_GUARD=1
rem SAMPLERS_MADE=1: pipelines with static samplers are made every run, not loaded from the library
rem (a loaded one read another run's samplers: black faces, empty phone screen). First ~2 min in the world are slow/white.
set VICTORY_SAMPLERS_MADE=1
rem PIPELINE_SAMPLER_TABLE=1 (Kemerd): those samplers go into a table of ours, so the pipelines stay in the library
rem again (no slow start, no fps loss). SAMPLER_TAIL: slots for the tables (256 was too few).
set VICTORY_PIPELINE_SAMPLER_TABLE=1
set VICTORY_SAMPLER_TAIL=1024
rem WAVE64_PAIRED=1: exact translation of the 64-lane compute programs (VIctoryUnified)
set VICTORY_WAVE64_PAIRED=1
rem Output 1920x1080 (not the monitor's 4K): DLSS and frame generation at 4K ran out of shared GPU memory downtown
set VICTORY_DISPLAY_MODE=1920x1080
set VICTORY_FSR_DLL=%~dp0..\cool_fox\target\release\opti\amd_fidelityfx_dx12.dll
set VICTORY_WAVE_LOCAL=idiom
rem Water: these 11 shaders get the approximate translation (no CS_DisturbersContribution: it turns water into foam)
set VICTORY_WAVE_LOOSE=0a5d4f9047b3dce4,acf14a70f37fb012,f0aa2b1e79275592,f79824724d8e2daf,3c196d81eca7ff15,136986812880cead,ce2378e5e8711aad,8dd8d739047fe557,71883e40620a567a,d3e5b737ea7cc150,e4a9f58e3acfcf7b
set VICTORY_KEYS=20:Enter,30:Enter,40:Enter,50:Enter,60:Enter,70:Enter,80:Enter,90:Enter,100:Enter,110:Enter,120:Enter,130:Enter,140:Enter,150:Enter,160:Enter,170:Enter,180:Enter,190:Enter,200:Enter,210:Enter,220:Enter,230:Enter,240:Enter
set GAME_EXE=%GAME_DIR%\game_scarlett_master.exe
set RUN_LOG=%~dp0victory_run.err
powershell -NoProfile -Command "$p = Start-Process -FilePath 'target\release\opti\victory.exe' -ArgumentList 'run',('\"' + $env:GAME_EXE + '\"'),'--execute','--console','series-s' -RedirectStandardError $env:RUN_LOG -PassThru; $p.WaitForExit()"
