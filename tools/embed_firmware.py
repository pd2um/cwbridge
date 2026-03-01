"""PlatformIO post-build script.

After every successful firmware build this script:
  1. Reads .pio/build/seeed_xiao/firmware.bin
  2. Converts it to UF2 format (SAMD21 family, flash start 0x2000)
  3. Base64-encodes the UF2 image
  4. Injects the result into web/index.html between the
     // <FW_B64_START> … // <FW_B64_END> markers

The web page can then offer a "Download firmware.uf2" button that works
without any build tools — the user only needs the HTML file.
"""

Import("env")  # noqa: F821  (SCons namespace)

import base64
import re
import struct
from pathlib import Path

# UF2 constants (https://github.com/microsoft/uf2)
_MAGIC0    = 0x0A324655  # "UF2\n"
_MAGIC1    = 0x9E5D5157
_MAGIC_END = 0x0AB16F30
_FLAG_FAMILY_ID = 0x00002000
_FAMILY_SAMD21  = 0x68ed2b88  # Microchip SAMD21
_FLASH_START    = 0x00002000  # first app block after SAMD21 bootloader
_DATA_SIZE      = 256         # payload bytes per UF2 block


def _bin_to_uf2(data: bytes) -> bytes:
    total  = (len(data) + _DATA_SIZE - 1) // _DATA_SIZE
    blocks = []
    for i in range(total):
        chunk = data[i * _DATA_SIZE:(i + 1) * _DATA_SIZE]
        chunk = chunk.ljust(_DATA_SIZE, b"\x00")
        header = struct.pack(
            "<IIIIIIII",
            _MAGIC0,
            _MAGIC1,
            _FLAG_FAMILY_ID,
            _FLASH_START + i * _DATA_SIZE,  # target flash address
            _DATA_SIZE,                      # payload bytes in this block
            i,                               # block sequence number
            total,                           # total block count
            _FAMILY_SAMD21,
        )
        # UF2 block: 32 B header + 476 B data region + 4 B magic end = 512 B
        block = header + chunk + bytes(476 - _DATA_SIZE) + struct.pack("<I", _MAGIC_END)
        assert len(block) == 512
        blocks.append(block)
    return b"".join(blocks)


def _inject(html_path: Path, b64: str, version: str) -> None:
    text = html_path.read_text(encoding="utf-8")
    # Replace everything between the markers (inclusive) with a fresh block.
    # Build the replacement as a plain string to avoid any regex escape issues.
    new_block = '// <FW_B64_START>\nvar _fwB64 = "' + b64 + '";\nvar _fwEmbeddedVer = "' + version + '";\n// <FW_B64_END>'
    pattern   = r"// <FW_B64_START>.*?// <FW_B64_END>"
    new_text, n = re.subn(pattern, new_block, text, flags=re.DOTALL)
    if n == 0:
        print("embed_firmware: ERROR — marker // <FW_B64_START> not found in index.html")
        return
    html_path.write_text(new_text, encoding="utf-8")


def _embed(source, target, env):  # noqa: ARG001 (SCons callback signature)
    build_dir  = Path(env.subst("$BUILD_DIR"))
    project_dir = Path(env.subst("$PROJECT_DIR"))

    bin_path  = build_dir   / "firmware.bin"
    html_path = project_dir / "web" / "index.html"

    if not bin_path.exists():
        print("embed_firmware: firmware.bin not found — skipping")
        return
    if not html_path.exists():
        print("embed_firmware: web/index.html not found — skipping")
        return

    data = bin_path.read_bytes()
    uf2  = _bin_to_uf2(data)
    b64  = base64.b64encode(uf2).decode("ascii")

    # Read version from Version.h
    version = "unknown"
    ver_path = project_dir / "include" / "Version.h"
    if ver_path.exists():
        m = re.search(r'KEYBRIDGE_VERSION\s+"([^"]+)"', ver_path.read_text())
        if m:
            version = m.group(1)

    _inject(html_path, b64, version)
    print(
        f"embed_firmware: {len(data):,} B bin → {len(uf2):,} B UF2"
        f" → {len(b64):,} B base64 → injected into web/index.html (v{version})"
    )


env.AddPostAction("$BUILD_DIR/${PROGNAME}.bin", _embed)  # noqa: F821
