#!/usr/bin/env python3
"""
bootloader.py – Emergency tool to reset a Seeeduino XIAO (SAMD21) into
UF2 bootloader (DFU) mode via the "1200-baud touch" trick.

Usage:
    python3 tools/bootloader.py                 # auto-detect port
    python3 tools/bootloader.py /dev/tty.usbmodem1234

The device will re-enumerate as a mass-storage drive (XIAO-RESET / ARDUINO).
Double-click the physical reset button if the script has no effect.

No external dependencies required – uses standard library only (termios/fcntl).
"""

import sys
import time
import glob
import os

# Optional pyserial for better port detection (install with: pip install pyserial)
try:
    from serial.tools import list_ports as _list_ports
    _HAS_PYSERIAL = True
except ImportError:
    _HAS_PYSERIAL = False

BAUD_TOUCH = 1200        # magic baud rate that triggers SAMD21 bootloader reset


def find_ports():
    """Return a list of candidate serial port device paths."""
    if _HAS_PYSERIAL:
        ports = _list_ports.comports()
        seeed = [p.device for p in ports if p.vid == 0x2886]
        if seeed:
            return seeed
        return [p.device for p in ports]
    # Fallback glob for macOS / Linux
    return (glob.glob("/dev/tty.usbmodem*") +
            glob.glob("/dev/ttyACM*") +
            glob.glob("/dev/ttyUSB*"))


def touch_1200(port_path):
    """Open the serial port at 1200 baud and close it immediately."""
    import termios
    print(f"  Opening {port_path} at {BAUD_TOUCH} baud…")
    try:
        fd = os.open(port_path, os.O_RDWR | os.O_NOCTTY | os.O_NONBLOCK)
        attrs = termios.tcgetattr(fd)
        # Set input and output speed to B1200
        attrs[4] = termios.B1200   # ispeed
        attrs[5] = termios.B1200   # ospeed
        termios.tcsetattr(fd, termios.TCSANOW, attrs)
        time.sleep(0.1)
        os.close(fd)
        print("  Port closed – device should reset into bootloader.")
    except OSError as e:
        print(f"  Error: {e}")
        return False
    return True


def main():
    if len(sys.argv) > 1:
        ports = [sys.argv[1]]
    else:
        ports = find_ports()
        if not ports:
            print("No serial ports found. Connect the device and try again,")
            print("or specify the port as an argument.")
            sys.exit(1)

    print("KeyBridge emergency bootloader tool")
    print("====================================")

    if len(ports) == 1:
        port = ports[0]
    else:
        print("Available ports:")
        for i, p in enumerate(ports):
            print(f"  [{i}] {p}")
        choice = input("Select port number (default 0): ").strip() or "0"
        try:
            port = ports[int(choice)]
        except (ValueError, IndexError):
            print("Invalid selection.")
            sys.exit(1)

    ok = touch_1200(port)
    if ok:
        print()
        print("Waiting for bootloader drive to appear…")
        time.sleep(2)
        # Check for the mounted UF2 drive (macOS / Linux)
        drives = glob.glob("/Volumes/XIAO*") + glob.glob("/Volumes/ARDUINO*") + \
                 glob.glob("/media/*/XIAO*")  + glob.glob("/media/*/ARDUINO*")
        if drives:
            print(f"  Bootloader drive found: {drives[0]}")
        else:
            print("  Drive not yet visible (may take a few more seconds).")
            print("  Tip: double-click the reset button if the device didn't respond.")


if __name__ == "__main__":
    try:
        main()
    except KeyboardInterrupt:
        print("\nAborted.")
