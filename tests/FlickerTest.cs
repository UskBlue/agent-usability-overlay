using System; using System.Collections.Generic; using System.Diagnostics; using System.IO; using System.Linq; using System.Reflection; using System.Runtime.InteropServices; using System.Text; using System.Threading; using System.Windows; using System.Windows.Controls; using System.Windows.Input; using System.Windows.Interop;
// The same overlay button pressed again and again, over a pretend Claude window, on a desktop that is never shown: does anything flicker?
static class FT
{
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct SI { public int cb; public string r, desktop, title; public int x, y, xs, ys, xc, yc, fill, flags; public short show, r2; public IntPtr r3, i, o, e; }
    [StructLayout(LayoutKind.Sequential)] struct PI { public IntPtr p, t; public int pid, tid; }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateDesktop(string n, IntPtr d, IntPtr m, int f, uint a, IntPtr s);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CreateProcess(string a, StringBuilder c, IntPtr p, IntPtr t, bool i, uint f, IntPtr e, string d, ref SI s, out PI o);
    delegate IntPtr WP(IntPtr h, uint m, IntPtr w, IntPtr l);
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct WC { public uint style; public WP proc; public int a, b; public IntPtr inst, icon, cur, br; public string menu, name; }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern ushort RegisterClass(ref WC c);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowEx(uint x, string c, string n, uint s, int l, int t, int w, int h, IntPtr p, IntPtr m, IntPtr i, IntPtr q);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr DefWindowProc(IntPtr h, uint m, IntPtr w, IntPtr l);
    [StructLayout(LayoutKind.Sequential)] struct Msg { public IntPtr h; public uint m; public IntPtr w, l; public uint t; public int x, y; }
    [DllImport("user32.dll")] static extern bool PeekMessage(out Msg m, IntPtr h, uint a, uint b, uint r);
    [DllImport("user32.dll")] static extern IntPtr DispatchMessage(ref Msg m);
    [DllImport("user32.dll")] static extern bool SetForegroundWindow(IntPtr h);
    [DllImport("user32.dll")] static extern bool AllowSetForegroundWindow(int pid);
    [DllImport("user32.dll")] static extern IntPtr SetActiveWindow(IntPtr h);
    [DllImport("user32.dll")] static extern bool PostMessage(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("winmm.dll")] static extern uint timeBeginPeriod(uint n);
    static WP proc; static string dir; static IntPtr other;

    static Process Start(string exe, string args)
    {
        var s = new SI { desktop = "overlay-test-flicker-" + Process.GetCurrentProcess().Id }; s.cb = Marshal.SizeOf(s); PI p;
        if (!CreateProcess(null, new StringBuilder("\"" + exe + "\" " + args), IntPtr.Zero, IntPtr.Zero, false, 0x08000000, IntPtr.Zero, dir, ref s, out p)) throw new Exception("no start " + Marshal.GetLastWin32Error());
        var q = Process.GetProcessById(p.pid); IntPtr keep = q.Handle; return q;
    }

    [STAThread]
    static int Main(string[] a)
    {
        string exe = Process.GetCurrentProcess().MainModule.FileName; dir = Path.GetDirectoryName(exe);
        if (a.Length == 0)
        {
            CreateDesktop("overlay-test-flicker-" + Process.GetCurrentProcess().Id, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero);
            string fake = Path.Combine(dir, "fake\\claude.exe"), o = Path.Combine(dir, "flicker.txt"); Directory.CreateDirectory(Path.GetDirectoryName(fake)); File.Copy(exe, fake, true); File.WriteAllText(o, "");
            File.WriteAllText(Path.Combine(dir, "linking-off"), "");
            Process f = Start(fake, "claude"), b = Start(exe, "bar");
            try { if (!b.WaitForExit(60000)) Console.WriteLine("took too long"); } finally { if (!f.HasExited) f.Kill(); if (!b.HasExited) b.Kill(); }
            string all = File.ReadAllText(o); Console.Write(all); return all.Contains("FAIL") || !all.Contains("ok   end") ? 1 : 0;
        }
        if (a[0] == "claude") { Claude(); return 0; }
        var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown }; var bar = new Bar();
        var t0 = new System.Windows.Threading.DispatcherTimer { Interval = TimeSpan.FromSeconds(6) };
        t0.Tick += delegate { t0.Stop(); try { Spam(bar); } catch (Exception e) { Say(false, e.ToString()); } Environment.Exit(0); }; t0.Start(); app.Run(); return 0;
    }

    static void Say(bool ok, string words) { File.AppendAllText(Path.Combine(dir, "flicker.txt"), (ok ? "ok   " : "FAIL ") + words + "\n"); }
    static void Wait(int ms) { var f = new System.Windows.Threading.DispatcherFrame(); var t = new System.Windows.Threading.DispatcherTimer { Interval = TimeSpan.FromMilliseconds(ms) }; t.Tick += delegate { t.Stop(); f.Continue = false; }; t.Start(); System.Windows.Threading.Dispatcher.PushFrame(f); }

    static void Claude()
    {
        proc = (h, m, w, l) => { if (m == 0x0083 && w != IntPtr.Zero) return IntPtr.Zero; if (m == 0x8001) { SetActiveWindow(other); SetActiveWindow(h); } return DefWindowProc(h, m, w, l); };
        var c = new WC { proc = proc, name = "Chrome_WidgetWin_1" }; RegisterClass(ref c);
        IntPtr top = CreateWindowEx(0, "Chrome_WidgetWin_1", "Test - Claude", 0x90060000, 100, 100, 1500, 700, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
        other = CreateWindowEx(0x80, "Chrome_WidgetWin_1", "", 0x90000000, -3000, -3000, 10, 10, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); SetActiveWindow(top);
        SetForegroundWindow(top); AllowSetForegroundWindow(-1);
        while (true) { Msg m; while (PeekMessage(out m, IntPtr.Zero, 0, 0, 1)) DispatchMessage(ref m); Thread.Sleep(1); }
    }

    static void Spam(Bar bar)
    {
        timeBeginPeriod(1);
        Func<string, object> get = n => typeof(Bar).GetField(n, BindingFlags.NonPublic | BindingFlags.Instance).GetValue(bar);
        IntPtr claude = (IntPtr)get("claude"); var parts = new[] { "handle", "middleHandle", "leftHandle" }.Select(n => (IntPtr)get(n)).ToArray();
        Say(claude != IntPtr.Zero && parts.All(Win.IsWindowVisible), "the overlay shows");
        var folds = new Dictionary<string, string> { { "usageSpot", "usage" }, { "walkArrow", "walk" }, { "dotSpot", "settings" } };
        foreach (string name in new[] { "usageSpot", "walkArrow", "dotSpot" })
        {
            bool isOn = true; int looks = 0, wrong = 0, under = 0, hidden = 0; var where = new HashSet<string>(); var clock = Stopwatch.StartNew(); double from = -1, longest = 0;
            var t = new Thread(() =>
            {
                Win.RealPixels();
                while (isOn)
                {
                    var order = new List<IntPtr>(); Win.EnumWindows((h, l) => { order.Add(h); return true; }, IntPtr.Zero); looks++;
                    int at = order.IndexOf(claude); bool isUnder = parts.Any(p => order.IndexOf(p) > at); if (isUnder) { under++; if (from < 0) from = clock.Elapsed.TotalMilliseconds; longest = Math.Max(longest, clock.Elapsed.TotalMilliseconds - from); } else from = -1;
                    if (!parts.All(Win.IsWindowVisible)) hidden++;
                    where.Add(string.Join(" ", parts.Select(p => { Win.Rect r; Win.GetWindowRect(p, out r); return r.L + "-" + r.R; }))); Thread.Sleep(1);
                }
            }) { Priority = ThreadPriority.Highest };
            var spot = (Border)get(name); var fold = (Fold)get(folds[name]);
            int took = 0, had = 0; Fold.Front = w => took++; t.Start();
            // Windows brings Claude to the front each time a menu with the keyboard closes. Nothing is in front on a desktop that is not shown, so that is done here.
            bool isAlone = false; Action press = () => { bool was = fold.IsOpen; if (!was) had = took; spot.RaiseEvent(new MouseButtonEventArgs(Mouse.PrimaryDevice, Environment.TickCount, MouseButton.Left) { RoutedEvent = UIElement.MouseLeftButtonUpEvent }); if (was == fold.IsOpen) wrong++; if (was && took > had) PostMessage(claude, 0x8001, IntPtr.Zero, IntPtr.Zero); };
            int late = 0; for (int i = 0; i < 20; i++) { press(); int n = took; double at = clock.Elapsed.TotalMilliseconds; Wait(90); if (took > n && clock.Elapsed.TotalMilliseconds - at > 280) late++; } // On a busy PC a press can take too long to be a quick one.
            int quick = took - late, all = took, low = 0; Wait(400); if (fold.IsOpen) { fold.Close(); Wait(300); } isAlone = true; for (int i = 0; i < 6; i++) { press(); if (fold.IsOpen) low += parts.Count(h => (Win.GetWindowLong(h, -20) & 8) == 0); Wait(450); if (fold.IsOpen) low += 100 * parts.Count(h => (Win.GetWindowLong(h, -20) & 8) == 0); }
            Wait(500); isOn = false; t.Join();
            Say(under == 0 && hidden == 0 && wrong == 0 && where.Count == 1, name + " pressed 26 times: under Claude in " + under + " of " + looks + " looks, " + longest.ToString("0") + " ms at most; hidden " + hidden + ", wrong " + wrong + ", places " + where.Count + ", not on top " + low);
            Say(quick == 0 && took - all == 3, name + ": the menu took the keyboard " + quick + " times in 20 quick presses, " + (took - all) + " times in 3 slow openings");
            Say(!parts.Any(h => (Win.GetWindowLong(h, -20) & 8) != 0), name + ": the buttons are not left on top of other apps");
        }
        // Clicks that come whether or not the overlay keeps up, as from a real mouse: they may not pile up and go on after the last one.
        foreach (bool isSlow in new[] { false, true }) foreach (string name in folds.Keys)
        {
            var spot = (Border)get(name); var fold = (Fold)get(folds[name]); var lags = new List<double>(); var clock = Stopwatch.StartNew(); double last = 0, longest = 0; int turns = 0, count = isSlow ? 40 : 41; bool isOn = true;
            var win = (Window)typeof(Fold).GetField("win", BindingFlags.NonPublic | BindingFlags.Instance).GetValue(fold); double turned = 0; DependencyPropertyChangedEventHandler onTurn = delegate { turns++; turned = clock.Elapsed.TotalMilliseconds; }; win.IsVisibleChanged += onTurn;
            var draws = typeof(Fold).GetField("draw", BindingFlags.NonPublic | BindingFlags.Instance); var draw = (Func<UIElement>)draws.GetValue(fold); if (isSlow) draws.SetValue(fold, (Func<UIElement>)(() => { Thread.Sleep(150); return draw(); })); Wait(300);
            var clicks = new Thread(() => { for (int i = 0; i < count; i++) { int when = Environment.TickCount; double at = last = clock.Elapsed.TotalMilliseconds; bar.Dispatcher.BeginInvoke((Action)delegate { lags.Add(clock.Elapsed.TotalMilliseconds - at); double from = clock.Elapsed.TotalMilliseconds; spot.RaiseEvent(new MouseButtonEventArgs(Mouse.PrimaryDevice, when, MouseButton.Left) { RoutedEvent = UIElement.MouseLeftButtonUpEvent }); longest = Math.Max(longest, clock.Elapsed.TotalMilliseconds - from); }, System.Windows.Threading.DispatcherPriority.Input); Thread.Sleep(50); } isOn = false; });
            double cpu = Process.GetCurrentProcess().TotalProcessorTime.TotalMilliseconds; clicks.Start(); while (isOn || lags.Count < count || clock.Elapsed.TotalMilliseconds - Math.Max(last, turned) < 600) Wait(5);
            double after = turned - last; cpu = Process.GetCurrentProcess().TotalProcessorTime.TotalMilliseconds - cpu; win.IsVisibleChanged -= onTurn; bool isOpen = fold.IsOpen; fold.Close(); draws.SetValue(fold, draw); Wait(100);
            Say((isSlow || turns >= 25) && after < (isSlow ? 700 : 150) && isOpen == !isSlow, name + (isSlow ? ", slow to open," : "") + " clicked " + count + " times, 20 a second: a click waits " + lags.Average().ToString("0") + " ms, " + lags.Max().ToString("0") + " at most, takes " + longest.ToString("0") + " at most; opened and closed " + turns + " times; done " + after.ToString("0") + " ms after the last; " + (isOpen ? "open" : "closed") + " at the end; " + cpu.ToString("0") + " ms of processor time");
        }
        // At the pace of a person in a hurry every click does something, at once.
        foreach (string name in folds.Keys)
        {
            var spot = (Border)get(name); var fold = (Fold)get(folds[name]); int dead = 0;
            for (int i = 0; i < 12; i++) { bool was = fold.IsOpen; spot.RaiseEvent(new MouseButtonEventArgs(Mouse.PrimaryDevice, Environment.TickCount, MouseButton.Left) { RoutedEvent = UIElement.MouseLeftButtonUpEvent }); Wait(20); if (fold.IsOpen == was) dead++; Wait(130); }
            fold.Close(); Wait(100); Say(dead == 0, name + " clicked every 150 ms: " + dead + " of 12 clicks did nothing");
        }
        // Another menu while one is open: only the last one stays.
        foreach (int ms in new[] { 90, 450 }) { ((Fold)get("usage")).Toggle(); Wait(ms); ((Fold)get("settings")).Toggle(); Wait(450); Say(!((Fold)get("usage")).IsOpen && ((Fold)get("settings")).IsOpen, "another menu opened after " + ms + " ms: the first one closes"); ((Fold)get("settings")).Close(); Wait(100); }
        // Other words on a button: the row is in its new place as soon as it has its new width.
        var say = typeof(Bar).GetMethod("SaySave", BindingFlags.NonPublic | BindingFlags.Instance); Func<int> mid = () => { Win.Rect r = Win.RealRect(parts[1]); return (r.L + r.R) / 2; }; Func<int> wide = () => { Win.Rect r = Win.RealRect(parts[1]); return r.R - r.L; };
        Wait(500); int before = mid(), width = wide(); say.Invoke(bar, new object[] { "A good deal longer", false }); int moved = Math.Abs(mid() - before), wider = wide() - width; say.Invoke(bar, new object[] { "", false });
        Say(wider > 10 && moved < 3 && Math.Abs(mid() - before) < 3 && wide() == width, "other words on a button: " + wider + " px wider, " + moved + " px off its place");
        Say(true, "end");
    }
}
