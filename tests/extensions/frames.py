"""Window-scoped visual probes. They do not use screen grabs or browser internals."""
import time
from PIL import Image, ImageChops
from native import gui, USER, win32ui


class Frames:
    def __init__(self, ui):
        self.ui = ui

    def __enter__(self):
        ui = self.ui
        ui.verify(ui.hwnd)
        self.w, self.h = gui.GetClientRect(ui.hwnd)[2:]
        self.handle = gui.GetDC(ui.hwnd)
        self.src = win32ui.CreateDCFromHandle(self.handle)
        self.tmp = self.src.CreateCompatibleDC()
        self.bitmap = win32ui.CreateBitmap()
        self.bitmap.CreateCompatibleBitmap(self.src, self.w, self.h)
        self.prev = self.tmp.SelectObject(self.bitmap)
        return self

    def __exit__(self, *exc):
        self.tmp.SelectObject(self.prev)
        gui.DeleteObject(self.bitmap.GetHandle())
        self.tmp.DeleteDC()
        self.src.DeleteDC()
        gui.ReleaseDC(self.ui.hwnd, self.handle)

    def capture(self):
        ui = self.ui
        ui.verify(ui.hwnd)
        if (self.w, self.h) != gui.GetClientRect(ui.hwnd)[2:]:
            raise RuntimeError("The test window changed size")
        for attempt in range(4):
            if USER.PrintWindow(ui.hwnd, self.tmp.GetSafeHdc(), 3):
                break
            ui.verify(ui.hwnd)
            time.sleep(.04)
        else:
            raise OSError("PrintWindow failed")
        self.image = Image.frombuffer("RGB", (self.w, self.h),
                                      self.bitmap.GetBitmapBits(True), "raw", "BGRX", 0, 1)
        return self

    def crop(self, region):
        x, y, r, b = region
        return self.image.crop((*self.ui.xy(x, y), *self.ui.xy(r, b)))

    def rgb(self, x, y):
        return self.image.getpixel(self.ui.xy(x, y))

    def near(self, x, y, color, tolerance=12):
        return max(abs(a - b) for a,b in zip(self.rgb(x, y),color)) <= tolerance

    def until(self, condition, label, timeout=8):
        start = time.perf_counter()
        while time.perf_counter() - start < timeout:
            if condition(self.capture()):
                return time.perf_counter()
            time.sleep(.012)
        raise AssertionError(f"Native pixels did not show {label}")


def changed(a, b, count=70):
    hist = ImageChops.difference(a, b).convert("L").histogram()
    return sum(hist[50:]) >= count
