"""Verify four trusted release SDKs on Windows with both MSVC toolchains."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import struct
import subprocess
import tempfile
import zipfile

from check_portable import ROOT, VERSION, require

ARCH = {"x64": 0x8664, "x86": 0x14C}
FEATURES = ("", "-lite")
DLL = "VintageVoice/vintagevoice_engine.dll"
REFERENCE = json.loads((ROOT / "tests/voices.json").read_text("utf-8"))


def name(arch, suffix):
    return f"VintageVoice-Engine-{VERSION}-windows-{arch}{suffix}"


def sdk_files(suffix):
    licenses = {"VintageVoice-LICENSE.txt": "LICENSE",
                "CMUdict-LICENSE.txt": "engine/vendor/cmudict/LICENSE"}
    if not suffix:
        licenses.update({"Stress-NOTICE.txt": "engine/data/stress/NOTICE.txt",
                         "Stress-LICENSE.txt": "engine/data/stress/LICENSE"})
    return {"VintageVoice/" + k: v for k, v in licenses.items()}


def checked_zip(folder, arch, suffix, out):
    base = name(arch, suffix)
    archive = folder / (base + ".zip")
    declared = (folder / (archive.name + ".sha256")).read_text("ascii").split()
    require(declared == [hashlib.sha256(archive.read_bytes()).hexdigest(), archive.name],
            f"Wrong checksum for {base}")
    licenses = sdk_files(suffix)
    files = [DLL, "vintagevoice_engine.dll.lib", "vintagevoice_engine.h", "example.c",
             "example.py", "README.md", *licenses]
    with zipfile.ZipFile(archive) as z:
        require(sorted(z.namelist()) == sorted(base + "/" + f for f in files),
                f"Incomplete or unexpected SDK contents: {base}")
        for f in files:
            data = z.read(base + "/" + f)
            require(data, f"Empty {f}")
            if f == DLL:
                offset = int.from_bytes(data[60:64], "little")
                require(data[:2] == b"MZ" and data[offset:offset+6] ==
                        b"PE\0\0" + ARCH[arch].to_bytes(2, "little"), f"Wrong PE: {base}")
            elif f in licenses or f == "vintagevoice_engine.h":
                source = ROOT / (licenses.get(f) or "ffi/vintagevoice_engine.h")
                require(data.decode("utf-8-sig").replace("\r\n", "\n") ==
                        source.read_text("utf-8-sig"), f"Changed {f}")
        z.extractall(out)
    return out / base


def compile_probe(sdk, arch):
    vswhere = Path(os.environ["ProgramFiles(x86)"]) / "Microsoft Visual Studio/Installer/vswhere.exe"
    vs = subprocess.check_output([vswhere, "-latest", "-products", "*", "-requires",
                                 "Microsoft.VisualStudio.Component.VC.Tools.x86.x64",
                                 "-property", "installationPath", "-utf8"]).decode().strip()
    require(vs, "MSVC x86 and x64 tools required")
    vcvars = Path(vs) / "VC/Auxiliary/Build/vcvarsall.bat"
    (sdk / "probe.c").write_bytes((ROOT / "scripts/sdk_probe.c").read_bytes())
    # Only the fixed architecture selector enters cmd. No caller-supplied paths.
    script = (f'@call "%VV_VCVARS%" {arch} >nul || exit /b 1\n'
              'cl /nologo /W4 /WX /utf-8 /MT probe.c vintagevoice_engine.dll.lib '
              '/Fe:VintageVoice\\probe.exe\n')
    (sdk / "probe.cmd").write_text(script, encoding="ascii")
    subprocess.run(["cmd.exe", "/d", "/c", "probe.cmd"], cwd=sdk, check=True,
                   timeout=120, env=dict(os.environ, VV_VCVARS=str(vcvars.resolve(strict=True))))


def render(sdk, arch, suffix):
    compile_probe(sdk, arch)
    folder = sdk / "VintageVoice"
    names = subprocess.check_output([folder / "probe.exe", VERSION], cwd=folder, timeout=60,
                                    input=REFERENCE["text"].encode(), env=dict(os.environ, PATH=""))
    require(names.decode().splitlines() == [v["name"] for v in REFERENCE["voices"]],
            f"Unexpected presets in {sdk.name}")
    equal = (folder / "auto.pcm").read_bytes() == (folder / "explicit.pcm").read_bytes()
    require(equal == (not suffix), f"Incorrect stress feature: {sdk.name}")
    return [(folder / f"{i}.pcm").read_bytes() for i in range(7)]


def compare(x64, x86):
    require(len(x64) == len(x86) == len(REFERENCE["voices"]) == 7, "Need all voices")
    for voice, a, b in zip(REFERENCE["voices"], x64, x86):
        label = voice["name"]
        require(hashlib.sha256(a).hexdigest() == voice["sha256"], f"x64 mismatch: {label}")
        require(len(a) == len(b) == 91056 * 2, f"Length mismatch: {label}")
        deltas = [abs(x-y) for (x,), (y,) in zip(struct.iter_unpack("<h", a),
                                                 struct.iter_unpack("<h", b)) if x != y]
        require(max(deltas, default=0) <= 1 and len(deltas) <= 9,
                f"x86 mismatch: {label}, {len(deltas)} samples, max {max(deltas, default=0)}")
        print(f"{label}: {len(deltas)} differences, max {max(deltas, default=0)}")


def check(folder):
    with tempfile.TemporaryDirectory(prefix="vv-sdk-") as tmp:
        dirs = {(arch, suffix): checked_zip(folder, arch, suffix, Path(tmp))
                for arch in ARCH for suffix in FEATURES}
        for suffix in FEATURES:
            print("Lite" if suffix else "Full")
            pcm = {arch: render(dirs[arch, suffix], arch, suffix) for arch in ARCH}
            compare(pcm["x64"], pcm["x86"])


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("folder", type=Path)
    try:
        check(parser.parse_args().folder.resolve(strict=True))
    except (OSError, ValueError, zipfile.BadZipFile, subprocess.SubprocessError) as error:
        parser.exit(1, f"FAILED: {error}\n")
