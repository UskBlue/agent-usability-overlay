using System; using System.Diagnostics; using System.IO; using System.Reflection; using System.Runtime.InteropServices; using System.Text; using System.Windows; using System.Windows.Controls; using System.Windows.Interop; using System.Windows.Media; using System.Windows.Threading;
/// <summary>Tells Windows it is a web page with this address, as the pages inside the Claude window do.</summary>
class Page : Canvas
{
    public string Address;
    public Page(string address, params int[] icons) { Address = address; foreach (int x in icons) { var b = new Button { Content = "icon", Width = 32, Height = 26 }; SetLeft(b, x); SetTop(b, 8); Children.Add(b); } }
    protected override System.Windows.Automation.Peers.AutomationPeer OnCreateAutomationPeer() { return new Peer(this); }
    class Peer : System.Windows.Automation.Peers.FrameworkElementAutomationPeer, System.Windows.Automation.Provider.IValueProvider
    {
        public Peer(Page p) : base(p) { }
        protected override System.Windows.Automation.Peers.AutomationControlType GetAutomationControlTypeCore() { return System.Windows.Automation.Peers.AutomationControlType.Document; }
        protected override string GetNameCore() { return "page"; }
        public override object GetPattern(System.Windows.Automation.Peers.PatternInterface p) { return p == System.Windows.Automation.Peers.PatternInterface.Value ? this : base.GetPattern(p); }
        public bool IsReadOnly { get { return true; } } public string Value { get { return ((Page)Owner).Address; } } public void SetValue(string v) { }
    }
}

// Runs on a desktop of its own that is never shown, so nothing appears on the person's screen.
static class F3
{
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct SI { public int cb; public string r, desktop, title; public int x, y, xs, ys, xc, yc, fill, flags; public short show, r2; public IntPtr r3, i, o, e; }
    [StructLayout(LayoutKind.Sequential)] struct PI { public IntPtr p, t; public int pid, tid; }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateDesktop(string n, IntPtr d, IntPtr m, int f, uint a, IntPtr s);
    [DllImport("user32.dll")] static extern bool CloseDesktop(IntPtr h);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode, SetLastError = true)] static extern bool CreateProcess(string a, StringBuilder c, IntPtr p, IntPtr t, bool i, uint f, IntPtr e, string d, ref SI s, out PI o);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern bool SetWindowText(IntPtr h, string s);
    delegate IntPtr WP(IntPtr h, uint m, IntPtr w, IntPtr l);
    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode)] struct WC { public uint style; public WP proc; public int a, b; public IntPtr inst, icon, cur, br; public string menu, name; }
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern ushort RegisterClass(ref WC c);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr CreateWindowEx(uint x, string c, string n, uint s, int l, int t, int w, int h, IntPtr p, IntPtr m, IntPtr i, IntPtr q);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr DefWindowProc(IntPtr h, uint m, IntPtr w, IntPtr l);
    [DllImport("user32.dll")] static extern bool ShowWindow(IntPtr h, int n);
    static StreamWriter log; static int bad;
    static void Say(string s) { log.WriteLine(s); log.Flush(); }
    static void Is(bool ok, string n) { Say((ok ? "ok   " : "FAIL ") + n); if (!ok) bad++; }
    static void Pump(int ms) { var f = new DispatcherFrame(); var t = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(ms) }; t.Tick += delegate { t.Stop(); f.Continue = false; }; t.Start(); Dispatcher.PushFrame(f); }
    static Win.Rect R(IntPtr h) { Win.Rect r; Win.GetWindowRect(h, out r); return r; }

    [STAThread]
    static int Main(string[] a)
    {
        string exe = Process.GetCurrentProcess().MainModule.FileName, dir = Path.GetDirectoryName(exe);
        if (a.Length == 0)
        {
            int all = 0;
            IntPtr d = CreateDesktop("overlay-test-fold-" + Process.GetCurrentProcess().Id, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero);
            if (d == IntPtr.Zero) { Console.WriteLine("no desktop"); return 1; }
            foreach (string part in new[] { "throw", "fold", "win", "look", "scroll" })
            {
                string o = Path.Combine(dir, "out-" + part + ".txt"), run = exe;
                File.WriteAllText(o, "");
                var s = new SI { desktop = "overlay-test-fold-" + Process.GetCurrentProcess().Id }; s.cb = Marshal.SizeOf(s); PI p;
                if (part == "win") { run = Path.Combine(dir, "fake\\claude.exe"); Directory.CreateDirectory(Path.GetDirectoryName(run)); File.Copy(exe, run, true); }
                if (!CreateProcess(null, new StringBuilder("\"" + run + "\" " + part + " \"" + o + "\""), IntPtr.Zero, IntPtr.Zero, false, 0x08000000, IntPtr.Zero, dir, ref s, out p)) { Console.WriteLine("no start " + Marshal.GetLastWin32Error()); return 1; }
                var q = Process.GetProcessById(p.pid); IntPtr keep = q.Handle;
                if (!q.WaitForExit(20000)) { q.Kill(); Console.WriteLine(part + ": took too long"); all = 1; } else { Console.WriteLine(part + ": ended with " + q.ExitCode); all |= q.ExitCode; }
                Console.Write(File.ReadAllText(o));
            }
            CloseDesktop(d);
            return all;
        }
        log = new StreamWriter(a[1]);
        if (a[0] == "throw") return Throw();
        if (a[0] == "hung") { var hc = new WC { proc = wp, name = "HungOne" }; RegisterClass(ref hc); CreateWindowEx(0, "HungOne", "hung", 0x10CF0000, 100, 100, 800, 600, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); System.Threading.Thread.Sleep(14000); return 0; }
        try { if (a[0] == "fold") Folds(); else if (a[0] == "win") Wins(); else if (a[0] == "scroll") { Scrolls(); Pages(); } else Looks(a[1]); } catch (Exception e) { Is(false, e.ToString()); }
        return bad;
    }

    // The pattern as it was: a mistake in a WinEvent callback, with the same net as Main.
    static int Throw()
    {
        var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown }; int caught = 0;
        app.DispatcherUnhandledException += (s, e) => { caught++; e.Handled = true; };
        AppDomain.CurrentDomain.UnhandledException += (s, e) => { Say("     the program ends: the net did not catch it (caught " + caught + ")"); Environment.Exit(0); };
        var w = new HwndSource(new HwndSourceParameters("x") { WindowStyle = 0, Width = 10, Height = 10 });
        int calls = 0;
        Win.EventProc p = (k, ev, h, o, c, t, tm) => { if (o == 0) { calls++; throw new InvalidOperationException("test"); } };
        Win.SetWinEventHook(0x800C, 0x800C, IntPtr.Zero, p, (uint)Process.GetCurrentProcess().Id, 0, 0);
        var go = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(200) }; go.Tick += delegate { go.Stop(); SetWindowText(w.Handle, "y"); }; go.Start();
        var end = new DispatcherTimer { Interval = TimeSpan.FromSeconds(2) }; end.Tick += delegate { Say("     still running, callback threw " + calls + ", net caught " + caught); app.Shutdown(); }; end.Start();
        app.Run(); GC.KeepAlive(p); return 0;
    }

    static object Field(object o, string n) { return o.GetType().GetField(n, BindingFlags.NonPublic | BindingFlags.Instance).GetValue(o); }
    static void Folds()
    {
        var anchor = new Border { Width = 60, Height = 26, Background = Brushes.Red };
        Window bar = Bar.Bare(); bar.ShowActivated = false; bar.Content = anchor; bar.Show();
        IntPtr b = new WindowInteropHelper(bar).Handle;
        double tall = 300;
        Action<int, int> put = (x, y) => { Win.SetWindowPos(b, IntPtr.Zero, x, y, 0, 0, 0x15); Pump(50); };
        int sw = (int)SystemParameters.PrimaryScreenWidth, sh = (int)SystemParameters.PrimaryScreenHeight;
        foreach (bool right in new[] { true, false })
        {
            var f = new Fold("t", anchor, right, () => new Border { Width = 420, Height = tall, Background = Brushes.Blue }, delegate { });
            var win = (Window)Field(f, "win"); var m = new Win.Rect();
            Action<string, int, int> see = (n, x, y) =>
            {
                put(x, y); f.Toggle(); Pump(100); m = R(new WindowInteropHelper(win).Handle);
                Is(m.L >= 0 && m.T >= 0 && m.R <= sw && m.B <= sh, (right ? "right" : "left") + "-edge menu, " + n + ": " + m.L + "," + m.T + "," + m.R + "," + m.B + " on " + sw + "x" + sh);
                f.Close(); Pump(30);
            };
            see("middle", 900, 10);
            Is(m.T == 40 && (right ? m.R == 960 : m.L == 900) && m.R - m.L == 420 && m.B - m.T == 300, "  hangs right under the button, its own size");
            see("button at the left", 5, 10); see("button at the right", sw - 70, 10); see("window low on the screen", 900, sh - 60);
            tall = 3000; see("3000 tall", 900, 10); tall = 300;
            put(-4000, -4000); f.Toggle(); Pump(50); Is(!f.IsOpen, "  no room for the button: does not open out of sight"); f.Close();
            put(900, 10); f.Toggle(); Pump(50); Is(f.IsOpen, "  opens again after that; active " + win.IsActive); f.Close(); Pump(50);
            var t = typeof(Fold).GetMethod("Toggle");
            if (t.GetParameters().Length == 1)
            {
                var other = new Window { Width = 200, Height = 100, Left = 100, Top = 500, ShowInTaskbar = false }; other.Show(); other.Activate(); Pump(100);
                bool had = other.IsActive;
                t.Invoke(f, new object[] { false }); Pump(100);
                Is(f.IsOpen && !win.IsActive && other.IsActive == had, "  opened by itself: does not take the keyboard (other window active before: " + had + ")");
                f.Redraw(); f.Follow(); f.Close(); other.Close(); Pump(50);
            }
        }
        var lost = new Fold("t", new Border(), true, () => new Border { Width = 10, Height = 10 }, delegate { });
        bool threw = false; try { lost.Toggle(); } catch (InvalidOperationException) { threw = true; }
        Is(!threw && !lost.IsOpen, "button that is nowhere: no error, nothing opens");
    }

    // A title bar with two icons, and a chat that scrolls behind it: only the icons count, however far it is scrolled.
    static void Scrolls()
    {
        var chat = new StackPanel(); for (int i = 0; i < 60; i++) chat.Children.Add(new Button { Content = "message " + i, Height = 30, Width = 120 + i * 3, Margin = new Thickness(0, 0, 0, 9) });
        var view = new ScrollViewer { Content = chat, VerticalScrollBarVisibility = ScrollBarVisibility.Hidden };
        var bar = new Canvas { Height = 44, VerticalAlignment = VerticalAlignment.Top };
        foreach (int x in new[] { 60, 600 }) { var b = new Button { Content = "icon", Width = 32, Height = 26 }; Canvas.SetLeft(b, x); Canvas.SetTop(b, 8); bar.Children.Add(b); }
        var all = new Grid(); all.Children.Add(view); all.Children.Add(bar);
        var w = new Window { WindowStyle = WindowStyle.None, ResizeMode = ResizeMode.NoResize, ShowActivated = false, Width = 900, Height = 500, Left = 50, Top = 50, Content = all }; w.Show(); Pump(300);
        IntPtr h = new WindowInteropHelper(w).Handle; Win.Rect frame = R(h); double scale = Win.GetDpiForWindow(h) / 96.0; string first = null; int other = 0;
        for (int y = 0; y < 400; y += 13)
        {
            view.ScrollToVerticalOffset(y); Pump(20); Look look = null;
            var t = new System.Threading.Thread(() => look = Look.At(h, frame, scale)); t.Start(); while (t.IsAlive) Pump(5);
            string s = string.Join(",", look.Taken.ConvertAll(p => p.L + "-" + p.R)); if (first == null) { first = s; Is(look.Taken.Count == 2, "the two icons count, the chat behind them does not: " + s); } else if (s != first) { if (other++ == 0) Say("     scrolled " + y + ": " + s); }
        }
        Is(other == 0, "the same icons however far the chat is scrolled (" + other + " times others)");
    }

    // The built-in browser keeps its pages in the same window, also hidden ones: their buttons are not in the title bar.
    static void Pages()
    {
        Func<Page[], string> look = pages =>
        {
            var all = new Grid(); foreach (Page p in pages) all.Children.Add(p);
            var w = new Window { WindowStyle = WindowStyle.None, ResizeMode = ResizeMode.NoResize, ShowActivated = false, Width = 900, Height = 500, Left = 50, Top = 50, Content = all }; w.Show(); Pump(200);
            IntPtr h = new WindowInteropHelper(w).Handle; Win.Rect frame = R(h); double scale = Win.GetDpiForWindow(h) / 96.0; Look l = null;
            var t = new System.Threading.Thread(() => l = Look.At(h, frame, scale)); t.Start(); while (t.IsAlive) Pump(5); w.Close();
            return l.IsRead + " " + string.Join(",", l.Taken.ConvertAll(s => s.L + "-" + s.R));
        };
        // Claude's sidebar ends in a line that runs up through the title bar.
        Func<double, double, string> line = (width, height) =>
        {
            var all = new Grid(); all.Children.Add(new Page("https://claude.ai/epitaxy/x", 60, 600));
            if (width > 0) all.Children.Add(new GroupBox { Width = width, Height = height, HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top });
            var w = new Window { WindowStyle = WindowStyle.None, ResizeMode = ResizeMode.NoResize, ShowActivated = false, Width = 900, Height = 500, Left = 50, Top = 50, Content = all }; w.Show(); Pump(200);
            IntPtr h = new WindowInteropHelper(w).Handle; Win.Rect frame = R(h); double scale = Win.GetDpiForWindow(h) / 96.0; Look l = null;
            var t = new System.Threading.Thread(() => l = Look.At(h, frame, scale)); t.Start(); while (t.IsAlive) Pump(5); w.Close();
            return l.Line == null ? "none" : Math.Round(l.Line.Value.R / scale) + ", " + l.Taken.Count + " icons";
        };
        Is(line(288, 500) == "288, 2 icons", "the sidebar's line is found: " + line(288, 500));
        Is(line(0, 0) == "none" && line(288, 40) == "none" && line(900, 500) == "none", "no line without a sidebar, or for something short or as wide as the window");
        Func<string, Page> small = a => new Page(a, 200, 300) { Width = 500, Height = 300, HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Top };
        string app = "https://claude.ai/epitaxy/x", one = look(new[] { new Page(app, 60, 600) });
        Is(one == "True 60-92,600-632", "Claude's own page: its icons count: " + one);
        Is(look(new[] { new Page("", 60, 600) }) == one, "also when it does not tell its address");
        Is(look(new[] { new Page(app, 60, 600), small("https://example.com/x") }) == one, "a small page of the built-in browser on top does not");
        Is(look(new[] { new Page(app, 60, 600), new Page("https://example.com/x", 200, 300) }) == one, "nor one as big as the window");
        Is(look(new[] { new Page(app, 60, 600), small("https://claude.ai/share/x") }) == one, "nor a small one from claude.ai");
    }

    static void Looks(string o)
    {
        var random = new Random(3); int wrong = 0, placed = 0;
        for (int i = 0; i < 100000; i++)
        {
            var taken = new System.Collections.Generic.List<Span>(); for (int k = random.Next(8); k > 0; k--) { int l = random.Next(1400); taken.Add(new Span(l, l + random.Next(1, 200))); }
            int from = random.Next(400), to = random.Next(1500), width = random.Next(500); int? at = Span.Fit(taken, from, to, width, random.Next(-200, 1600), 8);
            if (at == null) continue; placed++;
            foreach (Span s in taken) if (at.Value < s.R && at.Value + width > s.L) wrong++;
            if (at.Value < from || at.Value + width > to) wrong++;
        }
        Is(wrong == 0, "100000 made-up title bars, also narrower than nothing: " + placed + " places, none over an icon or past an edge");
        var si = new SI(); si.cb = Marshal.SizeOf(si); PI p;
        string exe = Process.GetCurrentProcess().MainModule.FileName;
        CreateProcess(null, new StringBuilder("\"" + exe + "\" hung \"" + o + ".hung\""), IntPtr.Zero, IntPtr.Zero, false, 0x08000000, IntPtr.Zero, Path.GetDirectoryName(exe), ref si, out p);
        System.Threading.Thread.Sleep(1500);
        IntPtr hung = IntPtr.Zero; Win.EnumWindows((h, l) => { var n = new StringBuilder(60); Win.GetClassName(h, n, 60); if (n.ToString() == "HungOne") hung = h; return hung == IntPtr.Zero; }, IntPtr.Zero);
        Is(hung != IntPtr.Zero, "a window that does not answer");
        var w = Stopwatch.StartNew(); int told = 0; long first = 0; var watch = new Watch(l => { told++; if (first == 0) first = w.ElapsedMilliseconds; });
        watch.Target = hung; w.Stop(); long asked = w.ElapsedMilliseconds; w.Start();
        for (int i = 0; i < 5; i++) { watch.Soon(); System.Threading.Thread.Sleep(100); }
        var t2 = Stopwatch.StartNew(); Win.Rect r; int v; Win.IsWindowVisible(hung); Win.IsIconic(hung); Win.DwmGetWindowAttribute(hung, 9, out r, 16); Win.DwmGetWindowAttribute(hung, 14, out v, 4); Win.GetDpiForWindow(hung); Win.GetWindow(hung, 3); Win.FindClaude();
        Is(asked < 50 && t2.ElapsedMilliseconds < 100, "the overlay's own thread does not wait for it: " + t2.ElapsedMilliseconds + " ms");
        System.Threading.Thread.Sleep(13500); Say("     first look at it came after " + first + " ms, told " + told);
        watch.Target = new IntPtr(0x7FFFFFF0); System.Threading.Thread.Sleep(300); watch.Target = IntPtr.Zero; System.Threading.Thread.Sleep(300);
        Is(true, "window gone, no window: the watch goes on");
    }

    static WP wp = (h, m, w, l) => DefWindowProc(h, m, w, l);
    static IntPtr Make(string n) { return CreateWindowEx(0, "Chrome_WidgetWin_1", n, 0x10CF0000, 100, 100, 800, 600, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); }
    static void Wins()
    {
        var c = new WC { proc = wp, name = "Chrome_WidgetWin_1" }; RegisterClass(ref c);
        IntPtr one = Make("one"), two = Make("two"); Pump(50);
        Is(two != IntPtr.Zero && Win.FindClaude() == two, "two windows: the front one");
        ShowWindow(two, 7); Win.SetWindowPos(two, IntPtr.Zero, 0, 0, 0, 0, 0x13); Pump(300);
        Is(Win.IsIconic(two) && Win.FindClaude() == one, "front one minimized: the other one");
        ShowWindow(one, 7); Pump(300); IntPtr f = Win.FindClaude(); Is(f == one || f == two, "both minimized: still found, so the overlay does not close"); ShowWindow(one, 4); Pump(300);
        var put = typeof(Bar).GetMethod("Put", BindingFlags.NonPublic | BindingFlags.Static);
        Window w = Bar.Bare(); w.ShowActivated = false; w.Content = new Border { Width = 50, Height = 26 }; w.Show(); IntPtr h = new WindowInteropHelper(w).Handle;
        IntPtr other = Make("other app"); Pump(50);
        Func<string> order = () => { var o = new StringBuilder(); IntPtr q = Win.GetWindow(one, 0); while (q != IntPtr.Zero) { var cn = new StringBuilder(60); Win.GetClassName(q, cn, 60); o.Append(q == one ? "CLAUDE" : q == h ? "OVERLAY" : q == other ? "OTHER" : q == two ? "two" : cn.ToString().Split('[')[0]).Append(Win.IsWindowVisible(q) ? "" : "(hidden)").Append((Win.GetWindowLong(q, -20) & 8) != 0 ? "(top)" : "").Append(" > "); q = Win.GetWindow(q, 2); } return o.ToString(); };
        Say("     " + order());
        bool moved = (bool)put.Invoke(null, new object[] { h, one, 300, 120 }); var r = R(h);
        Say("     moved " + moved + " " + r.L + "," + r.T + " " + order());
        Is(moved && r.L == 300 && r.T == 120 && order().Contains("OTHER > ") && order().IndexOf("OTHER") < order().IndexOf("OVERLAY") && order().IndexOf("OVERLAY") < order().IndexOf("CLAUDE"), "sits directly over Claude, under the other app");
        Is(!(bool)put.Invoke(null, new object[] { h, one, 300, 120 }), "nothing to do the second time");
        var before = order(); put.Invoke(null, new object[] { h, one, 300, 120 }); Is(before == order(), "second time changes no order");
        int redone = 0; ((HwndSource)PresentationSource.FromVisual(w)).AddHook((IntPtr x, int msg, IntPtr wp2, IntPtr lp2, ref bool done) => { if (msg == 0x46) redone++; return IntPtr.Zero; });
        put.Invoke(null, new object[] { h, one, 300, 120 }); Is(redone == 0, "and moves nothing for no reason (" + redone + ")");
        Win.SetWindowPos(one, IntPtr.Zero, 0, 0, 0, 0, 0x13); Say("     Claude in front: " + order());
        put.Invoke(null, new object[] { h, one, 300, 120 }); Say("     after: " + order()); Is(order().IndexOf("OVERLAY") < order().IndexOf("CLAUDE"), "Claude comes to the front: overlay over it again");
        int moves = 0, names = 0; uint pid; Win.GetWindowThreadProcessId(one, out pid);
        Win.EventProc e = (k, ev, x, o, ch, t, tm) => { if (o == 0 && x == one) { if (ev == 0x800B) moves++; else names++; } };
        Win.SetWinEventHook(0x800B, 0x800C, IntPtr.Zero, e, pid, 0, 0); Win.SetWindowPos(one, IntPtr.Zero, 150, 150, 0, 0, 0x15); SetWindowText(one, "new"); Pump(200);
        Is(moves > 0 && names > 0, "hook on Claude's process alone hears moves (" + moves + ") and names (" + names + ")"); GC.KeepAlive(e);
    }
}
