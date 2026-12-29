"""Check a trusted local VintageVoice Windows x64 package on an interactive desktop."""
import argparse
import hashlib
import json
import os
from pathlib import Path
import shutil
import subprocess
import tempfile
import wave
import zipfile

ROOT = Path(__file__).resolve().parents[1]
VERSION = next(line.split('"')[1] for line in (ROOT / "Cargo.toml").read_text().splitlines()
               if line.startswith("version = "))
GUI = "VintageVoice.exe"
CLI = "VintageVoice-CLI.exe"


def require(condition, message):
    if not condition:
        raise ValueError(message)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def unpack(archive, work):
    checksum = Path(str(archive) + ".sha256").read_text("ascii").split()
    sha = digest(archive.read_bytes())
    require(checksum == [sha, archive.name], "ZIP checksum or filename mismatch")
    folder = f"VintageVoice-{VERSION}-windows-x64-portable"
    expected = {folder + "/" + name for name in (GUI, CLI, "README.txt")}
    with zipfile.ZipFile(archive) as z:
        require(sorted(z.namelist()) == sorted(expected), "Unexpected ZIP contents")
        for entry in z.infolist():
            data = z.read(entry)
            require(data, f"Empty ZIP member {entry.filename}")
            if entry.filename.endswith(".exe"):
                pe = int.from_bytes(data[60:64], "little")
                require(data[pe:pe+6] == b"PE\0\0\x64\x86", "Expected x64 EXE")
                for path in (ROOT, Path.home()):
                    for encoding in ("utf-8", "utf-16le"):
                        require(str(path).encode(encoding).lower() not in data.lower(),
                                f"Local path in {entry.filename}")
        z.extractall(work)
    print("SHA-256", sha)
    return work / folder


def run_copy(folder, work, stage, reference, snapshots):
    cwd = work / (stage + "-cwd")
    profile = work / (stage + "-profile")
    cwd.mkdir()
    profile.mkdir()
    system = ("SystemRoot", "SystemDrive", "WINDIR", "TEMP", "TMP", "COMSPEC",
              "ProgramData", "ProgramFiles", "ProgramFiles(x86)", "CommonProgramFiles",
              "ProgramW6432", "OS", "PROCESSOR_ARCHITECTURE")
    env = {k: os.environ[k] for k in system if k in os.environ}
    env.update(PATH="", USERPROFILE=str(profile), APPDATA=str(profile), LOCALAPPDATA=str(profile))
    wav = work / (stage + ".wav")
    classic = next(v for v in reference["voices"] if v["name"] == "Classic Toy")
    subprocess.run([folder / CLI, wav, reference["text"], "--pitch", str(classic["pitch"]),
                    "--mouth", str(classic["mouth"]), "--throat", str(classic["throat"])],
                   env=env, cwd=cwd, check=True, timeout=30, stdout=subprocess.PIPE)
    with wave.open(str(wav)) as reader:
        require(reader.getparams()[:4] == (1, 2, 24000, 91056), "Wrong WAV format")
        require(digest(reader.readframes(reader.getnframes())) == classic["sha256"],
                "Classic Toy PCM mismatch")
    image = work / (stage + ".png")
    app = subprocess.Popen([folder / GUI], cwd=cwd, env=env)
    try:
        capture = subprocess.run(["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass",
                        "-File", Path(__file__).with_name("capture_portable.ps1"),
                        str(app.pid), image, VERSION], check=True, timeout=30,
                       stdout=subprocess.PIPE, creationflags=subprocess.CREATE_NO_WINDOW)
        print(stage, capture.stdout.decode(errors="replace").strip().replace("\r", "").replace("\n", " "))
        require(app.wait(timeout=8) == 0, "GUI failed")
    finally:
        if app.poll() is None:
            app.kill()
            app.wait()
    require(not list(cwd.iterdir()), "Unexpected files in launch directory")
    for name in ("presets.json", "settings.json"):
        require(not list(profile.rglob(name)), f"Unexpected {name} in profile")
    require(image.stat().st_size > 5000, "Empty window capture")
    if snapshots:
        shutil.copyfile(image, snapshots / image.name)
    return digest(image.read_bytes())


def check(archive, snapshots=None):
    if snapshots:
        snapshots.mkdir(parents=True, exist_ok=False)
    ref = json.loads((ROOT / "tests/voices.json").read_text("utf-8"))
    with tempfile.TemporaryDirectory(prefix="Проверка VintageVoice ") as tmp:
        work = Path(tmp)
        folder = unpack(archive, work)
        initial = run_copy(folder, work, "initial", ref, snapshots)
        voice = dict(pitch=90, mouth=0.91, throat=0.88, speed=1.0, sing=False)
        settings = dict(voice=voice, selected="Проверка")
        files = {"settings.json": settings, "presets.json": [dict(name="Проверка", voice=voice)]}
        for name, value in files.items():
            (folder / name).write_text(json.dumps(value, ensure_ascii=False), encoding="utf-8")
        configured = run_copy(folder, work, "configured", ref, snapshots)
        require(configured != initial, "Settings did not change the window")
        moved = work / "Новая папка"
        shutil.copytree(folder, moved)
        # No access to the original location should be needed.
        require(folder.resolve().parent == work.resolve(), "Unexpected source")
        folder.rename(work / "Original")
        restored = run_copy(moved, work, "restored", ref, snapshots)
        for directory in (work / "Original", moved):
            for name, value in files.items():
                require(json.loads((directory / name).read_text("utf-8")) == value,
                        f"Unexpected changes in {name}")
        require(restored == configured, "Window differs after transfer")
        print("OK: archive, CLI PCM, GUI, settings and presets")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("archive", type=Path)
    parser.add_argument("--snapshots", type=Path, help="New folder for QA images")
    args = parser.parse_args()
    try:
        check(args.archive.resolve(strict=True), args.snapshots)
    except (OSError, ValueError, zipfile.BadZipFile, subprocess.SubprocessError) as error:
        parser.exit(1, f"FAILED: {error}\n")
