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
        var s = new SI { desktop = "overlay-test-window-" + Process.GetCurrentProcess().Id }; s.cb = Marshal.SizeOf(s); PI p;
        if (!CreateProcess(null, new StringBuilder("\"" + exe + "\" " + args), IntPtr.Zero, IntPtr.Zero, false, 0x08000000, IntPtr.Zero, dir, ref s, out p)) throw new Exception("no start " + Marshal.GetLastWin32Error());
        q = Process.GetProcessById(p.pid); IntPtr keep = q.Handle;
    }

    [STAThread]
    static int Main(string[] a)
    {
        string exe = Process.GetCurrentProcess().MainModule.FileName, dir = Path.GetDirectoryName(exe);
        if (a.Length == 0)
        {
            CreateDesktop("overlay-test-window-" + Process.GetCurrentProcess().Id, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero);
            string fake = Path.Combine(dir, "fake\\claude.exe"), o = Path.Combine(dir, "follow.txt"); Directory.CreateDirectory(Path.GetDirectoryName(fake)); File.Copy(exe, fake, true); File.WriteAllText(o, "");
            File.WriteAllText(Path.Combine(dir, "linking-off"), "");
            Process f, b; Start(exe, "bar", dir, out b); Start(fake, "claude " + b.Id + " \"" + o + "\"", dir, out f);
            try { if (!f.WaitForExit(95000)) Console.WriteLine("took too long"); } finally { if (!f.HasExited) f.Kill(); if (!b.HasExited) { b.Kill(); } else Console.WriteLine("overlay ended by itself " + b.ExitCode); }
            string all = File.ReadAllText(o) + File.ReadAllText(Path.Combine(dir, "speed.txt")); Console.Write(all);
            return all.Contains("FAIL") || !all.Contains("ok   end") || !all.Contains("moved") ? 1 : 0;
        }
        if (a[0] == "bar") {
            var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown }; var bar = new Bar(); string o = Path.Combine(dir, "speed.txt"); File.WriteAllText(o, "");
            var t0 = new System.Windows.Threading.DispatcherTimer { Interval = TimeSpan.FromSeconds(34) };
            t0.Tick += delegate { t0.Stop(); Speed(bar, o); File.WriteAllText(Path.Combine(dir, "tried"), ""); }; t0.Start(); app.Run(); return 0; }
        log = new StreamWriter(a[2]) { AutoFlush = true };
        try { Claude(int.Parse(a[1])); } catch (Exception e) { log.WriteLine(e); }
        return 0;
    }

    static void Wait(int ms) { var f = new System.Windows.Threading.DispatcherFrame(); var t = new System.Windows.Threading.DispatcherTimer { Interval = TimeSpan.FromMilliseconds(ms) }; t.Tick += delegate { t.Stop(); f.Continue = false; }; t.Start(); System.Windows.Threading.Dispatcher.PushFrame(f); }
    static void Speed(Bar bar, string o)
    {
        var me = Process.GetCurrentProcess(); var frames = new List<double>(); var clock = Stopwatch.StartNew(); EventHandler tick = delegate { frames.Add(clock.Elapsed.TotalMilliseconds); };
        int looks = Watch.Looks; double idle = me.TotalProcessorTime.TotalMilliseconds; Wait(4000); me.Refresh(); idle = (me.TotalProcessorTime.TotalMilliseconds - idle) / 40;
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
        // Nothing touches the icons here: the small check does, but for a whole look each 12 seconds.
        double quiet = clock.Elapsed.TotalSeconds; looks = Watch.Looks - looks; File.AppendAllText(o, (looks <= quiet / 12 + 1 ? "ok   " : "FAIL ") + looks + " whole looks in " + quiet.ToString("0") + " quiet seconds\n");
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
        Func<int> seen = () => new[] { "handle", "middleHandle", "leftHandle" }.Count(n => Win.IsWindowVisible((IntPtr)get(n)) && at(n).T > -3000);
        ((Fold)get("usage")).Toggle(false); Wait(200); Snap.Pretend = () => true; Wait(600); say(seen() == 0 && !((Fold)get("usage")).IsOpen, "in the snap bar: the overlay and its menus are out of sight");
        Snap.Pretend = () => false; Wait(600); say(seen() == 3 && all() == before, "let go: the overlay is back in its place");
        // How long it takes, until drawn: again and again, as in a drag in and out of the bar.
        var place = typeof(Bar).GetMethod("Place", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance); double[] took = { 0, 0 };
        for (int i = 0; i < 20; i++) { bool isIn = i % 2 == 0; Snap.Pretend = () => isIn; double from = clock.Elapsed.TotalMilliseconds; place.Invoke(bar, null); bar.Dispatcher.Invoke((Action)delegate { }, System.Windows.Threading.DispatcherPriority.Loaded); took[i % 2] += (clock.Elapsed.TotalMilliseconds - from) / 10; if (seen() != (isIn ? 0 : 3)) took[i % 2] += 1000; Wait(40); }
        say(took[0] < 8 && took[1] < 8, "in and out of the bar 10 times: gone in " + took[0].ToString("0.0") + " ms, back in " + took[1].ToString("0.0") + " ms"); Snap.Pretend = null;
        // There is no new version to start here, so an update that goes on says so in Sync. Meanwhile, the words of a second press are not wiped by the first one's clock.
        var own = System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance;
        Action<string, object> put = (n, v) => typeof(Bar).GetField(n, own).SetValue(bar, v); Action<string, bool> sayOwn = (words, isLast) => typeof(Bar).GetMethod("SayOwn", own).Invoke(bar, new object[] { words, isLast });
        sayOwn("Sent to Claude", true); var hands = (MenuState)get("menu"); put("syncSays", "Updating..."); ((Fold)get("walk")).Toggle(false); Wait(100);
        typeof(Bar).GetMethod("Restart", own, null, Type.EmptyTypes, null).Invoke(bar, null); Wait(1200); sayOwn("Sending...", false);
        bool isKept = (string)get("syncSays") == "Updating..." && ((Fold)get("walk")).IsOpen;
        hands.Editing = new OwnButton(); hands.Draft = new OwnButton { Name = "half" }; ((Fold)get("walk")).Close(); Wait(1200);
        isKept &= (string)get("syncSays") == "Updating..."; hands.Editing = null; Wait(1800);
        say(isKept && (string)get("syncSays") == "Close and open me", "an update waits for an open menu and a half made button, then goes on"); put("syncSays", "");
        say((string)get("ownSays") == "Sending...", "a second press keeps its words"); sayOwn("", false);
        put("newSays", "Writing..."); bool isHeld = bar.HoldsUp; put("newSays", ""); say(isHeld && !bar.HoldsUp, "holds up a log off only while files are written");
        // Sync with another project's link: the choice shows in the open menu, nothing is written before it, and only what is on after it.
        string shop = Path.Combine(Path.GetDirectoryName(o), "Shop"); Directory.CreateDirectory(shop); int fetched = 0;
        Bar.Fetch = q => { fetched++; var m = new MemoryStream(); using (var z = new System.IO.Compression.ZipArchive(m, System.IO.Compression.ZipArchiveMode.Create, true)) foreach (string f in new[] { "x/index.html", "x/.claude/skills/deploy/SKILL.md" }) using (var s = z.CreateEntry(f).Open()) s.WriteByte(65); return m.ToArray(); };
        Action here = () => put("shot", new Snapshot { Chats = { new Chat { Title = "Shop", Color = "#4C8DF6", Folder = shop, IsOpen = true } } }); Func<string[]> came = () => Directory.GetFiles(shop, "*", SearchOption.AllDirectories);
        var sync = (Sync)get("sync"); var sheet = (Fold)get("syncMenu"); hands.IsOnPcs = false; put("syncSays", ""); here(); sync.SetUrl(shop, "https://github.com/someone/shop");
        sheet.Toggle(false); hands.RunSync(false, shop); Wait(700); here();
        say(sheet.IsOpen && hands.HasChoice(shop, "https://github.com/someone/shop") && came().Length == 0 && (string)get("syncSays") == "", "another project's link: Sync asks what to take and writes nothing");
        hands.Parts.First(x => x.IsForClaude).IsTaken = false; hands.Chosen(shop, "https://github.com/someone/shop"); Wait(1200);
        say(came().Length == 1 && hands.Parts == null && hands.Synced != null && hands.Synced.New == 1, "then takes what is on, without the skills"); sheet.Close(); put("syncSays", "");
        here(); hands.PickParts(shop); Wait(700); here(); say(hands.Parts != null && !hands.Parts[0].IsTaken && !sheet.IsOpen && fetched == 3, "\"Choose parts\" asks again, with the choice as it was, and does not open over other programs"); hands.Parts = null; put("syncSays", "");
        // Too narrow for all words: they come back once own buttons are gone, also when something was said meanwhile.
        Func<bool> bare = () => { hands.Changed(); place.Invoke(bar, null); Wait(60); place.Invoke(bar, null); return (bool)get("isCompact"); }; bool[] was = new bool[4];
        for (int i = 0; i < 4; i += 2)
        {
            for (int k = 0; k < 3; k++) hands.Choices.Own.Add(new OwnButton { Name = "A rather long name " + k, Text = "x" }); was[i] = bare();
            if (i == 2) sayOwn("Sending...", false); hands.Choices.Own.Clear(); if (i == 2) { bare(); sayOwn("", false); } was[i + 1] = bare();
        }
        say(was[0] && !was[1] && was[2] && !was[3], "own buttons taken away: the words of the others come back, " + string.Join(" ", was));
        say(((Window)get("left")).ContextMenu != null, "the dots can close the overlay too");
        // A real drag, in and out of the bar again and again: milliseconds, the pointer's place, and 1 where Windows was seen to draw the window small.
        int[] drag = { 0,100,0, 83,330,0, 174,300,0, 248,155,0, 329,70,0, 403,25,0, 642,20,0, 730,0,0, 797,0,0, 855,0,0, 920,0,0, 980,5,0, 1047,20,0, 1123,55,1, 1179,70,1, 1246,75,1, 1372,70,1, 1430,70,1, 1497,70,1, 1570,65,1, 1628,65,1, 1880,70,1, 1964,105,1, 2040,215,0, 2097,245,0, 2162,250,0, 2220,255,0, 2597,250,0, 2678,240,0, 2753,100,0, 2830,30,0, 2916,10,0, 2982,0,0, 3041,0,0, 3170,0,0, 3248,5,0, 3314,50,1, 3373,70,1, 3438,80,1, 3522,85,1, 3645,80,1, 4479,85,1, 4550,110,1, 4615,140,0, 4688,170,0, 4754,185,0, 5188,180,0, 5255,175,0, 5313,155,0, 5382,25,0, 5440,0,0, 5509,0,0, 5572,0,0, 5629,0,0, 5697,0,0, 5755,15,0, 5824,95,1, 5882,135,0, 5946,135,0, 6071,130,0, 6143,115,0, 6215,95,1, 6273,90,1, 6340,90,0, 6654,95,0, 6713,100,0, 9331,120,1, 9399,140,0, 9470,140,0, 9537,135,0, 9596,120,0, 9722,125,0, 9846,130,0, 9911,135,0, 10047,110,0, 10113,50,1, 10181,35,1, 10313,35,0, 10379,40,0, 10437,45,0, 10505,55,0, 10578,60,0, 10704,65,0, 10763,70,0, 10820,80,0, 10887,85,0, 10946,90,0, 11071,95,0, 11140,170,0, 11207,215,0, 11337,200,0, 11404,155,0, 11462,120,0, 11531,100,1, 11607,95,1, 11746,100,1, 11823,110,1, 11882,115,0, 12003,120,0, 12129,115,0, 12198,100,1, 12256,85,1, 12323,80,1, 12379,85,1, 12446,90,1, 12504,95,1, 12571,100,1, 12629,105,1, 12699,120,0, 12771,130,0, 12895,125,0, 12964,95,1, 13040,80,1, 13228,85,1, 14236,90,1, 15862,95,1 };
        var snap = new SnapBar(); int small = 0, missed = 0, normal = 0, gone = 0;
        for (int i = 0; i < drag.Length; i += 3) { bool hides = snap.Hides(drag[i + 1], drag[i]); if (drag[i + 2] == 1) { small++; if (!hides) missed++; } else if (drag[i + 1] >= 125) { normal++; if (hides) gone++; } }
        say(small > 30 && missed == 0 && normal > 20 && gone == 0, "a recorded drag in and out of the snap bar: small " + small + " times, missed " + missed + "; below the bar " + normal + " times, gone " + gone);
        snap = new SnapBar(); say(!snap.Hides(30, 0) && !snap.Hides(100, 100) && snap.Hides(3, 200) && snap.Hides(100, 300) && !snap.Hides(200, 400) && snap.Hides(100, 700) && !snap.Hides(200, 800) && !snap.Hides(210, 1500) && !snap.Hides(100, 1600), "stays for a normal drag, and once the bar has gone up again");
        var low = new Win.Rect { L = 200, T = 300, R = 1400, B = 1100 };
        say(Snap.IsAtEdge(203, 400, low, 0, 1) && Snap.IsAtEdge(700, 303, low, 0, 1) && !Snap.IsAtEdge(700, 320, low, 0, 1) && !Snap.IsAtEdge(700, 2, new Win.Rect { L = 0, T = 0, R = 1400, B = 800 }, 0, 1), "tells a resize from a drag");
        // Where the pointer goes, on screens one above the other; 1 where the overlay must be gone.
        Func<int, int[], string> moved = (grab, ys) =>
        {
            Snap.LetGo(); string got = "";
            for (int i = 0; i < ys.Length; i++) got += Snap.Step(new Snap.Point { X = 700, Y = ys[i] }, new IntPtr(ys[i] < 0 ? 1 : 2), ys[i] < 0 ? -1080 : 0, new Win.Rect { L = 200, R = 1400, T = ys[i] - grab, B = ys[i] - grab + 800 }, 1, i * 60) ? "1" : "0";
            Snap.LetGo(); return got;
        };
        say(moved(22, new[] { 500, 200, 50, -50, -200, -370, -450 }) == "0000000" && moved(22, new[] { -600, -300, -100, -30, 130, 300 }) == "000000", "stays while Claude is moved between screens above each other");
        say(moved(22, new[] { 22, 10, 0, 0, 30, 55, 80, 100, 130 }) == "000001110" && moved(22, new[] { 5, 5, 5 }) == "000", "grabbed near the top of the screen and moved up: gone on the snap bar, not at a click");
        me.Refresh(); long mb = me.PrivateMemorySize64 / 1048576;
        File.AppendAllText(o, (mb < 100 ? "ok   " : "FAIL ") + "uses " + mb + " MB of memory after all menus were open, " + idle.ToString("0.0") + "% of a core when idle\nok   end\n");
    }

    static void Say(bool ok, string words) { log.WriteLine((ok ? "ok   " : "FAIL ") + words); }

    static void Pump(double ms) { var w = Stopwatch.StartNew(); do { Msg m; while (PeekMessage(out m, IntPtr.Zero, 0, 0, 1)) DispatchMessage(ref m); Thread.Sleep(1); } while (w.Elapsed.TotalMilliseconds < ms); }
    /// <summary>Beside this thread, which has to answer meanwhile, as Claude does.</summary>
    static T Aside<T>(Func<T> act) { T got = default(T); Exception bad = null; var t = new Thread(() => { Win.RealPixels(); try { got = act(); } catch (Exception e) { bad = e; } }); t.Start(); while (t.IsAlive) Pump(5); if (bad != null) throw bad; return got; }
    static void Icons(int wide) { for (int i = 0; i < 2; i++) if (right[i] != IntPtr.Zero) Win.SetWindowPos(right[i], IntPtr.Zero, wide - 138 - 44 * (i + 1), 6, 32, 26, 0x14); }

    static void Claude(int bar)
    {
        timeBeginPeriod(1); Win.RealPixels();
        proc = (h, m, w, l) => { if (m == 0x0083 && w != IntPtr.Zero) return IntPtr.Zero; if (m == 0x0005) Icons((int)(l.ToInt64() & 0xFFFF)); return DefWindowProc(h, m, w, l); }; // No frame, as in the app.
        var c = new WC { proc = proc, name = "Chrome_WidgetWin_1" }; RegisterClass(ref c);
        top = CreateWindowEx(0, "Chrome_WidgetWin_1", "Test - Claude", 0x90060000, 100, 100, 1500, 700, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
        CreateWindowEx(0, "BUTTON", "Chat", 0x50000000, 60, 6, 60, 26, top, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
        for (int i = 0; i < 2; i++) right[i] = CreateWindowEx(0, "BUTTON", "Icon" + i, 0x50000000, 1500 - 138 - 44 * (i + 1), 6, 32, 26, top, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
        IntPtr late = CreateWindowEx(0, "BUTTON", "Late", 0x40000000, 700, 6, 100, 26, top, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero); // Not shown yet.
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
        // An icon that comes by itself, without a click or another name: the overlay makes room.
        Win.Rect at; Win.GetWindowRect(late, out at); Func<bool> isCovered = () => wins.Any(h => { Win.Rect r; Win.GetWindowRect(h, out r); return r.T > -3000 && r.L < at.R && r.R > at.L; });
        bool wasCovered = isCovered(); var since = Stopwatch.StartNew(); Win.SetWindowPos(late, IntPtr.Zero, 0, 0, 0, 0, 0x57); while (isCovered() && since.ElapsedMilliseconds < 6000) Pump(20);
        Say(wasCovered && !isCovered(), "an icon that comes by itself is free after " + since.ElapsedMilliseconds + " ms");
        // The small check tells every change of the icons, and nothing else.
        Func<Look> look = () => { Win.Rect f; Win.GetWindowRect(top, out f); return Look.At(top, f, 1); }; Func<Look, bool> still = l => { Win.Rect f; Win.GetWindowRect(top, out f); return l.IsStill(f, 1); };
        Look seen = Aside(look); bool same = Aside(() => still(seen)); Win.SetWindowPos(top, IntPtr.Zero, 130, 120, 0, 0, 0x15); bool moved = Aside(() => still(seen));
        Win.SetWindowPos(late, IntPtr.Zero, 720, 6, 0, 0, 0x15); bool other = Aside(() => still(seen)); Win.SetWindowPos(late, IntPtr.Zero, 0, 0, 0, 0, 0x97); bool gone = Aside(() => still(seen)); seen = Aside(look); bool again = Aside(() => still(seen)); Win.SetWindowPos(late, IntPtr.Zero, 700, 6, 0, 0, 0x55); bool come = Aside(() => still(seen)); Win.SetWindowPos(late, IntPtr.Zero, 0, 0, 0, 0, 0x97);
        Say(same && moved && again && !other && !gone && !come && !new Look().IsStill(at, 1), "the small check: the same " + same + moved + again + ", changed " + !other + !gone + !come); Pump(4500);
        // Moved, not resized. From where the small check left the window, the first step would be a jump of 25 px back.
        Win.SetWindowPos(top, IntPtr.Zero, 100, 100, 0, 0, 0x15); Pump(300);
        Run(wins, "moved   ", i => Win.SetWindowPos(top, IntPtr.Zero, 100 + i * 5, 100 + i * 2, 0, 0, 0x15));
        for (int i = 0; i < 104 && !File.Exists("tried"); i++) Pump(500); // Meanwhile the overlay tries its own menus.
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
