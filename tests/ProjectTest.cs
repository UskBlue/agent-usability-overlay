using System; using System.Collections.Generic; using System.IO; using System.Linq; using System.Reflection; using System.Windows; using System.Windows.Controls; using System.Windows.Input; using System.Windows.Media;
// The usage list by project: which project a chat is put under, the sums, and folding out.
static class ProjectT
{
    static int bad; static string home, store;
    static void Is(bool ok, string n) { Console.WriteLine((ok ? "ok   " : "FAIL ") + n); if (!ok) bad++; }
    static void Set(object o, string f, object v) { o.GetType().GetField(f, BindingFlags.Instance | BindingFlags.NonPublic).SetValue(o, v); }
    static string T(double min) { return DateTime.UtcNow.AddMinutes(min).ToString("yyyy-MM-ddTHH:mm:ss.fffZ"); }
    static string Esc(string s) { return s.Replace("\\", "\\\\").Replace("\"", "\\\"").Replace("\n", "\\n"); }
    static string Reply(string id, int n, string cwd) { return "{\"type\":\"assistant\",\"cwd\":\"" + Esc(cwd) + "\",\"message\":{\"id\":\"" + id + "\",\"content\":[],\"usage\":{\"input_tokens\":" + n + "}},\"uuid\":\"u\",\"timestamp\":\"" + T(-2) + "\"}\n"; }
    static string Where(string name, string id) { return "## Where you are\n\nProject: \"" + name + "\" (id: `" + id + "`)\nTopic: \"x\""; }
    static string Told(string name, string id) { return "{\"parentUuid\":null,\"attachment\":{\"systemPrompt\":[\"one\",\"" + Esc(Where(name, id)) + "\"]},\"type\":\"attachment\"}\n"; }
    static void Chat(string folder, string id, string text) { string d = Path.Combine(home, ".claude", "projects", folder); Directory.CreateDirectory(d); File.WriteAllText(Path.Combine(d, id + ".jsonl"), text); }
    static void App(string id, string origin, string cwd) { string d = Path.Combine(home, "local", "Claude-Data", "c", "claude-code-sessions", "a", "b"); Directory.CreateDirectory(d); File.WriteAllText(Path.Combine(d, "local_" + id + ".json"), "{\"cliSessionId\":\"" + id + "\",\"sessionId\":\"local_" + id + "\",\"title\":\"Chat " + id + "\",\"cwd\":\"" + Esc(cwd) + "\",\"originCwd\":\"" + Esc(origin) + "\"}"); }
    static IEnumerable<DependencyObject> All(DependencyObject o) { yield return o; for (int i = 0; i < VisualTreeHelper.GetChildrenCount(o); i++) foreach (var c in All(VisualTreeHelper.GetChild(o, i))) yield return c; }
    static UIElement Lay(Snapshot shot, PanelState st) { var u = Draw.Panel(shot, Theme.Current(), st); u.Measure(new Size(9999, 9999)); u.Arrange(new Rect(u.DesiredSize)); u.UpdateLayout(); return u; }
    static List<string> Words(Snapshot shot, PanelState st) { return All(Lay(shot, st)).OfType<TextBlock>().Select(t => t.Text).ToList(); }
    static void Click(Snapshot shot, PanelState st, string name)
    {
        var frame = All(Lay(shot, st)).OfType<Border>().Last(b => b.ToolTip != null && All(b).OfType<TextBlock>().Any(t => t.Text == name));
        frame.RaiseEvent(new MouseButtonEventArgs(Mouse.PrimaryDevice, 0, MouseButton.Left) { RoutedEvent = UIElement.MouseLeftButtonUpEvent });
    }

    [STAThread]
    static int Main()
    {
        home = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "home"); store = Path.Combine(home, ".claude", "plugins", "store"); Directory.CreateDirectory(store);
        // Two threads of one Claude project, in different folders. One project has a quote and a backslash in its name.
        Chat("p", "a", Told("Garden plans", "chan_1") + Reply("a1", 600, "C:\\Work")); Chat("q", "b", Told("Garden plans", "chan_1") + Reply("b1", 200, "D:\\Else"));
        Chat("p", "c", Told("My \"big\" a\\b \u00e5", "chan_2") + Reply("c1", 50, "C:\\Work"));
        // A chat of its own, that talks about another project's words.
        Chat("p", "d", "{\"type\":\"user\",\"cwd\":\"C:\\\\Work\",\"message\":{\"content\":\"" + Esc(Told("Not this", "chan_9")) + "\"},\"timestamp\":\"" + T(-3) + "\"}\n" + Reply("d1", 100, "C:\\Work"));
        Chat("p", "d2", "{\"type\":\"other\",\"text\":\"" + Esc(Told("Not this", "chan_9")) + "\"}\n" + Reply("d3", 7, "c:\\work\\"));
        // Worktrees, folders with one name, no folder.
        Chat("r", "e", Reply("e1", 30, "C:\\Shop\\.claude\\worktrees\\new-look")); App("e", "", "");
        Chat("r", "f", Reply("f1", 20, "C:\\Trees\\new-look")); App("f", "C:\\Shop", "C:\\Trees\\new-look");
        Chat("s", "g", Reply("g1", 10, "D:\\Old\\Shop")); Chat("t", "h", Reply("h1", 5, "C:\\x\\scratch-workspaces\\y\\scratch-1"));
        // At work before its first reply.
        Chat("p", "i", Told("Garden plans", "chan_1")); App("i", "C:\\Work", "C:\\Work");
        string ms = ((long)(DateTime.UtcNow - new DateTime(1970, 1, 1)).TotalMilliseconds).ToString();
        File.WriteAllText(Path.Combine(store, "usage-button-feed_x.json"), "{\"session:i\":{\"id\":\"i\",\"status\":\"busy\",\"at\":" + ms + ",\"limitsAt\":" + ms + ",\"limits\":[{\"kind\":\"five_hour\",\"percentUsed\":50,\"resetsAt\":\"" + T(60) + "\"}]}}");
        var reader = new Reader(); Set(reader, "home", home); Set(reader, "local", Path.Combine(home, "local"));
        Snapshot shot = reader.Read(); var all = shot.Projects();
        Func<string, Project> at = id => all.Single(p => p.Chats.Any(c => c.Id == id));
        Is(at("a") == at("b") && at("a").Name == "Garden plans" && at("a").Tokens == 800, "threads of one Claude project are together, whatever their folder");
        Is(at("i") == at("a") && at("a").Busy == 1, "also one at work before its first reply");
        Is(at("c").Name == "My \"big\" a\\b \u00e5", "odd signs in a project's name: " + at("c").Name);
        Is(at("d").Name == "Work" && at("d") == at("d2") && at("d").Chats.Count == 2, "other chats go by folder, and quoted words name no project: " + at("d").Name);
        Is(at("e") == at("f") && at("e").Name == "Shop (C:)" && at("g").Name == "Shop (Old)", "worktrees go with their project, folders with one name are told apart: " + at("e").Name + ", " + at("g").Name);
        Is(at("h").Name == "No project", "no folder: " + at("h").Name);
        Is(all.Sum(p => p.Chats.Count) == shot.Chats.Count && all.Sum(p => p.Tokens) == shot.Chats.Sum(c => c.Tokens) && all.Sum(p => p.TotalTokens) == 1022, "every chat is in one project, and nothing is lost: " + all.Sum(p => p.TotalTokens));
        Is(all.Select(p => p.WindowTokens).SequenceEqual(all.Select(p => p.WindowTokens).OrderByDescending(n => n)), "most used first");
        Is(at("a").Percent == 39, "800 of 1022 tokens at 50% used: " + at("a").Percent + "%");

        var many = new Snapshot(); many.Limits.Add(new Limit { Kind = "five_hour", Percent = 40 });
        for (int i = 0; i < 100; i++) many.Chats.Add(new Chat { Id = "" + i, Title = "T" + i, Color = "#4C8DF6", Project = "P", ProjectId = "P", WindowTokens = 5, WindowCost = 5, Percent = 0 });
        Is(many.Projects()[0].Percent == 40, "a hundred chats of 0.4% each make 40%: " + many.Projects()[0].Percent);
        Is(new Snapshot().Projects().Count == 0 && Words(new Snapshot(), new PanelState()).Contains("No Code chats in the last 24h"), "no chats");

        Is(Words(many, new PanelState()).Any(line => line.Contains("Cloud chats")) && !Words(new Snapshot(), new PanelState()).Any(line => line.Contains("Cloud chats")), "says that cloud chats are missing");

        var sample = (Snapshot)typeof(Reader).Assembly.GetTypes().Select(x => x.GetMethod("Sample", BindingFlags.Static | BindingFlags.NonPublic | BindingFlags.Public)).First(x => x != null).Invoke(null, null);
        Is(sample.Projects().All(p => p.Percent == p.Chats.Sum(c => c.Percent)), "the picture's projects add up: " + string.Join(" ", sample.Projects().Select(p => p.Percent)));

        // Other PCs: an older version tells no project. The same project on two PCs stays apart.
        var pcs = new Snapshot(); pcs.Pcs["B"] = pcs.Pcs["C"] = DateTime.UtcNow;
        pcs.Chats.Add(new Chat { Id = "1", Title = "one", Color = "#4C8DF6", Project = "Site", ProjectId = "C:\\Site", WindowTokens = 1 });
        pcs.Chats.Add(new Chat { Id = "2", Pc = "B", Title = "two", Color = "#4C8DF6", Project = "Site", WindowTokens = 9, IsWaiting = true });
        pcs.Chats.Add(new Chat { Id = "3", Pc = "C", Title = "three", Color = "#4C8DF6", WindowTokens = 9 });
        Is(string.Join(",", pcs.Projects().Select(p => p.Pc + ":" + p.Name)) == ":Site,B:Site,C:Chats", "this PC first, then each other one: " + string.Join(",", pcs.Projects().Select(p => p.Pc + ":" + p.Name)));
        string answer = (string)typeof(Reader).GetMethod("Answer", BindingFlags.Instance | BindingFlags.NonPublic).Invoke(reader, new object[] { shot });
        Is(answer.Contains("\"project\":\"Garden plans\"") && !answer.Contains("chan_") && !answer.Contains("Trees") && !answer.Contains(":\\\\"), "other PCs get a project's name, never its folder");
        var clean = (Dictionary<string, object>)typeof(Pcs).GetMethod("Clean", BindingFlags.Static | BindingFlags.NonPublic).Invoke(null, new object[] { new Dictionary<string, object> { { "chats", new object[] { new Dictionary<string, object> { { "id", "1" }, { "project", new string('x', 5000) } }, new Dictionary<string, object> { { "id", "2" }, { "project", 5 } } } } } });
        var told = Reader.Items(clean, "chats").Select(c => Reader.Get(c, "project")).ToList();
        Is(((string)told[0]).Length <= 301 && told[1] == null, "a name from another PC is cut, and no name is none");

        // Folding out.
        var st = new PanelState(); int changes = 0; st.Changed = delegate { changes++; };
        var w = Words(pcs, st);
        Is(!w.Contains("one") && !w.Contains("two") && w.Count(x => x == "Site") == 2 && w.Contains("1 waiting for you"), "folded at first, and still tells that a chat waits");
        Click(pcs, st, "Chats"); w = Words(pcs, st);
        Is(changes == 1 && w.Contains("three") && !w.Contains("one") && !w.Contains("two"), "a click shows that project's chats alone");
        Click(pcs, st, "Chats"); Is(!Words(pcs, st).Contains("three"), "another click hides them");
        foreach (Project p in pcs.Projects()) st.Unfolded.Add(p.Key); w = Words(pcs, st);
        Is(w.Contains("one") && w.Contains("two") && w.Contains("three") && !w.Contains("1 waiting for you"), "all can be open at once");
        var wide = new Snapshot(); wide.Chats.Add(new Chat { Id = "1", Title = "t", Color = "#4C8DF6", Project = new string('W', 200), ProjectId = "w" });
        var name = All(Lay(wide, new PanelState())).OfType<TextBlock>().First(t => t.Text.StartsWith("WWW")); var count = All(Lay(wide, new PanelState())).OfType<TextBlock>().First(t => t.Text == "1 chat");
        Is(name.ActualWidth < 200 && count.ActualWidth > 20, "a very long name is cut, its count stays: " + (int)name.ActualWidth + " and " + (int)count.ActualWidth);
        Directory.Delete(home, true);
        Console.WriteLine(bad + " failed"); return bad;
    }
}
