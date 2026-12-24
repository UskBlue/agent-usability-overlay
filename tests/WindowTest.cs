using System; using System.Collections.Generic; using System.Diagnostics; using System.IO; using System.Linq; using System.Runtime.InteropServices; using System.Text; using System.Threading; using System.Windows; using System.Windows.Interop;
// A pretend Claude window and the real overlay, on a desktop that is never shown: does it follow a resize, do the menus open fast, how much memory does it use?
static class WT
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
    [DllImport("winmm.dll")] static extern uint timeBeginPeriod(uint n);
    static WP proc; static IntPtr[] right = new IntPtr[2]; static IntPtr top;
    static StreamWriter log;

    static void Start(string exe, string args, string dir, out Process q)
    {
        var s = new SI { desktop = "overlay-test-window" }; s.cb = Marshal.SizeOf(s); PI p;
        if (!CreateProcess(null, new StringBuilder("\"" + exe + "\" " + args), IntPtr.Zero, IntPtr.Zero, false, 0x08000000, IntPtr.Zero, dir, ref s, out p)) throw new Exception("no start " + Marshal.GetLastWin32Error());
        q = Process.GetProcessById(p.pid); IntPtr keep = q.Handle;
    }

    [STAThread]
    static int Main(string[] a)
    {
        string exe = Process.GetCurrentProcess().MainModule.FileName, dir = Path.GetDirectoryName(exe);
        if (a.Length == 0)
        {
            CreateDesktop("overlay-test-window", IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero);
            string fake = Path.Combine(dir, "fake\\claude.exe"), o = Path.Combine(dir, "follow.txt"); Directory.CreateDirectory(Path.GetDirectoryName(fake)); File.Copy(exe, fake, true); File.WriteAllText(o, "");
            File.WriteAllText(Path.Combine(dir, "linking-off"), "");
            Process f, b; Start(exe, "bar", dir, out b); Start(fake, "claude " + b.Id + " \"" + o + "\"", dir, out f);
            try { if (!f.WaitForExit(74000)) Console.WriteLine("took too long"); } finally { if (!f.HasExited) f.Kill(); if (!b.HasExited) { b.Kill(); } else Console.WriteLine("overlay ended by itself " + b.ExitCode); }
            string all = File.ReadAllText(o) + File.ReadAllText(Path.Combine(dir, "speed.txt")); Console.Write(all);
            return all.Contains("FAIL") || !all.Contains("ok   end") || !all.Contains("moved") ? 1 : 0;
        }
        if (a[0] == "bar") {
            var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown }; var bar = new Bar(); string o = Path.Combine(dir, "speed.txt"); File.WriteAllText(o, "");
            var t0 = new System.Windows.Threading.DispatcherTimer { Interval = TimeSpan.FromSeconds(24) };
            t0.Tick += delegate { t0.Stop(); Speed(bar, o); File.WriteAllText(Path.Combine(dir, "tried"), ""); }; t0.Start(); app.Run(); return 0; }
        log = new StreamWriter(a[2]) { AutoFlush = true };
        try { Claude(int.Parse(a[1])); } catch (Exception e) { log.WriteLine(e); }
        return 0;
    }

    static void Wait(int ms) { var f = new System.Windows.Threading.DispatcherFrame(); var t = new System.Windows.Threading.DispatcherTimer { Interval = TimeSpan.FromMilliseconds(ms) }; t.Tick += delegate { t.Stop(); f.Continue = false; }; t.Start(); System.Windows.Threading.Dispatcher.PushFrame(f); }
    static void Speed(Bar bar, string o)
    {
        var me = Process.GetCurrentProcess(); var frames = new List<double>(); var clock = Stopwatch.StartNew(); EventHandler tick = delegate { frames.Add(clock.Elapsed.TotalMilliseconds); };
        double idle = me.TotalProcessorTime.TotalMilliseconds; Wait(4000); me.Refresh(); idle = (me.TotalProcessorTime.TotalMilliseconds - idle) / 40;
        foreach (string name in new[] { "usage", "walk", "fresh", "my", "syncMenu", "logistics", "settings" })
        {
            var fold = (Fold)typeof(Bar).GetField(name, System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance).GetValue(bar);
            var open = new List<double>(); int n = 0;
            for (int i = 0; i < 4; i++)
            {
                frames.Clear(); double from = clock.Elapsed.TotalMilliseconds; System.Windows.Media.CompositionTarget.Rendering += tick;
                fold.Toggle(false); bool isOpen = fold.IsOpen; bar.Dispatcher.Invoke((Action)delegate { }, System.Windows.Threading.DispatcherPriority.Loaded); open.Add(clock.Elapsed.TotalMilliseconds - from);
                Wait(350); System.Windows.Media.CompositionTarget.Rendering -= tick; n += frames.Count;
                if (!isOpen) File.AppendAllText(o, "FAIL " + name + " did not open\n"); fold.Close(); Wait(60);
            }
            var view = (System.Windows.Controls.ScrollViewer)typeof(Fold).GetField("view", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance).GetValue(fold);
            double later = open.Skip(1).Min();
            File.AppendAllText(o, (open[0] < 600 && later < 150 && view.Content == null ? "ok   " : "FAIL ") + name + " opens in " + open[0].ToString("0") + " ms, later " + later.ToString("0") + " ms, " + n / 4 + " frames, and keeps nothing once closed\n");
        }
        // Everything hidden: the dots stay, the menus hang there, and all comes back as it was.
        Func<string, object> get = n => typeof(Bar).GetField(n, System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance).GetValue(bar);
        var menu = (MenuState)get("menu"); Func<string, Win.Rect> at = n => { Win.Rect r; Win.GetWindowRect((IntPtr)get(n), out r); return r; };
        Func<string> all = () => string.Join(" ", new[] { "handle", "middleHandle", "leftHandle" }.Select(n => { var r = at(n); return r.L + "," + r.T + "," + r.R; })); Action<bool, string> say = (ok, words) => File.AppendAllText(o, (ok ? "ok   " : "FAIL ") + words + "\n");
        string before = all(); int wideLeft = at("leftHandle").R - at("leftHandle").L;
        foreach (string part in Choices.Parts) { menu.Choices.Hidden.Add(part); menu.PartsChanged(); Wait(60); } Wait(600);
        say(at("handle").T == -4000 && at("middleHandle").T == -4000 && at("leftHandle").T > 0 && at("leftHandle").R - at("leftHandle").L < wideLeft - 20, "all hidden: only the three dots are left");
        foreach (string n in new[] { "settings", "usage", "walk", "syncMenu" }) { var f = (Fold)get(n); f.Toggle(false); Wait(600); var win = (Window)f.GetType().GetField("win", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance).GetValue(f); Win.Rect r; Win.GetWindowRect(new WindowInteropHelper(win).Handle, out r);
            say(f.IsOpen && r.T >= at("leftHandle").T && r.T < at("leftHandle").B + 20 && Math.Abs(r.L - at("leftHandle").L) < 12, n + " opens at the dots while its button is hidden"); f.Close(); Wait(60); }
        // Clicked as a person would: on a switch, and beside it on the same row. Each click counts once.
        Func<string, System.Windows.Controls.Border> find = tag => { var todo = new Stack<object>(); todo.Push(Menus.SettingsMenu(menu, Theme.Current())); System.Windows.Controls.Border hit = null; while (todo.Count > 0) { var e = todo.Pop() as DependencyObject; if (e == null) continue; var b = e as System.Windows.Controls.Border; if (b != null && tag.Equals(b.Tag)) hit = b; foreach (object k in LogicalTreeHelper.GetChildren(e)) todo.Push(k); } return hit; };
        Action<UIElement> click = e => e.RaiseEvent(new System.Windows.Input.MouseButtonEventArgs(System.Windows.Input.Mouse.PrimaryDevice, 0, System.Windows.Input.MouseButton.Left) { RoutedEvent = UIElement.MouseLeftButtonUpEvent });
        var knob = find("off"); click(knob); int once = menu.Choices.Hidden.Count; click(find("on")); int back = menu.Choices.Hidden.Count; click((UIElement)((FrameworkElement)knob.Parent).Parent);
        say(once == Choices.Parts.Length - 1 && back == Choices.Parts.Length && menu.Choices.Hidden.Count == Choices.Parts.Length - 1, "a switch turns on and off, and so does its row");
        foreach (string part in Choices.Parts) if (menu.Choices.Shows(part)) menu.Choices.Hidden.Add(part);
        menu.Choices.Hidden.Remove("Save point"); menu.PartsChanged(); Wait(600); say(at("middleHandle").T > 0 && at("handle").T == -4000, "one shown again: only its part comes back");
        menu.Choices.Hidden.Clear(); menu.PartsChanged(); Wait(600); say(all() == before, "all shown again: just as before");
        // Dragged into Windows' snap bar: nothing of the overlay may float there, and it comes back as it was.
        Func<int> seen = () => new[] { "handle", "middleHandle", "leftHandle" }.Count(n => Win.IsWindowVisible((IntPtr)get(n)));
        ((Fold)get("usage")).Toggle(false); Wait(200); Snap.Pretend = () => true; Wait(600); say(seen() == 0 && !((Fold)get("usage")).IsOpen, "in the snap bar: the overlay and its menus are out of sight");
        Snap.Pretend = () => false; Wait(600); say(seen() == 3 && all() == before, "let go: the overlay is back in its place"); Snap.Pretend = null;
        var w = new Win.Rect { L = 200, T = 0, R = 1400, B = 800 }; var low = new Win.Rect { L = 200, T = 300, R = 1400, B = 1100 };
        say(Snap.Hides(700, 12, w, 0, false, 1) && Snap.Hides(700, 100, w, 0, true, 1) && Snap.Hides(700, -1428, new Win.Rect { L = 200, T = -1440, R = 1400, B = -500 }, -1440, false, 1), "hides at the top of the screen and until the pointer is below the snap bar, also on a screen above");
        say(!Snap.Hides(700, 320, low, 0, false, 1) && !Snap.Hides(700, 320, low, 0, true, 1) && !Snap.Hides(700, 100, w, 0, false, 1) && !Snap.Hides(203, 400, low, 0, true, 1) && !Snap.Hides(1398, 20, w, 0, false, 1) && !Snap.Hides(700, 303, low, 0, true, 1), "stays for a normal drag and while resizing");
        me.Refresh(); long mb = me.PrivateMemorySize64 / 1048576;
        File.AppendAllText(o, (mb < 100 ? "ok   " : "FAIL ") + "uses " + mb + " MB of memory after all menus were open, " + idle.ToString("0.0") + "% of a core when idle\nok   end\n");
    }

    static void Say(bool ok, string words) { log.WriteLine((ok ? "ok   " : "FAIL ") + words); }

    static void Pump(double ms) { var w = Stopwatch.StartNew(); do { Msg m; while (PeekMessage(out m, IntPtr.Zero, 0, 0, 1)) DispatchMessage(ref m); Thread.Sleep(1); } while (w.Elapsed.TotalMilliseconds < ms); }
    static void Icons(int wide) { for (int i = 0; i < 2; i++) if (right[i] != IntPtr.Zero) Win.SetWindowPos(right[i], IntPtr.Zero, wide - 138 - 44 * (i + 1), 6, 32, 26, 0x14); }

    static void Claude(int bar)
    {
        timeBeginPeriod(1); Win.RealPixels();
        proc = (h, m, w, l) => { if (m == 0x0083 && w != IntPtr.Zero) return IntPtr.Zero; if (m == 0x0005) Icons((int)(l.ToInt64() & 0xFFFF)); return DefWindowProc(h, m, w, l); }; // No frame, as in the app.
        var c = new WC { proc = proc, name = "Chrome_WidgetWin_1" }; RegisterClass(ref c);
        top = CreateWindowEx(0, "Chrome_WidgetWin_1", "Test - Claude", 0x90060000, 100, 100, 1500, 700, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
        CreateWindowEx(0, "BUTTON", "Chat", 0x50000000, 60, 6, 60, 26, top, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
        for (int i = 0; i < 2; i++) right[i] = CreateWindowEx(0, "BUTTON", "Icon" + i, 0x50000000, 1500 - 138 - 44 * (i + 1), 6, 32, 26, top, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
        Pump(5000);
        var wins = new List<IntPtr>();
        Win.EnumWindows((h, l) => { uint pid; Win.GetWindowThreadProcessId(h, out pid); Win.Rect r; Win.GetWindowRect(h, out r); if (pid == bar && Win.IsWindowVisible(h) && r.R - r.L > 20 && r.T > -3000) wins.Add(h); return true; }, IntPtr.Zero);
        Say(wins.Count == 3, "all three parts of the overlay show");
        if (wins.Count == 0) return;
        Resize(wins, 1500, 1100); Resize(wins, 1100, 1500); Resize(wins, 1500, 1250);
        // Smaller and smaller: the words go first, then whole parts, but nothing may ever lie over something else.
        foreach (int wide in new[] { 1500, 1200, 1050, 900, 800, 700, 600, 1500 })
        {
            Win.SetWindowPos(top, IntPtr.Zero, 0, 0, wide, 700, 0x16); Pump(900); Win.Rect f; Win.GetWindowRect(top, out f);
            var parts = new List<Win.Rect>(); foreach (IntPtr h in wins) { Win.Rect r; Win.GetWindowRect(h, out r); if (r.T > -3000) parts.Add(r); } parts = parts.OrderBy(r => r.L).ToList();
            bool isFine = true; for (int i = 0; i < parts.Count; i++) if (parts[i].L < f.L + 120 || parts[i].R > f.R - 138 || parts[i].R > f.R - 138 - 88 && parts[i].L < f.R - 138 - 12 || i > 0 && parts[i].L < parts[i - 1].R) isFine = false;
            Say(isFine && (wide < 1500 || parts.Count == 3), "window " + wide + " wide: " + string.Join(" ", parts.Select(r => (r.L - f.L) + "-" + (r.R - f.L))) + ", nothing over anything");
        }
        // Moved, not resized.
        Run(wins, "moved   ", i => Win.SetWindowPos(top, IntPtr.Zero, 100 + i * 5, 100 + i * 2, 0, 0, 0x15));
        for (int i = 0; i < 90 && !File.Exists("tried"); i++) Pump(500); // Meanwhile the overlay tries its own menus.
    }

    static void Resize(List<IntPtr> wins, int from, int to) { Run(wins, from + " to " + to, i => Win.SetWindowPos(top, IntPtr.Zero, 0, 0, from + (to - from) * i / 60, 700, 0x16)); }

    static void Run(List<IntPtr> wins, string name, Action<int> step)
    {
        var seen = new List<KeyValuePair<double, int[]>>(); bool isOn = true; var clock = Stopwatch.StartNew();
        var t = new Thread(() => { Win.RealPixels(); while (isOn) { Win.Rect r; Win.GetWindowRect(top, out r); var x = new List<int> { r.R, r.L }; foreach (IntPtr h in wins) { Win.GetWindowRect(h, out r); x.Add(r.L); x.Add(r.R); } seen.Add(new KeyValuePair<double, int[]>(clock.Elapsed.TotalMilliseconds, x.ToArray())); Thread.Sleep(1); } }) { Priority = ThreadPriority.Highest };
        t.Start();
        for (int i = 1; i <= 60; i++) { step(i); Pump(15); }
        double end = clock.Elapsed.TotalMilliseconds; Pump(700); isOn = false; t.Join();
        int[] last = seen.Last().Value; double settled = end;
        foreach (var s in seen) if (s.Key > end && !s.Value.SequenceEqual(last)) settled = s.Key;
        // The usage button hangs at the right edge: how far is it from its place there, while the window changes?
        int u = Enumerable.Range(0, wins.Count).OrderByDescending(i => last[3 + 2 * i]).First(); int rest = last[0] - last[3 + 2 * u];
        var off = seen.Where(s => s.Key < end).Select(s => Math.Abs(s.Value[0] - s.Value[3 + 2 * u] - rest)).ToList();
        int covered = seen.Count(s => { int l = s.Value[0] - 138 - 88, r = s.Value[0] - 138 - 12; return Enumerable.Range(0, wins.Count).Any(i => s.Value[2 + 2 * i] < r && s.Value[3 + 2 * i] > l); });
        Say(off.Average() < 15 && covered == 0 && settled - end < 150, name + ": " + off.Average().ToString("0") + " px off on average, " + off.Max() + " at most, in place " + (settled - end).ToString("0") + " ms after, over Claude's icons " + covered + " times");
    }
}
