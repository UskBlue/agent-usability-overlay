using System; using System.Collections; using System.Collections.Generic; using System.Diagnostics; using System.IO; using System.Linq; using System.Reflection; using System.Runtime.InteropServices; using System.Text; using System.Threading;
// Memory: only the chat lines that count are made into text, and none is missed. Looking at the icons again and again takes no more memory.
static class RT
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
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindow(string c, string n);
    [StructLayout(LayoutKind.Sequential)] struct Msg { public IntPtr h; public uint m; public IntPtr w, l; public uint t; public int x, y; }
    [DllImport("user32.dll")] static extern int GetMessage(out Msg m, IntPtr h, uint a, uint b);
    [DllImport("user32.dll")] static extern IntPtr DispatchMessage(ref Msg m);
    const BindingFlags Hidden = BindingFlags.NonPublic | BindingFlags.Instance;
    static WP proc; static int bad; static string said = "";
    static void Is(bool ok, string n) { said += (ok ? "ok   " : "FAIL ") + n + "\r\n"; if (!ok) bad++; }

    static Process Start(string exe, string args, string dir, string desk)
    {
        var s = new SI { desktop = desk }; s.cb = Marshal.SizeOf(s); PI p;
        if (!CreateProcess(null, new StringBuilder("\"" + exe + "\" " + args), IntPtr.Zero, IntPtr.Zero, false, 0x08000000, IntPtr.Zero, dir, ref s, out p)) throw new Exception("no start " + Marshal.GetLastWin32Error());
        return Process.GetProcessById(p.pid);
    }

    static int Main(string[] a)
    {
        if (a.Length > 0 && a[0] == "claude") { Claude(); return 0; }
        if (a.Length > 0 && a[0] == "look") { Looks(); File.WriteAllText("looks.txt", said + "end"); return 0; }
        Words(); Chats();
        string exe = Process.GetCurrentProcess().MainModule.FileName, dir = Path.GetDirectoryName(exe), desk = "overlay-ram-" + Process.GetCurrentProcess().Id, o = Path.Combine(dir, "looks.txt");
        CreateDesktop(desk, IntPtr.Zero, IntPtr.Zero, 0, 0x10000000, IntPtr.Zero); File.Delete(o);
        Process c = Start(exe, "claude", dir, desk), l = Start(exe, "look", dir, desk);
        try { l.WaitForExit(60000); } finally { foreach (Process p in new[] { c, l }) try { if (!p.HasExited) p.Kill(); } catch (InvalidOperationException) { } }
        string looks = File.Exists(o) ? File.ReadAllText(o) : ""; Console.Write(said + looks.Replace("end", ""));
        if (!looks.EndsWith("end") || looks.Contains("FAIL")) { bad++; Console.WriteLine("FAIL the looks"); }
        return bad;
    }

    static void Words()
    {
        var r = new Random(5); bool same = true;
        for (int i = 0; i < 20000; i++)
        {
            string word = new string(Enumerable.Range(0, r.Next(1, 6)).Select(n => "ab\""[r.Next(3)]).ToArray()), text = new string(Enumerable.Range(0, r.Next(0, 30)).Select(n => "ab\""[r.Next(3)]).ToArray());
            int from = r.Next(text.Length + 1), to = r.Next(from, text.Length + 1);
            same &= new Reader.Word(word).IsIn(Encoding.UTF8.GetBytes(text), from, to) == text.Substring(from, to - from).Contains(word);
        }
        Is(same, "a word is found in bytes just when it is in the text");
    }

    static string Told(object tally)
    {
        Type t = tally.GetType(); var s = new List<string> { (string)t.GetField("Title").GetValue(tally), (string)t.GetField("Folder").GetValue(tally), (string)t.GetField("OwnTitle").GetValue(tally), (string)t.GetField("Project").GetValue(tally), (string)t.GetField("ProjectId").GetValue(tally), ((DateTime)t.GetField("AskedAt").GetValue(tally)).ToString("o") };
        foreach (DictionaryEntry e in (IDictionary)t.GetField("Replies").GetValue(tally)) s.Add(e.Key + "=" + e.Value);
        foreach (DictionaryEntry e in (IDictionary)t.GetField("Files").GetValue(tally)) s.Add(e.Key + "=" + e.Value);
        return string.Join("\n", s);
    }

    static void Chats()
    {
        string at = "\"cwd\":\"C:\\\\Shop\",\"timestamp\":\"2026-12-01T10:00:00Z\"", big = new string('x', 700000), jp = "\u65E5\u672C ";
        var lines = new List<string>();
        for (int i = 0; i < 300; i++)
        {
            lines.Add("{\"type\":\"user\"," + at + ",\"message\":{\"content\":\"" + jp + "ask " + i + (i == 100 ? big : "") + "\"}}");
            lines.Add("{\"type\":\"assistant\"," + at + ",\"message\":{\"id\":\"m" + i / 2 + "\",\"content\":\"" + (i == 150 ? big : jp) + "\",\"usage\":{\"input_tokens\":" + i + ",\"output_tokens\":2}}}");
            lines.Add("{\"type\":\"user\"," + at + ",\"message\":{\"content\":[{\"type\":\"tool_result\",\"content\":\"" + (i % 50 == 0 ? big : "short") + "\"}]}}");
            lines.Add("{\"type\":\"user\"," + at + ",\"message\":{\"content\":[{\"type\":\"tool_result\"}]},\"toolUseResult\":{\"type\":\"" + (i % 2 == 0 ? "create" : "update") + "\",\"filePath\":\"C:\\\\Shop\\\\" + i % 7 + ".txt\",\"structuredPatch\":[]}}");
            lines.Add("{\"type\":\"progress\",\"text\":\"\\\"type\\\":\\\"user\\\"\"}");
        }
        lines.Insert(40, "{\"type\":\"custom-title\",\"customTitle\":\"My  " + jp + "chat\"}"); lines.Insert(41, "{\"type\":\"ai-title\",\"aiTitle\":\"Own " + jp + "title\"}"); lines.Insert(41, "{\"type\":\"system\",\"systemPrompt\":[\"Where you are\\n\\nProject: \\\"Shop\\\" (id: `chan_abc1`)\"]}"); lines.Insert(41, ""); lines.Insert(42, "{\"type\":\"user\" broken");
        string file = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "long.jsonl"); File.WriteAllText(file, string.Join("\n", lines) + "\n{\"type\":\"assistant\", half", new UTF8Encoding(false));
        Type tally = typeof(Reader).GetNestedType("Tally", BindingFlags.NonPublic); object each = Activator.CreateInstance(tally, true); var reader = new Reader();
        MethodInfo count = typeof(Reader).GetMethod("CountLine", Hidden), follow = typeof(Reader).GetMethod("Follow", Hidden);
        foreach (string line in lines) if (line != "") count.Invoke(reader, new[] { each, line });
        object read = follow.Invoke(reader, new object[] { new FileInfo(file) });
        Is(Told(read) == Told(each) && Told(read).Contains("m149=") && Told(read).Contains("Own ") && Told(read).Contains("\nShop\nchan_abc1\n"), "a chat with very long lines is counted as if every line was looked at in full");
        File.AppendAllText(file, "\n" + lines[1].Replace("\"m0\"", "\"later\"") + "\n"); Is(Told(follow.Invoke(reader, new object[] { new FileInfo(file) })).Contains("later="), "and what is added later counts too");
        AppDomain.MonitoringIsEnabled = true; reader = new Reader(); follow.Invoke(reader, new object[] { new FileInfo(file) }); long was = AppDomain.CurrentDomain.MonitoringTotalAllocatedMemorySize;
        reader = new Reader(); follow.Invoke(reader, new object[] { new FileInfo(file) }); long mb = (AppDomain.CurrentDomain.MonitoringTotalAllocatedMemorySize - was) / 1048576;
        Is(mb < 25, "reading its " + new FileInfo(file).Length / 1048576 + " MB took " + mb + " MB of short-lived memory"); // Two of the long lines count, at 2 bytes a letter and as read. All six took 36.
        reader.Tidy(); reader.Tidy(); File.Delete(file);
    }

    static void Claude()
    {
        Win.RealPixels(); proc = (h, m, w, l) => m == 0x0083 && w != IntPtr.Zero ? IntPtr.Zero : DefWindowProc(h, m, w, l); var c = new WC { proc = proc, name = "Chrome_WidgetWin_1" }; RegisterClass(ref c);
        IntPtr top = CreateWindowEx(0, "Chrome_WidgetWin_1", "Test - Claude", 0x90060000, 100, 100, 1500, 700, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
        for (int i = 0; i < 8; i++) CreateWindowEx(0, "BUTTON", "Icon" + i, 0x50000000, 900 + 40 * i, 6, 32, 26, top, IntPtr.Zero, IntPtr.Zero, IntPtr.Zero);
        Msg g; while (GetMessage(out g, IntPtr.Zero, 0, 0) > 0) DispatchMessage(ref g);
    }

    static long Kb() { GC.Collect(); GC.WaitForPendingFinalizers(); GC.Collect(); Process me = Process.GetCurrentProcess(); return me.PrivateMemorySize64 / 1024; }
    static void Looks()
    {
        Win.RealPixels(); IntPtr h = IntPtr.Zero; for (int i = 0; i < 100 && h == IntPtr.Zero; i++) { Thread.Sleep(100); h = FindWindow("Chrome_WidgetWin_1", "Test - Claude"); } Thread.Sleep(500);
        Win.Rect f; Win.GetWindowRect(h, out f); Look look = null; bool still = true;
        Action<int> times = n => { for (int i = 0; i < n; i++) { if (look != null) look.LetGo(); look = Look.At(h, f, 1); still &= look.IsStill(f, 1); } };
        times(60); long a = Kb(); times(100); long b = Kb(); times(100); long more = Math.Min(b - a, Kb() - b); // The lesser of two rounds: Windows may set something up once.
        Is(look.Taken.Count == 8 && look.Names[0] == "Test" && still, "all 8 icons are seen, and seen to be still there"); look.LetGo(); Is(!look.IsStill(f, 1), "one that was let go of says nothing about them");
        Is(more < 1500, "100 more looks and checks took " + more + " KB more"); // Through .NET's own way it was over 4000 each time.
    }
}
