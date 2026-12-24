using System;
using System.Collections.Generic;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Text;
using System.Windows;
using System.Windows.Controls;

static class UT
{
    static int bad;
    static void Is(bool ok, string n) { Console.WriteLine((ok ? "ok   " : "FAIL ") + n); if (!ok) bad++; }
    static string Fails(Action act) { try { act(); return ""; } catch (Trouble t) { return t.Message; } }
    static byte[] Zip(string files, Func<string, string, string> change)
    {
        var m = new MemoryStream();
        using (var z = new ZipArchive(m, ZipArchiveMode.Create, true))
            foreach (string f in Directory.GetFiles(files, "*", SearchOption.AllDirectories))
            {
                if (f.EndsWith(".exe")) continue;
                string at = f.Substring(files.Length + 1).Replace('\\', '/');
                using (var w = new StreamWriter(z.CreateEntry("claude-usability-overlay-main/files/" + at).Open(), new UTF8Encoding(false))) w.Write(change(at, File.ReadAllText(f)));
            }
        return m.ToArray();
    }
    static IEnumerable<DependencyObject> All(DependencyObject o) { yield return o; foreach (object c in LogicalTreeHelper.GetChildren(o)) if (c is DependencyObject) foreach (var x in All((DependencyObject)c)) yield return x; }

    /// <summary>Arguments: the "files" folder of the project, and an empty folder to play in.</summary>
    [STAThread]
    static int Main(string[] a)
    {
        var before = Directory.GetDirectories(Path.GetTempPath(), "claude-overlay-*"); // The installed overlay may have left one of its own.
        string app = Path.Combine(a[1], "UsageButton", "app"), mod = Path.Combine(a[1], "UsageButton", "mod", "usage-button-feed");
        Directory.CreateDirectory(app); Directory.CreateDirectory(mod);
        string temp = Path.Combine(a[1], "temp"); Directory.CreateDirectory(temp);
        Environment.SetEnvironmentVariable("TMP", temp); Environment.SetEnvironmentVariable("TEMP", temp); // Its own, as another test run may update at the same time.
        string exe = Path.Combine(app, "ClaudeUsage.exe"), settings = Path.Combine(app, "choices.json");
        File.WriteAllText(exe, "old"); File.WriteAllText(settings, "mine");
        string now = "const int Version = " + Update.Version + ";", next = "const int Version = " + (Update.Version + 1) + ";";

        Is(new[] { Update.Home, "github.com/uskblue/Claude-Usability-Overlay/", Update.Home + ".git" }.All(Update.IsHome) && !new[] { "", null, "https://github.com/me/shop", Update.Home + "/tree/dev" }.Any(Update.IsHome), "knows its own link");
        Is(!Update.Run(app, r => Zip(a[0], (n, s) => s)) && File.ReadAllText(exe) == "old", "same version: nothing happens");
        Is(!Update.Run(app, r => Zip(a[0], (n, s) => s.Replace(now, "const int Version = 1;"))) && File.ReadAllText(exe) == "old", "an older one on GitHub never replaces a newer one");
        Is(Fails(() => Update.Run(app, r => Zip(a[0], (n, s) => n == "app/Look.cs" ? "broken" : s.Replace(now, next)))).Contains("didn't build") && File.ReadAllText(exe) == "old" && !File.Exists(Path.Combine(app, "Update.cs")), "one that doesn't build changes nothing");
        Is(Fails(() => Update.Run(app, r => new byte[] { 1, 2 })).Contains("broken") && File.ReadAllText(exe) == "old", "a broken download changes nothing");
        using (new FileStream(exe, FileMode.Open, FileAccess.Read, FileShare.Read | FileShare.Delete)) // As Windows holds a running program.
            Is(Update.Run(app, r => Zip(a[0], (n, s) => s.Replace(now, next))), "a newer one is put in place while the old one runs");
        Is(new FileInfo(exe).Length > 50000 && File.ReadAllText(Path.Combine(app, "ClaudeUsage.old.exe")) == "old" && File.ReadAllText(Path.Combine(app, "Update.cs")).Contains(next) && File.ReadAllText(exe + ".config").Contains("GCgen0size"), "new program, its settings and code are there");
        Is(File.ReadAllText(settings) == "mine" && File.Exists(Path.Combine(mod, "hooks", "register.ts")), "settings kept, mod updated");
        Is(!Directory.GetDirectories(Path.GetTempPath(), "claude-overlay-*").Except(before).Any(), "cleaned up after itself");
        Update.After("0", app); Update.After("999999", app);
        Is(!File.Exists(Path.Combine(app, "ClaudeUsage.old.exe")) && File.Exists(exe), "the old program is cleared away");
        Is(!Update.Run(app, Sync.Download), "real GitHub: nothing newer there");

        string folder = Path.Combine(a[1], "Shop"); Directory.CreateDirectory(folder);
        var sync = new Sync(Path.Combine(a[1], "sync.json"));
        var chat = new Chat { Title = "T", Folder = folder };
        Func<Chat, string> link = c => All(Menus.SyncMenu(new MenuState(), c, sync, Theme.Current())).OfType<TextBox>().Select(t => t.Text).FirstOrDefault();
        Is(link(chat) == Update.Home && link(null) == Update.Home && sync.UrlFor(folder) == "", "the link is there by default, and in no chat's own settings");
        sync.SetUrl(folder, "https://github.com/me/shop");
        Is(link(chat) == "https://github.com/me/shop", "a project's own link still wins");

        string auto = Path.Combine(a[1], "auto.json");
        Func<Choices> open = () => new Choices(auto);
        Func<Choices, Border> flip = c => All(Menus.SyncMenu(new MenuState { Choices = c, Changed = delegate { } }, chat, sync, Theme.Current())).OfType<Border>().First(b => "on".Equals(b.Tag) || "off".Equals(b.Tag));
        Action<Choices> click = c => flip(c).RaiseEvent(new System.Windows.Input.MouseButtonEventArgs(System.Windows.Input.Mouse.PrimaryDevice, 0, System.Windows.Input.MouseButton.Left) { RoutedEvent = UIElement.MouseLeftButtonUpEvent });
        Is(open().IsAutoSync && "on".Equals(flip(open()).Tag), "Auto sync is on for someone new, and its switch shows that");
        var other = open(); other.Count = "75"; other.Save();
        Is(open().Count == "75" && open().IsAutoSync && !File.ReadAllText(auto).Contains("autoSync"), "another setting changed: still on, and not saved as a choice");
        click(open());
        Is(!open().IsAutoSync && "off".Equals(flip(open()).Tag), "turned off with the switch: stays off after a restart");
        other = open(); other.Count = "25"; other.Save();
        Is(open().Count == "25" && !open().IsAutoSync, "and after another setting changed");
        click(open());
        Is(open().IsAutoSync && File.ReadAllText(auto).Contains("\"autoSync\":true"), "turned on again: on");
        File.Delete(auto + ".old");
        File.WriteAllText(auto, "{\"count\":\"50\",\"autoSync\":false}"); Is(!open().IsAutoSync, "off in the file of an earlier version: stays off");
        File.WriteAllText(auto, "{\"count\":\"50\",\"autoSync\":true}"); Is(open().IsAutoSync, "on in the file of an earlier version: stays on");
        File.WriteAllText(auto, "{\"count\":\"50\"}"); Is(open().IsAutoSync, "a file from before Auto sync: on");
        Console.WriteLine(bad == 0 ? "all ok" : bad + " failed");
        return bad;
    }
}
