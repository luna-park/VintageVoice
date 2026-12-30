param([string]$OutputDirectory = 'dist')
$ErrorActionPreference = 'Stop'
Push-Location -LiteralPath $PSScriptRoot
$previousFlags = $env:CARGO_ENCODED_RUSTFLAGS
try {
    $metadata = cargo metadata --format-version 1 --no-deps --locked | ConvertFrom-Json
    if ($LASTEXITCODE -ne 0) { throw 'Cannot read Cargo metadata' }
    $version = ($metadata.packages | Where-Object name -eq 'vintagevoice').version
    if (!$version -or ($metadata.packages | Where-Object version -ne $version)) { throw 'Workspace versions differ' }
    $name = "VintageVoice-$version-windows-x64-portable"
    $flags = @('-Ctarget-feature=+crt-static', "--remap-path-prefix=$HOME=profile", "--remap-path-prefix=$PSScriptRoot=vintagevoice")
    if ($env:CARGO_HOME) { $flags += "--remap-path-prefix=$env:CARGO_HOME=cargo" }
    $env:CARGO_ENCODED_RUSTFLAGS = $flags -join [char]31
    cargo build --locked --release --features gui --bins --target x86_64-pc-windows-msvc --target-dir target/portable
    if ($LASTEXITCODE -ne 0) { throw 'Build failed' }

    $bin = 'target/portable/x86_64-pc-windows-msvc/release'
    $stage = Join-Path 'target/portable/packages' ([guid]::NewGuid().ToString('N'))
    $folder = Join-Path $stage $name
    New-Item -ItemType Directory -Path $folder | Out-Null
    Copy-Item -LiteralPath "$bin/vintagevoice-gui.exe" -Destination "$folder/VintageVoice.exe"
    Copy-Item -LiteralPath "$bin/vintagevoice.exe" -Destination "$folder/VintageVoice-CLI.exe"
    Copy-Item -LiteralPath 'docs/portable.txt' -Destination "$folder/README.txt"
    Add-Content -Encoding utf8 -LiteralPath "$folder/README.txt" -Value (Get-Content -Raw -Encoding utf8 -LiteralPath 'LICENSE')
    $notice = Get-Content -Raw -Encoding utf8 -LiteralPath 'engine/vendor/cmudict/LICENSE'
    Add-Content -Encoding utf8 -LiteralPath "$folder/README.txt" -Value ("`r`nCMUdict`r`n" + $notice)
    foreach ($file in 'NOTICE.txt','LICENSE') {
        $text = Get-Content -Raw -Encoding utf8 -LiteralPath "engine/data/stress/$file"
        Add-Content -Encoding utf8 -LiteralPath "$folder/README.txt" -Value $text
    }
    $archive = Join-Path $stage "$name.zip"
    Compress-Archive -LiteralPath $folder -DestinationPath $archive
    $hash = (Get-FileHash -LiteralPath $archive -Algorithm SHA256).Hash.ToLowerInvariant()
    New-Item -ItemType Directory -Force -Path $OutputDirectory | Out-Null
    $dest = (Join-Path $OutputDirectory "$name.zip")
    if (Test-Path -LiteralPath $dest) {
        $dest = (Join-Path $OutputDirectory "$name-$($hash.Substring(0,12)).zip")
    }
    Copy-Item -LiteralPath $archive -Destination $dest
    "$hash  $(Split-Path -Leaf $dest)" | Set-Content -Encoding ascii -LiteralPath "$dest.sha256"
    Write-Output "$dest  $hash"
} finally {
    $env:CARGO_ENCODED_RUSTFLAGS = $previousFlags
    Pop-Location
}
