using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Text;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;

static class X
{
    static int bad;
    static void Is(bool ok, string n) { Console.WriteLine((ok ? "ok   " : "FAIL ") + n); if (!ok) bad++; }
    static string Fails(Action act) { try { act(); return ""; } catch (Trouble t) { return t.Message; } }
    static byte[] Zip(params string[] pairs)
    {
        var m = new MemoryStream();
        using (var z = new ZipArchive(m, ZipArchiveMode.Create, true))
            for (int i = 0; i < pairs.Length; i += 2) using (var s = z.CreateEntry("shop-main/" + pairs[i]).Open()) { var b = Encoding.UTF8.GetBytes(pairs[i + 1]); s.Write(b, 0, b.Length); }
        return m.ToArray();
    }
    static IEnumerable<DependencyObject> All(DependencyObject o) { yield return o; foreach (object c in LogicalTreeHelper.GetChildren(o)) if (c is DependencyObject) foreach (var x in All((DependencyObject)c)) yield return x; }

    [STAThread]
    static int Main(string[] a)
    {
        string dir = a[0];
        if (Directory.Exists(dir)) Directory.Delete(dir, true); // This test's own folder.
        string p = Path.Combine(dir, "Shop") + "\\";
        Directory.CreateDirectory(p + "css"); Directory.CreateDirectory(p + "node_modules");
        SavePoint.Root = Path.Combine(dir, "saves");
        Func<string, string> r = n => File.Exists(p + n) ? File.ReadAllText(p + n) : null;
        Action<string, string> w = (n, s) => File.WriteAllText(p + n, s);

        w("a.txt", "one"); w("css\\å ö.css", "blue"); w("node_modules\\x.js", "big");
        SavePoint first = SavePoint.Save(p, "");
        w("a.txt", "two"); w("new.txt", "made later"); File.Delete(p + "css\\å ö.css"); w("node_modules\\x.js", "bigger");
        Is(SavePoint.Restore(p, first.File) == 0 && r("a.txt") == "one" && r("css\\å ö.css") == "blue" && r("new.txt") == null && r("node_modules\\x.js") == "bigger", "save point put back: changed, deleted and new files");
        var list = SavePoint.List(p);
        Is(list.Count == 2 && list[0].Label == "before going back" && list[1].File == first.File, "how it was is saved first");
        Is(SavePoint.Restore(p, list[0].File) == 0 && r("a.txt") == "two" && r("new.txt") == "made later" && r("css\\å ö.css") == null, "and going back can be undone");
        for (int i = 0; i < 9; i++) { SavePoint.Save(p, ""); System.Threading.Thread.Sleep(5); }
        Is(SavePoint.List(p).Count == 8, "keeps the last 8");
        string oldest = SavePoint.List(p).Last().File;
        Is(SavePoint.Restore(p, oldest) == 0 && File.Exists(oldest), "the oldest can be put back without being cleaned away");
        using (new FileStream(p + "a.txt", FileMode.Open, FileAccess.ReadWrite, FileShare.None))
        {
            SavePoint part = SavePoint.Save(p, "part");
            Is(File.ReadAllText(part.File.Replace(".zip", ".left-out.txt")).Trim() == "a.txt", "a locked file is noted as left out");
            first = part;
        }
        SavePoint.Restore(p, first.File);
        Is(r("a.txt") == "two", "and is not deleted when that one is put back");
        string home = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
        Is(new[] { "C:\\", "C:\\Users", home, "C:\\Windows", dir }.All(f => Fails(() => SavePoint.Save(f, "")) != ""), "never a drive, a home folder, Windows or the saves themselves");
        Is(SavePoint.Inside(p, "../x") == null && SavePoint.Inside(p, "C:/x") == null && SavePoint.Inside(p, "/x") == null && SavePoint.Inside(p, "a/../../Shopping/x") == null && SavePoint.Inside(p, "a:b") == null && SavePoint.Inside(p, "a/b") == p + "a\\b", "nothing lands outside the folder");

        var good = new Dictionary<string, string> { { "https://github.com/me/shop", "me/shop/HEAD" }, { "github.com/me/shop.git", "me/shop/HEAD" }, { "https://www.github.com/me/my.shop/", "me/my.shop/HEAD" }, { " https://github.com/me/shop/tree/dev/new ", "me/shop/dev/new" }, { "https://github.com/me/shop?tab=readme#x", "me/shop/HEAD" } };
        Is(good.All(g => { var q = Sync.Parse(g.Key); return q != null && string.Join("/", q) == g.Value; }), "GitHub links are understood");
        Is(new[] { "", "hello", "https://evil.com/github.com/me/shop", "https://github.com.evil.com/me/shop", "https://github.com/me", "https://github.com/me/..", "https://github.com/me/shop/tree/../../x", "https://github.com/me/shop/issues/4" }.All(b => Sync.Parse(b) == null), "other links are not");

        string set = Path.Combine(dir, "sync.json");
        var sync = new Sync(set);
        Is(Fails(() => sync.Run(p, false, q => null)).StartsWith("Paste"), "asks for a link first");
        sync.SetUrl(p, "https://github.com/me/shop");
        byte[] v1 = Zip("index.html", "v1", "css/site.css", "c1", "old.js", "o", "a.txt", "github's");
        var o = sync.Run(p, false, q => v1);
        Is(o.New == 3 && o.Changed == 0 && o.Kept.SequenceEqual(new[] { "a.txt" }) && r("a.txt") == "two" && r("css\\site.css") == "c1", "first sync: new files arrive, yours is kept");
        Is(SavePoint.List(p)[0].Label == "before sync", "a save point is made first");
        int saves = SavePoint.List(p).Count; string newest = SavePoint.List(p)[0].File;
        sync = new Sync(set);
        o = sync.Run(p, false, q => v1);
        Is(o.IsUpToDate && o.Kept.Count == 1 && SavePoint.List(p)[0].File == newest, "again: up to date, no needless save point");
        w("css\\site.css", "mine");
        byte[] v2 = Zip("index.html", "v2", "css/site.css", "c2", "a.txt", "github's", ".claude/settings.json", "{}", ".mcp.json", "{}", ".claude/hooks/x.ps1", "x", "../../out.txt", "x");
        o = sync.Run(p, false, q => v2);
        Is(r("index.html") == "v2" && o.Changed == 1 && r("css\\site.css") == "mine" && o.Kept.Count == 2, "update: untouched files change, yours stay");
        Is(r("old.js") == null && o.Removed == 1 && r("new.txt") == "made later", "removed on GitHub goes, your own files stay");
        Is(o.Unsafe.Count == 4 && r(".mcp.json") == null && !Directory.Exists(p + ".claude") && !File.Exists(Path.Combine(dir, "out.txt")), "settings that run things, and paths outside, are left out");
        File.Delete(p + "index.html");
        o = sync.Run(p, false, q => v2);
        Is(r("index.html") == null, "a file you deleted stays deleted");
        o = sync.Run(p, true, q => v2);
        Is(r("css\\site.css") == "c2" && r("a.txt") == "github's" && r("index.html") == "v2" && o.Kept.Count == 0, "\"Use GitHub's\" takes them all");
        Is(Fails(() => sync.Run(p, false, q => new byte[] { 1, 2, 3 })).Contains("broken") && r("index.html") == "v2", "broken download changes nothing");
        Is(Fails(() => sync.Run(p, false, q => Zip())).Contains("empty") && r("index.html") == "v2", "empty project removes nothing");

        string cf = Path.Combine(dir, "c.json");
        var c = new Choices(cf);
        c.Picked.Clear(); c.Own.Add(new OwnButton { Name = "Explain", Icon = "\uE82F", Text = "Explain \"it\"\nplease" }); c.Keys.Set("Usage", "Ctrl+Alt+G"); c.Save();
        var d = new Choices(cf);
        Is(d.Picked.Count == 0 && Ask.Walk(d).Contains("- Style: random.") && !Ask.Walk(d).Contains("every idea is about"), "random is kept and sent");
        Is(d.Own.Count == 1 && d.Own[0].Text == "Explain \"it\"\nplease" && d.Own[0].Icon == "\uE82F", "own button kept");
        Is(d.Keys.Chosen["Usage"] == "Ctrl+Alt+G" && d.Keys.Chosen["GalleryWalk"] == "", "one key, one job");
        Is(Keys.Actions.Skip(1).All(k => new Keys(null).Chosen[k] != "" && Keys.Parse(new Keys(null).Chosen[k]) != null), "first keys are all good ones");
        Is(new[] { "Ctrl+C", "G", "Shift+G", "Alt+F4", "Ctrl+Alt+D2", "Ctrl+Alt+E", "Ctrl+Alt+Escape", "Win+G", "" }.All(k => Keys.Parse(k) == null) && Keys.Parse("Ctrl+Shift+D1") != null && Keys.Show("Ctrl+Shift+D1") == "Ctrl+Shift+1", "keys you type with stay yours");

        var files = Enumerable.Range(0, 35).Select(i => new FileUse { Path = "C:\\Shop\\f" + i + ".txt", At = DateTime.UtcNow, Chats = { new Chat { Title = "T", Color = "#4C8DF6" } } }).ToList();
        var menu = Menus.Logistics(files, Theme.Current());
        Func<int> rows = () => All(menu).OfType<TextBlock>().Count(t => t.Inlines.Count > 1);
        Func<TextBlock> more = () => All(menu).OfType<TextBlock>().First(t => t.Text.StartsWith("Show "));
        Action click = () => ((UIElement)((TextBlock)more()).Parent).RaiseEvent(new MouseButtonEventArgs(Mouse.PrimaryDevice, 0, MouseButton.Left) { RoutedEvent = UIElement.MouseLeftButtonUpEvent });
        string steps = rows() + " " + more().Text;
        for (int i = 0; i < 3; i++) { click(); steps += ", " + rows() + " " + more().Text; }
        Is(steps == "8 Show more (27), 28 Show more (7), 35 Show less, 8 Show more (27)", "show more: " + steps);
        Is(!All(Menus.Logistics(files.Take(8).ToList(), Theme.Current())).OfType<TextBlock>().Any(t => t.Text.StartsWith("Show ")), "no \"Show more\" when all fit");

        if (a.Length > 1)
        {
            string real = Path.Combine(dir, "Real"); Directory.CreateDirectory(real);
            sync.SetUrl(real, "https://github.com/octocat/Hello-World");
            o = sync.Run(real, false, Sync.Download);
            Is(o.New >= 1 && sync.Run(real, false, Sync.Download).IsUpToDate, "a real public GitHub project: " + o.New + " file");
            sync.SetUrl(real, "https://github.com/octocat/this-is-not-there-4711");
            Is(Fails(() => sync.Run(real, false, Sync.Download)).Contains("private"), "one that is not there says so");
        }
        Console.WriteLine(bad == 0 ? "all ok" : bad + " failed");
        return bad;
    }
}
