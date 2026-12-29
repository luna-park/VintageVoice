@echo off
setlocal
pushd "%~dp0" || exit /b 1
cargo build --quiet --locked --release --features gui --bin retrovox-gui --target-dir target
if errorlevel 1 (
    popd
    pause
    exit /b 1
)
start "" "target\release\retrovox-gui.exe"
popd
