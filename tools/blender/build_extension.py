#!/usr/bin/env python3
"""Builds the installable Blender extension zip of both add-ons (rc2k_assets.py and rc2k_car.py) into
`<repository>/dist/rc2k_blender-<version>.zip` (`dist/` is not committed), or into the folder given. Install it in Blender 4.2 or later:
Preferences > Get Extensions > the arrow menu at the top right > Install from Disk, then choose the zip.

    python3 tools/blender/build_extension.py [out folder]

The zip holds `blender_manifest.toml` and `__init__.py` (from `extension/`) and the add-ons' files as they are.
Run `blender --command extension validate dist/rc2k_blender-<version>.zip` to check it with Blender's own checks.
"""

import os
import re
import sys
import zipfile

HERE = os.path.dirname(os.path.abspath(__file__))
DIST = os.path.join(HERE, "..", "..", "dist")
FILES = [
    ("extension/blender_manifest.toml", "blender_manifest.toml"),
    ("extension/__init__.py", "__init__.py"),
    ("rc2k_assets.py", "rc2k_assets.py"),
    ("rc2k_car.py", "rc2k_car.py"),
    ("rc2k_cabin.py", "rc2k_cabin.py"),
    ("rc2k_looks.py", "rc2k_looks.py"),
    ("rc2k_mud.py", "rc2k_mud.py"),
    ("rc2k_drive.py", "rc2k_drive.py"),
    ("rc2k_cars.toml", "rc2k_cars.toml"),
    ("rc2k_car_pages.toml", "rc2k_car_pages.toml"),
    ("rc2k_pages.py", "rc2k_pages.py"),
    ("rc2k_media.py", "rc2k_media.py"),
    ("rc2k_surface.py", "rc2k_surface.py"),
    ("rc2k_service.py", "rc2k_service.py"),
    ("rc2k_panel.py", "rc2k_panel.py"),
]


def build(out):
    """Writes the zip into the folder `out` and returns its path."""
    with open(os.path.join(HERE, "extension", "blender_manifest.toml"), encoding="utf-8") as f:
        version = re.search(r'^version = "([^"]+)"', f.read(), re.M).group(1)
    os.makedirs(out, exist_ok=True)
    path = os.path.abspath(os.path.join(out, "rc2k_blender-%s.zip" % version))
    with zipfile.ZipFile(path, "w", zipfile.ZIP_DEFLATED) as zipped:
        for source, name in FILES:
            # A fixed time keeps the zip the same for the same files.
            info = zipfile.ZipInfo(name, date_time=(2026, 1, 1, 0, 0, 0))
            info.compress_type = zipfile.ZIP_DEFLATED
            info.external_attr = 0o644 << 16
            with open(os.path.join(HERE, source), "rb") as f:
                zipped.writestr(info, f.read())
    return path


if __name__ == "__main__":
    if len(sys.argv) > 2:
        sys.exit(__doc__)
    print(build(sys.argv[1] if len(sys.argv) == 2 else DIST))
