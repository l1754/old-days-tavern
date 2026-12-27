// Embedded in both Windows QA hosts at freeze time. An inactive desktop may
// list input indicator windows before the real Tauri window for the same PID.
using System;
using System.Runtime.InteropServices;
using System.Text;

public static class NativeQaWindow
{
    private delegate bool Visitor(IntPtr hwnd, IntPtr context);
    [DllImport("user32.dll")] private static extern bool EnumWindows(Visitor callback, IntPtr context);
    [DllImport("user32.dll")] private static extern uint GetWindowThreadProcessId(IntPtr hwnd, out uint pid);
    [DllImport("user32.dll")] private static extern bool IsWindowVisible(IntPtr hwnd);
    [DllImport("user32.dll")] private static extern bool IsWindowEnabled(IntPtr hwnd);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int GetClassName(IntPtr hwnd, StringBuilder text, int limit);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern int GetWindowText(IntPtr hwnd, StringBuilder text, int limit);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)]
    private static extern bool PostMessage(IntPtr hwnd, uint message, IntPtr wp, IntPtr lp);

    public const string Title = "旧日酒馆";

    private static bool Matches(IntPtr hwnd, uint pid)
    {
        uint owner;
        if (GetWindowThreadProcessId(hwnd, out owner) == 0 || owner != pid || !IsWindowVisible(hwnd))
            return false;
        var text = new StringBuilder(256);
        if (GetClassName(hwnd, text, text.Capacity) == 0 || text.ToString() != "Tauri Window")
            return false;
        text.Clear();
        return GetWindowText(hwnd, text, text.Capacity) > 0 && text.ToString() == Title;
    }

    public static IntPtr Find(uint pid)
    {
        if (pid == 0) throw new ArgumentOutOfRangeException("pid");
        var result = IntPtr.Zero;
        int count = 0;
        bool complete = EnumWindows(delegate(IntPtr hwnd, IntPtr unused) {
            if (Matches(hwnd, pid))
            {
                result = hwnd;
                count++;
            }
            return true;
        }, IntPtr.Zero);
        if (!complete || count > 1) throw new InvalidOperationException("Cannot identify unique game window");
        return result; // Boot can retry while the window has not yet been created.
    }

    // The host holds the verified process handle and independently waits for exit.
    public static bool Close(uint pid)
    {
        const uint WM_CLOSE = 0x0010;
        var hwnd = Find(pid);
        return hwnd != IntPtr.Zero && IsWindowEnabled(hwnd) && Matches(hwnd, pid)
            && PostMessage(hwnd, WM_CLOSE, IntPtr.Zero, IntPtr.Zero);
    }
}
