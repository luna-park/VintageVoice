param(
    [ValidateSet('x86','x64')][string[]]$Architecture = @('x86','x64'),
    [switch]$NoStress,
    [string]$OutputDirectory = 'dist'
)
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
$oldFlags = $env:CARGO_ENCODED_RUSTFLAGS
try {
    $metadata = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    if ($LASTEXITCODE) { throw 'Cannot read workspace metadata' }
    $version = ($metadata.packages | Where-Object name -eq 'vintagevoice').version
    if (!$version -or ($metadata.packages | Where-Object version -ne $version)) { throw 'Workspace versions differ' }
    $flags = @('-Ctarget-feature=+crt-static',"--remap-path-prefix=$HOME=profile","--remap-path-prefix=$PSScriptRoot=vintagevoice")
    if ($env:CARGO_HOME) { $flags += "--remap-path-prefix=$env:CARGO_HOME=cargo" }
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    $extra = @()
    $suffix = ''
    if ($NoStress) { $extra += '--no-default-features'; $suffix = '-lite' }
    foreach ($arch in $Architecture) {
        $target = if ($arch -eq 'x86') { 'i686-pc-windows-msvc' } else { 'x86_64-pc-windows-msvc' }
        cargo build --locked --release --target $target --target-dir target/portable -p vintagevoice-ffi @extra
        if ($LASTEXITCODE) { throw "Engine build failed for $arch" }
        $bin = "target/portable/$target/release"
        $name = "VintageVoice-Engine-$version-windows-$arch$suffix"
        $stage = Join-Path 'target/portable/packages' ([guid]::NewGuid().ToString('N'))
        $root = Join-Path $stage $name
        $plugin = Join-Path $root 'VintageVoice'
        New-Item -ItemType Directory -Path $plugin | Out-Null
        Copy-Item -LiteralPath "$bin/vintagevoice_engine.dll" -Destination $plugin
        Copy-Item -LiteralPath "$bin/vintagevoice_engine.dll.lib",'ffi/vintagevoice_engine.h','ffi/example.c','ffi/example.py','ffi/README.md' -Destination $root
        Copy-Item -LiteralPath 'LICENSE' -Destination "$plugin/VintageVoice-LICENSE.txt"
        Copy-Item -LiteralPath 'engine/vendor/cmudict/LICENSE' -Destination "$plugin/CMUdict-LICENSE.txt"
        if (!$NoStress) {
            Copy-Item -LiteralPath 'engine/data/stress/LICENSE' -Destination "$plugin/Stress-LICENSE.txt"
            Copy-Item -LiteralPath 'engine/data/stress/NOTICE.txt' -Destination "$plugin/Stress-NOTICE.txt"
        }
        $zip = "$stage/$name.zip"
        Compress-Archive -LiteralPath $root -DestinationPath $zip
        $hash = (Get-FileHash -LiteralPath $zip).Hash.ToLowerInvariant()
        New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null
        $dest = (Join-Path $OutputDirectory "$name.zip")
        if (Test-Path -LiteralPath $dest) { $dest = (Join-Path $OutputDirectory "$name-$($hash.Substring(0,12)).zip") }
        Copy-Item -LiteralPath $zip -Destination $dest
        "$hash  $(Split-Path -Leaf $dest)" | Set-Content -Encoding ascii -LiteralPath "$dest.sha256"
        Write-Output "$dest  $hash"
    }
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $oldFlags
    Pop-Location
}
