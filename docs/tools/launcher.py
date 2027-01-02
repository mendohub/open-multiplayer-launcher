"""Opens a copy of the launcher to take its picture or to measure what it uses.

    python docs/tools/launcher.py shot EXE PICTURE.png [STEP...] [options]
    python docs/tools/launcher.py measure EXE [--times 3]

It works in a new folder in the temporary one, so it never touches the settings
of anyone, and only closes the launcher that it opened. Needs Python 3 and, for
the pictures, `pip install pillow`. See docs/dev/testing.md.

Steps of `shot`, in order, in pixels of the window at 100 %:
    X,Y     click        XX,YY,2   double click     w2      wait 2 seconds
    down48  turn the wheel over the list            esc     press Escape
    =NAME   take another picture, NAME.png, next to the first one
"""

import argparse
import ctypes as C
import json
import os
import shutil
import statistics
import subprocess
import tempfile
import time
from ctypes import wintypes as W

user = C.WinDLL("user32")
gdi = C.WinDLL("gdi32")
# Without this, a 64-bit Python cuts the handles.
user.GetWindowDC.restype = gdi.CreateCompatibleDC.restype = C.c_void_p
gdi.CreateCompatibleBitmap.restype = C.c_void_p
gdi.CreateCompatibleBitmap.argtypes = [C.c_void_p, C.c_int, C.c_int]
gdi.CreateCompatibleDC.argtypes = [C.c_void_p]
gdi.SelectObject.argtypes = [C.c_void_p, C.c_void_p]
gdi.GetDIBits.argtypes = [C.c_void_p, C.c_void_p, W.UINT, W.UINT, C.c_void_p, C.c_void_p, W.UINT]
user.PrintWindow.argtypes = [W.HWND, C.c_void_p, W.UINT]
user.SetProcessDPIAware()


class Launcher:
    """A launcher in its own folder, closed when leaving the `with`."""

    def __init__(self, exe, settings, scale=1, documents=None, files=None):
        self.scale = scale
        self.dir = tempfile.mkdtemp(prefix="launcher-")
        copy = os.path.join(self.dir, "omp-launcher.exe")
        shutil.copy(exe, copy)
        # Without this file it would import the settings of the original one.
        with open(os.path.join(self.dir, "omp-launcher.json"), "w", encoding="utf-8") as file:
            json.dump(settings, file)
        if files:
            shutil.copytree(files, os.path.join(self.dir, "omp-launcher-files"))
        env = dict(os.environ, SLINT_SCALE_FACTOR=str(scale))
        # Only the debug build looks at this one.
        env["OMP_LAUNCHER_TEST_DOCUMENTS"] = documents or self.dir
        self.process = subprocess.Popen([copy, "--new-instance"], cwd=self.dir, env=env)
        self.window = self.find_window()

    def __enter__(self):
        return self

    def __exit__(self, *_):
        user.PostMessageW(self.window, 0x10, 0, 0)
        try:
            self.process.wait(8)
        except subprocess.TimeoutExpired:
            self.process.kill()
            self.process.wait()
        shutil.rmtree(self.dir, ignore_errors=True)

    def find_window(self):
        found = []

        @C.WINFUNCTYPE(C.c_bool, W.HWND, W.LPARAM)
        def look(window, _):
            owner, area = W.DWORD(), W.RECT()
            user.GetWindowThreadProcessId(window, C.byref(owner))
            user.GetWindowRect(window, C.byref(area))
            is_big = area.right - area.left > 300
            if owner.value == self.process.pid and user.IsWindowVisible(window) and is_big:
                found.append(window)
            return True

        for _ in range(100):
            user.EnumWindows(look, 0)
            if found:
                return found[0]
            time.sleep(0.1)
        raise SystemExit("The launcher did not show its window")

    def resize(self, width, height):
        size = int(width * self.scale), int(height * self.scale)
        user.SetWindowPos(self.window, 0, 0, 0, *size, 0x16)
        time.sleep(1)

    def point(self, x, y):
        return int(x * self.scale) | int(y * self.scale) << 16

    def click(self, x, y, times=1):
        where = self.point(x, y)
        user.PostMessageW(self.window, 0x200, 0, where)
        time.sleep(0.1)
        for _ in range(times):
            user.PostMessageW(self.window, 0x201, 1, where)
            time.sleep(0.05)
            user.PostMessageW(self.window, 0x202, 0, where)
            time.sleep(0.05)
        time.sleep(0.5)

    def wheel(self, notches):
        user.PostMessageW(self.window, 0x200, 0, self.point(300, 400))
        area = W.RECT()
        user.GetWindowRect(self.window, C.byref(area))
        where = area.left + int(300 * self.scale) | (area.top + int(400 * self.scale)) << 16
        for _ in range(notches):
            user.PostMessageW(self.window, 0x20A, (-120 & 0xFFFF) << 16, where)
            time.sleep(0.03)
        time.sleep(0.5)

    def escape(self):
        user.PostMessageW(self.window, 0x100, 0x1B, 1)
        user.PostMessageW(self.window, 0x101, 0x1B, 0xC0000001)
        time.sleep(0.5)

    def picture(self, path):
        from PIL import Image

        # Away from every button, so none looks as if the mouse was over it.
        user.PostMessageW(self.window, 0x200, 0, self.point(350, 20))
        time.sleep(0.4)
        area = W.RECT()
        user.GetWindowRect(self.window, C.byref(area))
        width, height = area.right - area.left, area.bottom - area.top
        screen = user.GetWindowDC(self.window)
        memory = gdi.CreateCompatibleDC(screen)
        bitmap = gdi.CreateCompatibleBitmap(screen, width, height)
        gdi.SelectObject(memory, bitmap)
        user.PrintWindow(self.window, memory, 2)
        header = (C.c_int32 * 10)(40, width, -height, 1 | 32 << 16)
        pixels = C.create_string_buffer(width * height * 4)
        gdi.GetDIBits(memory, bitmap, 0, height, pixels, header, 0)
        Image.frombuffer("RGB", (width, height), pixels, "raw", "BGRX", 0, 1).save(path, optimize=True)
        print(path, width, height)


def shot(options):
    settings = {"nickName": "Carl_Johnson", "language": options.language, "theme": options.theme}
    settings["acceptedModsNotice"] = True
    if options.settings:
        with open(options.settings, encoding="utf-8") as file:
            settings.update(json.load(file))
    width, height = map(int, options.size.split("x"))
    with Launcher(options.exe, settings, options.scale, options.documents, options.files) as launcher:
        launcher.resize(width, height)
        time.sleep(options.wait)
        for step in options.steps:
            if step == "esc":
                launcher.escape()
            elif step.startswith("down"):
                launcher.wheel(int(step[4:]))
            elif step.startswith("w"):
                time.sleep(float(step[1:]))
            elif step.startswith("="):
                folder = os.path.dirname(os.path.abspath(options.picture))
                launcher.picture(os.path.join(folder, step[1:] + ".png"))
            else:
                launcher.click(*map(int, step.split(",")))
        launcher.picture(options.picture)


def used(pid):
    """Memory (private working set, what the Task Manager shows), and seconds of processor."""
    query = (
        f"$p = Get-Process -Id {pid};"
        f"$m = Get-CimInstance Win32_PerfRawData_PerfProc_Process -Filter 'IDProcess={pid}';"
        "'{0} {1}' -f $m.WorkingSetPrivate, [long]$p.TotalProcessorTime.TotalMilliseconds"
    )
    out = subprocess.run(["powershell", "-NoProfile", "-Command", query], capture_output=True, text=True)
    memory, milliseconds = out.stdout.split()
    return int(memory) / 2**20, int(milliseconds) / 1000


def measure(options):
    results = {"open": [], "minimized": []}
    for turn in range(options.times):
        with Launcher(options.exe, {"language": "es"}) as launcher:
            launcher.resize(1000, 700)
            time.sleep(15)
            for state, seconds in (("open", 16), ("minimized", 10)):
                if state == "minimized":
                    user.ShowWindow(launcher.window, 6)
                    time.sleep(3)
                _, before = used(launcher.process.pid)
                start = time.perf_counter()
                time.sleep(seconds)
                memory, after = used(launcher.process.pid)
                passed = (time.perf_counter() - start) * os.cpu_count()
                results[state].append((memory, (after - before) / passed * 100))
                print(f"{turn + 1} {state}: {memory:.1f} MB, {results[state][-1][1]:.2f} %", flush=True)
    for state, values in results.items():
        memory, processor = (statistics.mean(value) for value in zip(*values))
        print(f"average {state}: {memory:.1f} MB, {processor:.2f} %")
    print(f"size: {os.path.getsize(options.exe) / 2**20:.1f} MB")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawTextHelpFormatter)
    commands = parser.add_subparsers(required=True)
    taking = commands.add_parser("shot")
    taking.add_argument("exe")
    taking.add_argument("picture")
    taking.add_argument("steps", nargs="*")
    taking.add_argument("--language", default="es")
    taking.add_argument("--theme", default="", help="code of Theme.all, in native/ui/common.slint")
    taking.add_argument("--size", default="1060x700")
    taking.add_argument("--scale", type=float, default=1.25, help="larger is sharper, but the window has to fit in the screen")
    taking.add_argument("--wait", type=float, default=6, help="seconds before the first step")
    taking.add_argument("--settings", help="a .json with more of omp-launcher.json, like profiles")
    taking.add_argument("--documents", help="the folder to use as Documents, only in debug builds")
    taking.add_argument("--files", help="an omp-launcher-files with the mods already downloaded")
    taking.set_defaults(run=shot)
    measuring = commands.add_parser("measure")
    measuring.add_argument("exe")
    measuring.add_argument("--times", type=int, default=3)
    measuring.set_defaults(run=measure)
    options = parser.parse_args()
    options.run(options)


if __name__ == "__main__":
    main()
