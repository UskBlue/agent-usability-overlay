using System; using System.Collections.Generic; using System.IO; using System.IO.Compression; using System.Linq; using System.Text; using System.Windows; using System.Windows.Controls; using System.Windows.Input; using System.Windows.Media;
// Choosing what Sync takes from a project that is not the overlay's own.
static class PartsTest
{
    static int bad;
    static void Is(bool ok, string n) { Console.WriteLine((ok ? "ok   " : "FAIL ") + n); if (!ok) bad++; }
    static byte[] Zip(params string[] files)
    {
        var m = new MemoryStream();
        using (var z = new ZipArchive(m, ZipArchiveMode.Create, true)) foreach (string f in files) using (var s = z.CreateEntry("shop-main/" + f.Split('=')[0]).Open()) { var b = Encoding.UTF8.GetBytes(f.Contains("=") ? f.Split('=')[1] : f); s.Write(b, 0, b.Length); }
        return m.ToArray();
    }
    static IEnumerable<DependencyObject> All(DependencyObject o) { yield return o; foreach (object c in LogicalTreeHelper.GetChildren(o)) if (c is DependencyObject) foreach (var d in All((DependencyObject)c)) yield return d; }
    static string Text(TextBlock t) { return t.Inlines.Count == 0 ? t.Text : string.Concat(t.Inlines.OfType<System.Windows.Documents.Run>().Select(r => r.Text)); }
    static string Words(UIElement e) { return string.Join("\n", All(e).OfType<TextBlock>().Select(Text)); }
    static void Click(UIElement e) { e.RaiseEvent(new MouseButtonEventArgs(Mouse.PrimaryDevice, 0, MouseButton.Left) { RoutedEvent = UIElement.MouseLeftButtonUpEvent }); }
    static Border Holding(UIElement all, string words) { return All(all).OfType<Border>().Last(b => All(b).OfType<TextBlock>().Any(t => Text(t).StartsWith(words)) && b.Cursor == Cursors.Hand); }

    [STAThread]
    static int Main(string[] a)
    {
        string dir = a[0], set = Path.Combine(dir, "sync.json"), p = Path.Combine(dir, "Shop") + "\\", name;
        Directory.CreateDirectory(p);
        Func<string, bool> has = f => File.Exists(p + f.Replace('/', '\\'));
        Func<string, string> r = f => File.ReadAllText(p + f.Replace('/', '\\'));

        var kinds = new Dictionary<string, string> { { ".claude/skills/deploy/SKILL.md", ".claude/skills" }, { "sub/.CLAUDE/Skills/x/a.py", ".claude/skills" }, { ".claude/agents/check.md", ".claude/agents" }, { ".claude/commands/go.md", ".claude/commands" }, { ".claude/skills/x/CLAUDE.md", ".claude/skills" },
            { "CLAUDE.md", "CLAUDE.md" }, { "docs/agents.md", "CLAUDE.md" }, { ".claude/rules/a.md", "CLAUDE.md" }, { ".claude/output-styles/x.md", ".claude" }, { ".claude-plugin/plugin.json", ".claude" }, { "src/a/b.js", "src/" }, { "skills/x.md", "skills/" }, { "index.html", "" }, { "MYCLAUDE.md", "" } };
        foreach (var k in kinds) { string got = Sync.PartOf(k.Key, out name); if (got != k.Value) Is(false, k.Key + " is part of " + got); }
        Is(Sync.PartOf(".claude/agents/check.md", out name) != "" && name == "check", "files are sorted into parts");

        var sync = new Sync(set);
        sync.SetUrl(p, "https://github.com/someone/shop");
        byte[] v1 = Zip("index.html=1", "src/a.js=1", "docs/x.txt=1", "CLAUDE.md=1", ".claude/skills/deploy/SKILL.md=1", ".claude/skills/tidy/SKILL.md=1", ".claude/commands/go.md=1", ".claude/settings.json={}", ".mcp.json={}");
        var o = sync.Run(p, false, q => v1, true);
        Is(o.Ask != null && string.Join("|", o.Ask.Select(x => x.Key + ":" + x.Files)) == ".claude/skills:2|.claude/commands:1|CLAUDE.md:1|docs/:1|src/:1|:1", "a new link: asks first, with all its parts");
        Is(!Directory.EnumerateFileSystemEntries(p).Any() && SavePoint.List(p).Count == 0, "and has written nothing");
        Is(o.Ask.All(x => x.IsTaken == (x.Key != ".claude/skills" && x.Key != ".claude/commands") && !x.IsNew) && sync.LeftOut(p) == null, "skills and commands start off, the rest on, none counts as chosen");
        Is(new Sync(set).Run(p, false, q => v1, true).Ask != null, "closed without choosing: asks again");
        foreach (var x in o.Ask) x.IsTaken = x.Key != ".claude/skills" && x.Key != "docs/";
        sync.Choose(p, o.Ask);
        sync = new Sync(set);
        o = sync.Run(p, false, q => v1, true);
        Is(o.Ask == null && o.New == 4 && has("index.html") && has("src/a.js") && has("CLAUDE.md") && has(".claude/commands/go.md"), "what is on arrives, and the choice is remembered");
        Is(!has("docs/x.txt") && !Directory.Exists(p + ".claude\\skills") && !has(".claude/settings.json") && !has(".mcp.json"), "what is off stays out, and settings always do");
        Is(sync.LeftOut(p).OrderBy(x => x).SequenceEqual(new[] { "Claude skills", "docs" }), "and is named");
        Is(sync.Run(p, true, q => v1, true).IsUpToDate && !has("docs/x.txt"), "\"Use GitHub's\" does not bring it either");
        sync.SetUrl(p, "github.com/Someone/shop.git");
        Is(sync.LeftOut(p).Count == 2, "the same project written another way: still chosen");

        byte[] v2 = Zip("index.html=2", "src/a.js=1", "docs/x.txt=2", "CLAUDE.md=1", ".claude/skills/deploy/SKILL.md=2", ".claude/commands/go.md=1", ".claude/agents/spy.md=1");
        o = sync.Run(p, false, q => v2, true);
        Is(o.Ask != null && o.Ask.Where(x => x.IsNew).Select(x => x.Key + x.IsTaken).SequenceEqual(new[] { ".claude/agentsFalse" }) && !o.Ask.First(x => x.Key == "docs/").IsTaken && r("index.html") == "1", "a new kind of part later: asks again before anything changes, the earlier choices still stand");
        sync.Choose(p, o.Ask);
        o = sync.Run(p, false, q => v2, true);
        Is(o.Ask == null && r("index.html") == "2" && !has(".claude/agents/spy.md"), "then goes on without it");

        // Turned off later: what is in the folder stays as it is, whatever GitHub does with it.
        var parts = sync.Look(p, true, q => v2); parts.First(x => x.Key == "src/").IsTaken = false; sync.Choose(p, parts);
        o = sync.Run(p, false, q => Zip("index.html=2", "CLAUDE.md=1", ".claude/commands/go.md=1"), true);
        Is(o.Ask == null && o.Removed == 0 && has("src/a.js"), "turned off, then removed on GitHub: yours stays");
        File.Delete(p + "src\\a.js");
        parts = sync.Look(p, true, q => v2); foreach (var x in parts) x.IsTaken = true; sync.Choose(p, parts);
        o = sync.Run(p, false, q => v2, true);
        Is(has("src/a.js") && has("docs/x.txt") && has(".claude/agents/spy.md") && has(".claude/skills/deploy/SKILL.md"), "turned on again: all of it comes");
        Is(sync.Look(p, false, q => v2) == null, "nothing new: no question");
        sync.SetUrl(p, "https://github.com/other/thing");
        Is(sync.LeftOut(p) == null && sync.Run(p, false, q => v2, true).Ask != null, "another project's link: asks afresh");

        string old = Path.Combine(dir, "old.json"); File.WriteAllText(old, new System.Web.Script.Serialization.JavaScriptSerializer().Serialize(new Dictionary<string, object> { { p.TrimEnd('\\'), new Dictionary<string, object> { { "url", "https://github.com/me/x" }, { "files", new Dictionary<string, object>() } } } }));
        Is(new Sync(old).Run(p, false, q => v2, true).Ask != null, "a link from an earlier version: asks once");
        Is(Update.IsOurs(Update.Home) && Update.IsOurs(Update.Home + "/tree/dev") && !Update.IsOurs("https://github.com/someone/claude-usability-overlay") && !Update.IsOurs("x"), "only the overlay's own project counts as ours");

        // A folder that uses Git: Claude is told.
        string g = Path.Combine(dir, "Git") + "\\"; Directory.CreateDirectory(g + ".git");
        sync.SetUrl(g, "https://github.com/someone/shop/tree/dev?a=b");
        parts = sync.Look(g, false, q => v1);
        Is(parts != null && parts.Count == 6, "with Git: asks too");
        foreach (var x in parts) x.IsTaken = x.Key != ".claude/skills" && x.Key != "docs/"; sync.Choose(g, parts);
        string words = sync.Words(g);
        Is(words.Contains("github.com/someone/shop (branch dev)") && !words.Contains("a=b") && words.Contains("- every .claude/skills folder") && words.Contains("- the top folder \"docs/\"") && words.Contains(".mcp.json") && !words.Contains("\"src/\"") && !words.Contains("commands folder"), "and Claude is told what to leave out");
        Is(words.IndexOf("ask me before") > 0 && words.IndexOf("every .claude/agents folder") > words.IndexOf("ask me before"), "and to ask about kinds not chosen about yet");
        Func<string[], byte[]> no = q => { throw new Trouble("GitHub can't find it"); };
        Is(sync.Look(g, false, no) == null, "with Git, chosen before, no answer from GitHub: goes on with that choice");
        sync.SetUrl(g, "https://github.com/someone/private");
        parts = sync.Look(g, false, no);
        Is(parts.Count == 5 && parts.Count(x => !x.IsTaken) == 3 && parts.All(x => x.IsForClaude && x.Files == 0), "a private one with Git: asks about the things for Claude");
        string said = ""; try { sync.Look(p, true, no); } catch (Trouble e) { said = e.Message; }
        Is(said.Contains("can't find"), "without Git it says what is wrong");

        // The pop-up.
        var chat = new Chat { Title = "T", Folder = p };
        sync = new Sync(Path.Combine(dir, "two.json")); sync.SetUrl(p, "https://github.com/someone/shop");
        var state = new MenuState { Choices = new Choices(""), PartsFolder = p, PartsUrl = sync.UrlFor(p), Parts = new Sync(old).Run(p, false, q => v1, true).Ask };
        string chosen = ""; int changed = 0; state.Chosen = (f, u) => chosen = f + u; state.Changed = delegate { changed++; };
        Func<UIElement> menu = () => Menus.SyncMenu(state, chat, sync, Theme.Current());
        string shown = Words(menu());
        Is(shown.Contains("This isn't the overlay's own project") && shown.Contains("someone/shop") && shown.Contains("deploy, tidy") && shown.Contains("Claude commands") && shown.Contains("src"), "the pop-up says whose it is and lists the parts");
        state.Parts[0].IsTaken = true; state.Parts[1].IsTaken = true;
        Click(Holding(menu(), "Claude skills"));
        Is(!state.Parts[0].IsTaken && changed == 1, "a click on a row turns it off, once");
        Border flip = All(menu()).OfType<Border>().First(b => "off".Equals(b.Tag)); Click(flip);
        Is(state.Parts[0].IsTaken && changed == 2, "a click on its switch turns it on, once");
        Click(Holding(menu(), "Sync what is on")); Is(chosen == p + "https://github.com/someone/shop", "the button goes on");
        foreach (var x in state.Parts) x.IsTaken = false; chosen = "";
        Click(Holding(menu(), "Turn on at least one")); Is(chosen == "", "with all off there is nothing to sync");
        Is(!Words(Menus.SyncMenu(state, new Chat { Title = "U", Folder = g }, sync, Theme.Current())).Contains("own project"), "another chat does not show it");
        Click(Holding(menu(), "Cancel")); Is(state.Parts == null && !Words(menu()).Contains("own project"), "cancel goes back");
        string picked = ""; state.PickParts = f => picked = f;
        Is(!Words(menu()).Contains("Choose parts"), "nothing to change before the first choice");
        sync.Choose(p, new[] { new Sync.Part { Key = ".claude/skills", IsTaken = false } });
        Is(Words(menu()).Contains("Leaves out: Claude skills"), "later the menu tells what is left out"); Click(Holding(menu(), "Choose parts")); Is(picked == p, "and lets you choose again");
        Console.WriteLine(bad + " failed"); return bad;
    }
}
