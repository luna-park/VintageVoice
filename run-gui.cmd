@echo off
setlocal
pushd "%~dp0" || exit /b 1
cargo build --quiet --locked --release --features gui --bin vintagevoice-gui --target-dir target
if errorlevel 1 (
    popd
    pause
    exit /b 1
)
start "" "target\release\vintagevoice-gui.exe"
popd
