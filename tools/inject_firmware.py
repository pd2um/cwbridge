#!/usr/bin/env python3
"""Standalone firmware injector — for use in CI.

Usage: python3 tools/inject_firmware.py <firmware.bin> <web/index.html>

Converts firmware.bin to UF2, base64-encodes it, reads the version from
include/Version.h (relative to <index.html>), and injects both into the
// <FW_B64_START> … // <FW_B64_END> block in index.html.
"""
import base64
import re
import struct
import sys
from pathlib import Path

_MAGIC0         = 0x0A324655
_MAGIC1         = 0x9E5D5157
_MAGIC_END      = 0x0AB16F30
_FLAG_FAMILY_ID = 0x00002000
_FAMILY_SAMD21  = 0x68ed2b88
_FLASH_START    = 0x00002000
_DATA_SIZE      = 256


def _bin_to_uf2(data: bytes) -> bytes:
    total = (len(data) + _DATA_SIZE - 1) // _DATA_SIZE
    blocks = []
    for i in range(total):
        chunk = data[i * _DATA_SIZE:(i + 1) * _DATA_SIZE].ljust(_DATA_SIZE, b'\x00')
        header = struct.pack(
            '<IIIIIIII',
            _MAGIC0, _MAGIC1, _FLAG_FAMILY_ID,
            _FLASH_START + i * _DATA_SIZE,
            _DATA_SIZE, i, total, _FAMILY_SAMD21,
        )
        block = header + chunk + bytes(476 - _DATA_SIZE) + struct.pack('<I', _MAGIC_END)
        assert len(block) == 512
        blocks.append(block)
    return b''.join(blocks)


def _inject(html_path: Path, b64: str, version: str) -> None:
    text = html_path.read_text(encoding='utf-8')
    new_block = (
        '// <FW_B64_START>\n'
        'var _fwB64 = "' + b64 + '";\n'
        'var _fwEmbeddedVer = "' + version + '";\n'
        '// <FW_B64_END>'
    )
    new_text, n = re.subn(
        r'// <FW_B64_START>.*?// <FW_B64_END>', new_block, text, flags=re.DOTALL
    )
    if n == 0:
        print('ERROR: // <FW_B64_START> marker not found in html', file=sys.stderr)
        sys.exit(1)
    html_path.write_text(new_text, encoding='utf-8')


def main() -> None:
    if len(sys.argv) != 3:
        print(f'Usage: {sys.argv[0]} <firmware.bin> <index.html>', file=sys.stderr)
        sys.exit(1)

    bin_path  = Path(sys.argv[1])
    html_path = Path(sys.argv[2])

    if not bin_path.exists():
        print(f'ERROR: {bin_path} not found', file=sys.stderr)
        sys.exit(1)
    if not html_path.exists():
        print(f'ERROR: {html_path} not found', file=sys.stderr)
        sys.exit(1)

    data = bin_path.read_bytes()
    uf2  = _bin_to_uf2(data)
    b64  = base64.b64encode(uf2).decode('ascii')

    version = 'unknown'
    ver_path = html_path.parent.parent / 'include' / 'Version.h'
    if ver_path.exists():
        m = re.search(r'KEYBRIDGE_VERSION\s+"([^"]+)"', ver_path.read_text())
        if m:
            version = m.group(1)

    _inject(html_path, b64, version)
    print(
        f'inject_firmware: {len(data):,} B bin → {len(uf2):,} B UF2'
        f' → {len(b64):,} B base64 → v{version} → {html_path}'
    )


if __name__ == '__main__':
    main()
