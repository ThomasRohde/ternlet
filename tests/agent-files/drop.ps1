# Windows PowerShell 5.1, STA. Example from the root of the test checkout:
# powershell.exe -STA -File tests\agent-files\drop.ps1 -TargetPid 1234 -X 1680 -Y 1050 target\agent-runs\demo\summary.pdf
# X and Y are physical pixels relative to the Ternlet client area.
# Use -Check alone for a no-window CF_HDROP and COM interface check.
[CmdletBinding(DefaultParameterSetName='Drop')]
param(
    [Parameter(Mandatory, ParameterSetName='Drop')][ValidateRange(1,2147483647)][int]$TargetPid,
    [Parameter(Mandatory, ParameterSetName='Drop')][ValidateRange(0,65535)][int]$X,
    [Parameter(Mandatory, ParameterSetName='Drop')][ValidateRange(0,65535)][int]$Y,
    [Parameter(ParameterSetName='Drop', Mandatory, Position=0, ValueFromRemainingArguments)]
    [string[]]$Paths,
    [Parameter(ParameterSetName='Check', Mandatory)][switch]$Check
)

$ErrorActionPreference = 'Stop'
if ([Threading.Thread]::CurrentThread.GetApartmentState() -ne 'STA') {
    throw 'Invoke this helper with powershell.exe -STA.'
}
$project = [IO.Path]::GetFullPath([IO.Path]::Combine($PSScriptRoot, '..\..'))
$root = [IO.Path]::Combine($project, 'target\agent-runs') + '\'

function Resolve-RunFixture([string]$Path) {
    $location = (Get-Location -PSProvider FileSystem).ProviderPath
    $full = [IO.Path]::GetFullPath([IO.Path]::Combine($location, $Path))
    if (!$full.StartsWith($root, [StringComparison]::OrdinalIgnoreCase) -or $full.Substring($root.Length).Contains(':')) {
        throw 'Only synthetic files under this checkout''s target\agent-runs are allowed.'
    }
    # Walk from the trusted checkout outwards. Reject junctions and links before
    # looking up any files underneath them.
    $part = $project
    foreach ($component in $full.Substring($project.Length + 1).Split('\')) {
        $part = [IO.Path]::Combine($part, $component)
        $attributes = [IO.File]::GetAttributes($part)
        if ($attributes -band [IO.FileAttributes]::ReparsePoint) {
            throw 'Test inputs and their ancestors must not be links or junctions.'
        }
    }
    if ($attributes -band [IO.FileAttributes]::Directory) { throw 'Supply a file, not a directory.' }
    return $full
}

if ($Check) {
    # These are inert strings. The round-trip check neither opens a file nor
    # identifies a browser and does not use a window, pointer or clipboard.
    $fixtures = [string[]]@(($root + 'probe\page one.html'), ($root + 'probe\' + [char]0x00E5 + '.xlsx'))
} else {
    if ($Paths.Count -lt 1 -or $Paths.Count -gt 32) { throw 'Choose between 1 and 32 fixtures.' }
    $fixtures = [string[]]@($Paths | ForEach-Object { Resolve-RunFixture $_ })
    $browser = [Diagnostics.Process]::GetProcessById($TargetPid)
    # Retain this process object and handle until the operation ends. A new
    # process that later receives this PID must never stand in for the test.
    $null = $browser.Handle
    $image = Resolve-RunFixture $browser.MainModule.FileName
    if ([IO.Path]::GetFileName($image) -ine 'ternlet.exe') {
        throw 'The target must be an isolated ternlet.exe.'
    }
}

Add-Type -AssemblyName System.Windows.Forms
if (-not ('TernletOle.Probe' -as [type])) {
Add-Type -TypeDefinition @"
using System;
using System.Diagnostics;
using System.Runtime.InteropServices;
using System.Runtime.InteropServices.ComTypes;
using System.Text;
using System.Threading;

namespace TernletOle {
    [ComVisible(true), Guid("00000121-0000-0000-C000-000000000046")]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    public interface IDropSource {
        [PreserveSig] int QueryContinueDrag([MarshalAs(UnmanagedType.Bool)] bool escape, uint keys);
        [PreserveSig] int GiveFeedback(uint effect);
    }

    [ComVisible(true), Guid("0000012B-0000-0000-C000-000000000046")]
    [InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
    public interface IDropSourceNotify {
        [PreserveSig] int DragEnterTarget(IntPtr hwnd);
        [PreserveSig] int DragLeaveTarget();
    }

    [ComVisible(true), ClassInterface(ClassInterfaceType.None)]
    public sealed class Probe : IDropSource, IDropSourceNotify, IDataObject {
        [StructLayout(LayoutKind.Sequential)] struct Point { public int x, y; }
        [StructLayout(LayoutKind.Sequential)] struct Rect { public int left, top, right, bottom; }
        [StructLayout(LayoutKind.Sequential)] struct Message {
            public IntPtr hwnd;
            public uint message;
            public IntPtr wParam, lParam;
            public uint time;
            public Point point;
            public uint reserved;
        }
        const int Copy = 1, Drop = 0x40100, Cancel = 0x40101, DefaultCursor = 0x40102;
        const int BadFormat = unchecked((int)0x80040064);
        const int NoAdvise = unchecked((int)0x80040003);

        [DllImport("ole32")] static extern int OleInitialize(IntPtr reserved);
        [DllImport("ole32")] static extern void OleUninitialize();
        [DllImport("ole32")] static extern void ReleaseStgMedium(ref STGMEDIUM medium);
        [DllImport("ole32")] static extern int DoDragDrop(IDataObject data, IDropSource source, uint allowed, out uint effect);
        [DllImport("shell32", CharSet=CharSet.Unicode)] static extern uint DragQueryFileW(IntPtr data, uint index, StringBuilder path, uint size);
        [DllImport("kernel32")] static extern uint GetCurrentThreadId();
        [DllImport("user32")] static extern uint GetMessagePos();
        [DllImport("user32")] static extern bool PeekMessageW(out Message buffer, IntPtr hwnd, uint first, uint last, uint remove);
        [DllImport("user32")] static extern IntPtr SetThreadDpiAwarenessContext(IntPtr context);
        [DllImport("user32")] static extern uint GetWindowThreadProcessId(IntPtr window, out uint pid);
        [DllImport("user32", CharSet=CharSet.Unicode)] static extern int GetClassNameW(IntPtr window, StringBuilder name, int capacity);
        [DllImport("user32")] static extern bool GetClientRect(IntPtr window, out Rect area);
        [DllImport("user32")] static extern bool IsIconic(IntPtr window);
        [DllImport("user32")] static extern bool IsWindowVisible(IntPtr window);
        [DllImport("user32")] static extern bool IsHungAppWindow(IntPtr window);
        [DllImport("user32")] static extern bool ClientToScreen(IntPtr window, ref Point point);
        [DllImport("user32")] static extern IntPtr WindowFromPoint(Point point);
        [DllImport("user32")] static extern bool GetCursorPos(out Point point);
        [DllImport("user32")] static extern bool SetCursorPos(int x, int y);
        [DllImport("user32")] static extern short GetAsyncKeyState(int key);
        [DllImport("user32")] static extern uint GetClipboardSequenceNumber();
        [DllImport("user32")] static extern bool PostThreadMessageW(uint thread, uint msg, IntPtr wp, IntPtr lp);

        readonly Process browser;
        readonly IntPtr target;
        readonly IDataObject data;
        readonly Point client;
        readonly Stopwatch elapsed = new Stopwatch();
        Point screen;
        IntPtr entered;
        volatile bool running;
        string reason;
        uint offered;
        int reads, feedback;

        Probe() { }
        public static void CheckInterfaces() {
            var probe = new Probe();
            foreach (var type in new [] {typeof(IDropSource), typeof(IDropSourceNotify), typeof(IDataObject)}) {
                IntPtr pointer = Marshal.GetComInterfaceForObject(probe, type);
                Marshal.Release(pointer);
            }
        }

        Probe(Process app, int x, int y, IDataObject files) {
            browser = app;
            target = app.MainWindowHandle;
            data = files;
            client = new Point {x=x, y=y};
        }

        // Verify the exact data representation expected by the native target.
        public static void CheckData(IDataObject files, string[] paths) {
            FORMATETC fmt = new FORMATETC {cfFormat=15, dwAspect=DVASPECT.DVASPECT_CONTENT, lindex=-1, tymed=TYMED.TYMED_HGLOBAL};
            if (files.QueryGetData(ref fmt) != 0) throw new Exception("Missing CF_HDROP");
            STGMEDIUM medium;
            files.GetData(ref fmt, out medium);
            try {
                if (medium.tymed != TYMED.TYMED_HGLOBAL ||
                    DragQueryFileW(medium.unionmember, uint.MaxValue, null, 0) != paths.Length)
                    throw new Exception("File count mismatch");
                for (uint i = 0; i < paths.Length; ++i) {
                    var path = new StringBuilder(32768);
                    DragQueryFileW(medium.unionmember, i, path, (uint)path.Capacity);
                    if (path.ToString() != paths[i]) throw new Exception("File name mismatch");
                }
            } finally { ReleaseStgMedium(ref medium); }
        }

        static bool UserInput() {
            foreach (int key in new[] {1, 2, 4, 5, 6, 16, 17, 18, 27})
                if (GetAsyncKeyState(key) < 0) return true;
            return false;
        }

        bool AtTarget() {
            uint owner;
            Point cursor, here = client;
            return !browser.HasExited && IsWindowVisible(target) && !IsIconic(target)
                && GetWindowThreadProcessId(target, out owner) != 0 && owner == browser.Id
                && ClientToScreen(target, ref here) && here.x == screen.x && here.y == screen.y
                && GetCursorPos(out cursor) && cursor.x == screen.x && cursor.y == screen.y
                && WindowFromPoint(cursor) == target;
        }

        // OLE may query format availability before DragEnterTarget, and COM can
        // marshal the callback to a thread with a different DPI context. Keep all
        // hit tests physical. Only serve bytes inside the confirmed test window.
        bool Available(ref FORMATETC fmt, bool query = false) {
            if (!running || reason != null || fmt.cfFormat != 15) return false;
            if (entered != target && !(query && entered == IntPtr.Zero)) return false;
            IntPtr dpi = SetThreadDpiAwarenessContext(new IntPtr(-4));
            if (dpi == IntPtr.Zero) return false;
            try { return AtTarget(); }
            finally { SetThreadDpiAwarenessContext(dpi); }
        }
        public int QueryGetData(ref FORMATETC fmt) {
            return Available(ref fmt, true) ? data.QueryGetData(ref fmt) : BadFormat;
        }
        public void GetData(ref FORMATETC fmt, out STGMEDIUM medium) {
            if (!Available(ref fmt)) throw new COMException("Drop cancelled", BadFormat);
            data.GetData(ref fmt, out medium);
            reads++;
        }
        public void GetDataHere(ref FORMATETC fmt, ref STGMEDIUM medium) {
            if (!Available(ref fmt)) throw new COMException("Drop cancelled", BadFormat);
            data.GetDataHere(ref fmt, ref medium);
            reads++;
        }
        public void SetData(ref FORMATETC f, ref STGMEDIUM m, bool release) { throw new NotImplementedException(); }
        public int GetCanonicalFormatEtc(ref FORMATETC f, out FORMATETC other) { return data.GetCanonicalFormatEtc(ref f, out other); }
        public IEnumFORMATETC EnumFormatEtc(DATADIR dir) { return data.EnumFormatEtc(dir); }
        public int DAdvise(ref FORMATETC f, ADVF flags, IAdviseSink sink, out int id) { id = 0; return NoAdvise; }
        public void DUnadvise(int id) { throw new COMException("No advise", NoAdvise); }
        public int EnumDAdvise(out IEnumSTATDATA e) { e = null; return NoAdvise; }

        public int DragEnterTarget(IntPtr hwnd) {
            entered = hwnd;
            if (hwnd != target) reason = "Different OLE target";
            return 0;
        }
        public int DragLeaveTarget() {
            entered = IntPtr.Zero;
            return 0;
        }
        public int GiveFeedback(uint effect) {
            offered = effect;
            feedback++;
            return DefaultCursor;
        }
        public int QueryContinueDrag(bool escape, uint keys) {
            if (reason != null) return Cancel;
            if (escape || UserInput() || !AtTarget()) reason = "Pointer, input or target changed";
            else if (elapsed.ElapsedMilliseconds > 2500) reason = "OLE target did not confirm the drop";
            else if (entered == target && feedback > 0) {
                if ((offered & Copy) != 0 && reads > 0) return Drop;
                if (elapsed.ElapsedMilliseconds > 240) reason = "Target rejected the offer";
            }
            return reason == null ? 0 : Cancel;
        }

        public static object Run(Process app, int x, int y, IDataObject files) {
            IntPtr oldDpi = SetThreadDpiAwarenessContext(new IntPtr(-4));
            if (oldDpi == IntPtr.Zero) throw new Exception("Cannot establish physical coordinates");
            try {
                Marshal.ThrowExceptionForHR(OleInitialize(IntPtr.Zero));
                try { return new Probe(app, x, y, files).Perform(); }
                finally { OleUninitialize(); }
            } finally { SetThreadDpiAwarenessContext(oldDpi); }
        }

        object Perform() {
            Rect area;
            Point original, cursor;
            uint pid;
            var name = new StringBuilder(100);
            if (target == IntPtr.Zero || !IsWindowVisible(target) || IsIconic(target) || IsHungAppWindow(target)
                || GetWindowThreadProcessId(target, out pid) == 0 || pid != browser.Id
                || GetClassNameW(target, name, name.Capacity) == 0 || name.ToString() != "Zed::Window")
                throw new Exception("Expected a visible, responsive Ternlet window owned by the test PID");
            if (!GetClientRect(target, out area) || client.x < 0 || client.y < 0
                || client.x >= area.right || client.y >= area.bottom)
                throw new Exception("Point outside the client area");
            screen = client;
            if (!ClientToScreen(target, ref screen) || WindowFromPoint(screen) != target)
                throw new Exception("Point is covered or belongs to a child window. Expose Ternlet chrome first.");
            if (!GetCursorPos(out original) || UserInput())
                throw new Exception("Release pointer buttons and modifier keys before the test");
            uint seq = GetClipboardSequenceNumber(), effect;
            int hr;
            bool restored = false;
            if (!SetCursorPos(screen.x, screen.y)) throw new Exception("Cannot position cursor");
            try {
                if (!AtTarget()) throw new Exception("Target changed during hit testing");
                // Seed the STA's last-message position. OLE also uses the mouse
                // message lParam as a point, so preserve both signed coordinates.
                uint thread = GetCurrentThreadId();
                const uint seed = 0x8101;
                Message message;
                if (!PostThreadMessageW(thread, seed, IntPtr.Zero, IntPtr.Zero)
                    || !PeekMessageW(out message, new IntPtr(-1), seed, seed, 1)
                    || (short)GetMessagePos() != screen.x || (short)(GetMessagePos() >> 16) != screen.y)
                    throw new Exception("Could not confirm the starting OLE coordinates");
                var position = new IntPtr((screen.x & 0xFFFF) | (screen.y << 16));
                // Wake only this STA's OLE message loop. No SendInput, no click
                // on another window, no change to physical mouse-button state.
                elapsed.Start();
                running = true;
                using (var wake = new Timer(delegate(object state) {
                    if (running) PostThreadMessageW(thread, 0x0202, IntPtr.Zero, position);
                }, null, 60, 65)) {
                    hr = DoDragDrop(this, this, Copy, out effect);
                }
            } finally {
                running = false;
                if (GetCursorPos(out cursor) && cursor.x == screen.x && cursor.y == screen.y)
                    restored = SetCursorPos(original.x, original.y);
            }
            return new {
                copied = hr == Drop && effect == Copy && reads > 0,
                reason = reason, hresult = String.Format("0x{0:X8}", hr), effect = effect, offered = offered,
                processId = pid, hwnd = target.ToInt64(), clientX = client.x, clientY = client.y,
                screenX = screen.x, screenY = screen.y, dataReads = reads, feedbackCount = feedback,
                elapsedMs = elapsed.ElapsedMilliseconds, cursorRestored = restored,
                clipboardUnchanged = seq == GetClipboardSequenceNumber()
            };
        }
    }
}
"@
}

$payload = [Windows.Forms.DataObject]::new()
$payload.SetData([Windows.Forms.DataFormats]::FileDrop, $false, $fixtures)
[TernletOle.Probe]::CheckData($payload, $fixtures)
if ($Check) {
    [TernletOle.Probe]::CheckInterfaces()
    [pscustomobject]@{ checked = $true; format = 'CF_HDROP'; count = $fixtures.Count } | ConvertTo-Json -Compress
    return
}
try {
    $result = [TernletOle.Probe]::Run($browser, $X, $Y, $payload)
    $result | Add-Member -NotePropertyName files -NotePropertyValue $fixtures
    $result | ConvertTo-Json -Compress
    if (!$result.copied) { exit 2 }
} finally {
    $browser.Dispose()
}
