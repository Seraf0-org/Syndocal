"""Package the standalone viewer from its locked native release build."""
import os
import platform
import plistlib
from pathlib import Path
import re
import shutil
import subprocess
import sys
import tarfile
import zipfile


def notices(folder):
    tree = subprocess.check_output([
        "cargo", "tree", "--locked", "-p", "visualizer", "--features", "viewer",
        "--edges", "normal", "--prefix", "none", "--format", "{p}|{l}|{r}",
    ], encoding="utf-8")
    registry = Path(os.environ.get("CARGO_HOME", Path.home() / ".cargo")) / "registry/src"
    seen = set()
    with (folder / "THIRD_PARTY.txt").open("w", encoding="utf-8") as output:
        for line in sorted(set(tree.splitlines())):
            package, license_id, repo = line.removesuffix(" (*)").split("|")
            name, version = package.split()[:2]
            if name in ("visualizer", "protocol", "io", "gdtf") or (name, version) in seen:
                continue
            seen.add((name, version))
            version = version[1:]
            path = next(registry.glob(f"*/{name}-{version}"))
            print(f"\n== {name} {version}   {license_id} ==\n{repo}", file=output)
            print(f"Source: https://crates.io/api/v1/crates/{name}/{version}/download", file=output)
            for f in sorted(path.iterdir()):
                if f.is_file() and re.match("licen[cs]e|notice|copying|copyright", f.name, re.I):
                    print(f.read_text(encoding="utf-8", errors="replace"), file=output)
    print("Dependency notices:", len(seen))


def package():
    windows = sys.platform == "win32"
    mac = sys.platform == "darwin"
    system = "Windows" if windows else "macOS" if mac else "Linux"
    arch = {"amd64": "x86_64", "aarch64": "arm64"}.get(platform.machine().lower(), platform.machine().lower())
    version = "0.5.0"
    base = f"Syndocal-3D-{version}-{system}-{arch}"
    out = Path(os.environ.get("CARGO_TARGET_DIR", "target")).resolve()
    folder = out / base
    folder.mkdir()
    binary = "syndocal-3d.exe" if windows else "syndocal-3d"
    original = out / "release" / binary
    dest = folder / binary
    if mac:
        bundle = folder / "Syndocal 3D.app"
        contents = bundle / "Contents"
        dest = contents / "MacOS" / binary
        dest.parent.mkdir(parents=True)
        resources = contents / "Resources"
        resources.mkdir()
        shutil.copyfile("app/src-tauri/icons/icon.icns", resources / "icon.icns")
        (contents / "Info.plist").write_bytes(plistlib.dumps({
            "CFBundleIdentifier": "jp.seraf.ktn.syndocal.visualizer",
            "CFBundleExecutable": binary, "CFBundleName": "Syndocal 3D",
            "CFBundleShortVersionString": version, "CFBundleVersion": version,
            "CFBundlePackageType": "APPL", "CFBundleIconFile": "icon.icns",
            "NSHighResolutionCapable": True, "LSMinimumSystemVersion": "12.0",
        }))
    shutil.copy2(original, dest)
    shutil.copyfile("LICENSE", folder / "LICENSE")
    shutil.copyfile("crates/visualizer/README.md", folder / "README.md")
    shutil.copyfile("samples/phase1-mini-show.sdc", folder / "phase1-mini-show.sdc")
    notices(folder)
    if mac:
        subprocess.run(["codesign", "--force", "--sign", "-", str(bundle)], check=True)
        subprocess.run(["codesign", "--verify", "--strict", str(bundle)], check=True)
    subprocess.run([str(dest), "--version"], check=True)
    if windows or mac:
        with zipfile.ZipFile(out / (base + ".zip"), "x", zipfile.ZIP_DEFLATED) as archive:
            for f in sorted(folder.rglob("*")):
                if f.is_file():
                    archive.write(f, f.relative_to(out))
    else:
        with tarfile.open(out / (base + ".tar.gz"), "x:gz") as archive:
            archive.add(folder, arcname=base)
    print(base)


if __name__ == "__main__":
    # The Syndocal installer bundles the viewer and needs only its notices.
    if sys.argv[1:2] == ["--notices"]:
        notices(Path(sys.argv[2]))
    else:
        package()
