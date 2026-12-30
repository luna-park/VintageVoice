@echo off
setlocal DisableDelayedExpansion
set "exe=%~dp0target\release\vintagevoice.exe"
pushd "%~dp0" || exit /b 1
cargo build --quiet --locked --release --target-dir target
if errorlevel 1 goto failed
if "%~1"=="" goto interactive
popd
"%exe%" %*
exit /b %errorlevel%

:interactive
for /f "tokens=2 delims=:" %%C in ('chcp') do set "oldcp=%%C"
chcp 65001 >nul
echo VintageVoice - введите текст, английские слова или числа. Пустая строка завершает работу.
powershell.exe -NoProfile -Command "$ErrorActionPreference='Stop'; $voice=@(); if ($env:VINTAGEVOICE_LOW -eq '1') { $voice=@('--pitch','90','--mouth','0.91','--throat','0.88'); Write-Host 'Низкий голос, 90 Гц' }; while ($true) { [Console]::Write('Текст: '); $line=[Console]::ReadLine(); if ([string]::IsNullOrWhiteSpace($line)) { break }; $file=Join-Path $PWD ('vintagevoice-'+(Get-Date -Format 'yyyyMMdd-HHmmss-fff')+'.wav'); & $env:exe $file $line @voice; if ($LASTEXITCODE -eq 0) { try { $player=New-Object System.Media.SoundPlayer $file; $player.PlaySync() } catch { Write-Warning $_ } finally { if ($player) { $player.Dispose() } } } }"
set "result=%errorlevel%"
chcp %oldcp% >nul
popd
exit /b %result%

:failed
popd
if "%~1"=="" pause
exit /b 1
