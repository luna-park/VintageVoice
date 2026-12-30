"""Build a fresh local release set or recheck one from this trusted checkout."""
import argparse
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tarfile
import tempfile
import zipfile

import check_portable
import check_sdk
from check_portable import ROOT, VERSION, require

APP = f"VintageVoice-{VERSION}-windows-x64-portable.zip"
CRATE = f"vintagevoice-engine-{VERSION}.crate"
FILES = [APP, CRATE] + [check_sdk.name(a, s) + ".zip"
                       for a in check_sdk.ARCH for s in check_sdk.FEATURES]


def sha(file):
    return hashlib.sha256(file.read_bytes()).hexdigest()


def revision():
    def git(*args):
        return subprocess.check_output(["git", *args], cwd=ROOT, text=True).strip()
    require(not git("status", "--porcelain", "--untracked-files=all"),
            "Build from a clean checkout")
    return git("rev-parse", "HEAD")


def inventory(folder):
    expected = set(FILES) | {f + ".sha256" for f in FILES}
    require({p.name for p in folder.iterdir()} - {"manifest.json"} == expected,
            "Incomplete or unexpected release set")
    result = {}
    for name in FILES:
        path = folder / name
        digest = sha(path)
        checksum = folder / (name + ".sha256")
        require(checksum.read_text("ascii").split() == [digest, name], f"Wrong SHA: {name}")
        for item, value in [(path, digest), (checksum, sha(checksum))]:
            result[item.name] = {"size": item.stat().st_size, "sha256": value}
    return result


def verify_files(folder, commit):
    before = inventory(folder)
    with tarfile.open(folder / CRATE, "r:gz") as archive:
        prefix = CRATE.removesuffix(".crate") + "/"
        for path in ["LICENSE", "vendor/cmudict/LICENSE", "data/stress/LICENSE",
                     "data/stress/NOTICE.txt", "data/stress/ru.bin", "src/lib.rs"]:
            require(archive.extractfile(prefix + path).read() == (ROOT / "engine" / path).read_bytes(),
                    f"Unexpected crate member: {path}")
        meta = json.load(archive.extractfile(prefix + ".cargo_vcs_info.json"))
        require(meta["git"]["sha1"] == commit and not meta["git"].get("dirty"),
                "Crate does not match the clean revision")
    check_sdk.check(folder)
    check_portable.check(folder / APP)
    require(before == inventory(folder) and revision() == commit, "Changed during verification")
    return {"version": VERSION, "commit": commit, "abi": 1, "profile": "release",
            "artifacts": before}


def check_manifest(folder, commit):
    manifest = json.loads((folder / "manifest.json").read_text("utf-8"))
    require(manifest.get("version") == VERSION and manifest.get("commit") == commit,
            "Manifest version or commit mismatch")
    require(manifest.get("artifacts") == inventory(folder), "Manifest inventory mismatch")
    return manifest


def build(parent):
    commit = revision()
    parent.mkdir(exist_ok=True, parents=True)
    folder = Path(tempfile.mkdtemp(prefix=f"v{VERSION}-", dir=parent))
    print("New output:", folder, flush=True)
    for script, flags in [("package.ps1", []), ("package-engine.ps1", []),
                          ("package-engine.ps1", ["-NoStress"])]:
        subprocess.run(["powershell.exe", "-NoProfile", "-ExecutionPolicy", "Bypass",
                        "-File", ROOT / script, "-OutputDirectory", folder, *flags],
                       check=True, cwd=ROOT)
    subprocess.run(["cargo", "package", "--locked", "--offline", "-p", "vintagevoice-engine",
                    "--target-dir", ROOT / "target/release-package"], check=True, cwd=ROOT)
    dest = folder / CRATE
    shutil.copyfile(ROOT / "target/release-package/package" / CRATE, dest)
    (folder / (CRATE + ".sha256")).write_text(f"{sha(dest)}  {CRATE}\n", encoding="ascii")
    manifest = verify_files(folder, commit)
    # A failed run never acquires the completion marker.
    with (folder / "manifest.json").open("x", encoding="utf-8") as out:
        json.dump(manifest, out, indent=2)
        out.write("\n")
    return folder


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    mode = parser.add_mutually_exclusive_group()
    mode.add_argument("--output-root", type=Path, default=ROOT / "dist/sets")
    mode.add_argument("--verify", type=Path)
    args = parser.parse_args()
    try:
        if args.verify:
            output = args.verify.resolve(strict=True)
            head = revision()
            require(check_manifest(output, head) == verify_files(output, head), "Manifest mismatch")
        else:
            output = build(args.output_root.resolve())
        print("Verified:", output / "manifest.json")
    except (OSError, ValueError, KeyError, tarfile.TarError, zipfile.BadZipFile,
            subprocess.SubprocessError) as error:
        parser.exit(1, f"FAILED: {error}\n")
