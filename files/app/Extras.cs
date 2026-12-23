// Save points, Sync, the person's own buttons, and the keys for all of them.
// Save points are zip files in "Claude save points" in the person's own folder. Sync takes the
// newest files of a public GitHub project and never writes over a file the person changed.
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Net;
using System.Runtime.InteropServices;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Web.Script.Serialization;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using Path = System.IO.Path;

/// <summary>Something the person can put right; its message is shown to them.</summary>
class Trouble : Exception { public Trouble(string words) : base(words) { } }

class SavePoint
{
    public string File, Label;
    public DateTime At;

    const int Most = 8;
    const long BiggestFile = 100L * 1024 * 1024, BiggestFolder = 1024L * 1024 * 1024;
    /// <summary>Folders that are made again by tools, and Git's own store, which must not be put back in pieces.</summary>
    static readonly string[] Skipped = { ".git", "node_modules", ".venv", "venv", "__pycache__", ".next" };
    static readonly object one = new object();

    public static string Root = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile), "Claude save points");

    static string Hash(string text)
    {
        using (var sha = SHA1.Create()) return BitConverter.ToString(sha.ComputeHash(Encoding.UTF8.GetBytes(text))).Replace("-", "").Substring(0, 8).ToLowerInvariant();
    }

    public static string Place(string folder)
    {
        string full = Path.GetFullPath(folder).TrimEnd('\\');
        return Path.Combine(Root, Path.GetFileName(full) + " " + Hash(full.ToLowerInvariant()));
    }

    /// <summary>Only a project's own folder is copied or written to, never a drive or the person's whole home.</summary>
    public static string Check(string folder)
    {
        if (string.IsNullOrEmpty(folder) || !Directory.Exists(folder)) throw new Trouble("The project folder is gone");
        string full = Path.GetFullPath(folder).TrimEnd('\\') + "\\";
        foreach (var kind in new[] { Environment.SpecialFolder.UserProfile, Environment.SpecialFolder.Windows, Environment.SpecialFolder.ProgramFiles })
        {
            string big = Environment.GetFolderPath(kind);
            if (big != "" && (big + "\\").StartsWith(full, StringComparison.OrdinalIgnoreCase)) throw new Trouble("This chat's folder is not a project folder");
        }
        if ((Root + "\\").StartsWith(full, StringComparison.OrdinalIgnoreCase)) throw new Trouble("This chat's folder is not a project folder");
        return full;
    }

    static IEnumerable<FileInfo> Walk(DirectoryInfo dir)
    {
        foreach (FileInfo f in dir.GetFiles()) if ((f.Attributes & FileAttributes.ReparsePoint) == 0) yield return f;
        foreach (DirectoryInfo d in dir.GetDirectories())
            if ((d.Attributes & FileAttributes.ReparsePoint) == 0 && !Skipped.Contains(d.Name, StringComparer.OrdinalIgnoreCase))
                foreach (FileInfo f in Walk(d)) yield return f;
    }

    internal static byte[] Read(string path)
    {
        using (var f = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
        using (var m = new MemoryStream()) { f.CopyTo(m); return m.ToArray(); }
    }

    /// <summary>Copies the project's files into a new zip. Files left out are listed beside it.</summary>
    public static SavePoint Save(string folder, string label, string keep = null)
    {
        string root = Check(folder);
        lock (one)
        {
            List<FileInfo> files;
            try { files = Walk(new DirectoryInfo(root)).ToList(); }
            catch (UnauthorizedAccessException) { throw new Trouble("Windows doesn't let me read all of this folder"); }
            if (files.Sum(f => f.Length > BiggestFile ? 0 : f.Length) > BiggestFolder) throw new Trouble("This folder is over 1 GB, too big to save");
            string place = Place(root);
            Directory.CreateDirectory(place);
            DateTime now = DateTime.Now;
            string name = Path.Combine(place, now.ToString("yyyy-MM-dd HH.mm.ss.fff", CultureInfo.InvariantCulture) + (label == "" ? "" : " " + label));
            var left = new List<string>();
            using (var zip = new ZipArchive(new FileStream(name + ".tmp", FileMode.Create), ZipArchiveMode.Create, false, Encoding.UTF8))
                foreach (FileInfo f in files)
                {
                    string at = f.FullName.Substring(root.Length).Replace('\\', '/');
                    byte[] data = null;
                    if (f.Length <= BiggestFile) try { data = Read(f.FullName); } catch (IOException) { } catch (UnauthorizedAccessException) { }
                    if (data == null) { left.Add(at); continue; }
                    ZipArchiveEntry e = zip.CreateEntry(at, CompressionLevel.Fastest);
                    if (f.LastWriteTime.Year >= 1980 && f.LastWriteTime.Year < 2100) e.LastWriteTime = f.LastWriteTime;
                    using (Stream s = e.Open()) s.Write(data, 0, data.Length);
                }
            if (left.Count > 0) System.IO.File.WriteAllLines(name + ".left-out.txt", left);
            System.IO.File.Move(name + ".tmp", name + ".zip");
            foreach (SavePoint old in List(folder).Skip(Most))
                if (keep == null || !old.File.Equals(keep, StringComparison.OrdinalIgnoreCase))
                {
                    System.IO.File.Delete(old.File);
                    System.IO.File.Delete(LeftOut(old.File));
                }
            return new SavePoint { File = name + ".zip", Label = label, At = now };
        }
    }

    static string LeftOut(string zip) { return zip.Substring(0, zip.Length - 4) + ".left-out.txt"; }

    /// <summary>The newest first.</summary>
    public static List<SavePoint> List(string folder)
    {
        var all = new List<SavePoint>();
        if (string.IsNullOrEmpty(folder) || !Directory.Exists(Place(folder))) return all;
        foreach (string file in Directory.GetFiles(Place(folder), "*.zip"))
        {
            string name = Path.GetFileNameWithoutExtension(file);
            DateTime at;
            if (name.Length >= 23 && DateTime.TryParseExact(name.Substring(0, 23), "yyyy-MM-dd HH.mm.ss.fff", CultureInfo.InvariantCulture, DateTimeStyles.None, out at))
                all.Add(new SavePoint { File = file, At = at, Label = name.Substring(23).Trim() });
        }
        return all.OrderByDescending(s => s.At).ToList();
    }

    /// <summary>The full path of a file from a zip, or null when it would land outside the folder.</summary>
    internal static string Inside(string root, string at)
    {
        try
        {
            string full = Path.GetFullPath(Path.Combine(root, at.Replace('/', '\\')));
            return full.StartsWith(root, StringComparison.OrdinalIgnoreCase) && full.Length > root.Length && at.IndexOf(':') < 0 ? full : null;
        }
        catch (ArgumentException) { return null; }
        catch (NotSupportedException) { return null; }
        catch (PathTooLongException) { return null; }
    }

    internal static byte[] Bytes(ZipArchiveEntry e) { using (Stream s = e.Open()) using (var m = new MemoryStream()) { s.CopyTo(m); return m.ToArray(); } }

    /// <summary>Makes the project's files as they were. What is there now is saved first. Returns how many files could not be put back.</summary>
    public static int Restore(string folder, string file)
    {
        string root = Check(folder);
        SavePoint now = Save(folder, "before going back", file);
        int failed = 0;
        var then = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        using (ZipArchive zip = ZipFile.OpenRead(file))
            foreach (ZipArchiveEntry e in zip.Entries)
            {
                then.Add(e.FullName);
                string to = Inside(root, e.FullName);
                if (to == null) { failed++; continue; }
                try
                {
                    byte[] data = Bytes(e);
                    if (System.IO.File.Exists(to) && Read(to).SequenceEqual(data)) continue;
                    Directory.CreateDirectory(Path.GetDirectoryName(to));
                    System.IO.File.WriteAllBytes(to, data);
                    System.IO.File.SetLastWriteTime(to, e.LastWriteTime.LocalDateTime);
                }
                catch (IOException) { failed++; }
                catch (UnauthorizedAccessException) { failed++; }
            }
        if (System.IO.File.Exists(LeftOut(file))) then.UnionWith(System.IO.File.ReadAllLines(LeftOut(file)));
        // Files made since then go away, but only those that are in the copy just made.
        using (ZipArchive safe = ZipFile.OpenRead(now.File))
            foreach (ZipArchiveEntry e in safe.Entries)
                if (!then.Contains(e.FullName))
                    try { System.IO.File.Delete(Inside(root, e.FullName)); }
                    catch (IOException) { failed++; }
                    catch (UnauthorizedAccessException) { failed++; }
        return failed;
    }
}

/// <summary>Takes the newest version of a GitHub project into a chat's folder.</summary>
class Sync
{
    public class Outcome { public int New, Changed, Removed; public List<string> Kept = new List<string>(), Unsafe = new List<string>(); public int Failed; public bool IsUpToDate { get { return New + Changed + Removed + Failed == 0; } } }

    class Link { public string Url; public Dictionary<string, string> Files = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase); }

    readonly string file;
    readonly Dictionary<string, Link> links = new Dictionary<string, Link>(StringComparer.OrdinalIgnoreCase);
    const long MostBytes = 300L * 1024 * 1024;

    public Sync(string file)
    {
        this.file = file;
        object map = null;
        try { map = new JavaScriptSerializer { MaxJsonLength = int.MaxValue }.DeserializeObject(File.ReadAllText(file)); } catch { }
        foreach (var pair in map as Dictionary<string, object> ?? new Dictionary<string, object>())
        {
            var link = new Link { Url = Reader.Str(pair.Value, "url") };
            foreach (var f in Reader.Get(pair.Value, "files") as Dictionary<string, object> ?? new Dictionary<string, object>()) link.Files[f.Key] = f.Value as string ?? "";
            links[pair.Key] = link;
        }
    }

    void Save()
    {
        var map = links.ToDictionary(l => l.Key, l => (object)new Dictionary<string, object> { { "url", l.Value.Url }, { "files", l.Value.Files } });
        try { File.WriteAllText(file, new JavaScriptSerializer { MaxJsonLength = int.MaxValue }.Serialize(map)); }
        catch (IOException) { }
        catch (UnauthorizedAccessException) { }
    }

    static string Key(string folder) { return Path.GetFullPath(folder).TrimEnd('\\'); }

    /// <summary>Owner, project and branch out of a GitHub link; null when it is not one.</summary>
    public static string[] Parse(string url)
    {
        Match m = Regex.Match((url ?? "").Trim(), "^(?:https?://)?(?:www\\.)?github\\.com/([A-Za-z0-9-]{1,39})/([A-Za-z0-9._-]{1,100}?)(?:\\.git)?(?:/tree/([A-Za-z0-9._/-]{1,200}?))?/?(?:[?#].*)?$", RegexOptions.IgnoreCase);
        if (!m.Success || m.Groups[2].Value.Trim('.') == "" || m.Groups[3].Value.Contains("..")) return null;
        return new[] { m.Groups[1].Value, m.Groups[2].Value, m.Groups[3].Success ? m.Groups[3].Value : "HEAD" };
    }

    public string UrlFor(string folder) { Link l; return !string.IsNullOrEmpty(folder) && links.TryGetValue(Key(folder), out l) ? l.Url : ""; }

    /// <summary>Another project's link starts afresh: nothing in the folder counts as taken from it yet.</summary>
    public void SetUrl(string folder, string url)
    {
        url = url.Trim();
        if (url == UrlFor(folder)) return;
        lock (links) { if (url == "") links.Remove(Key(folder)); else links[Key(folder)] = new Link { Url = url }; Save(); }
    }

    static string Sum(byte[] data) { using (var sha = SHA1.Create()) return Convert.ToBase64String(sha.ComputeHash(data)); }

    /// <summary>Settings that make Claude run or connect to things are not taken from a download.</summary>
    static bool IsUnsafe(string at) { return Regex.IsMatch(at, "(^|/)(\\.claude/(settings[^/]*\\.json|hooks/.*)|\\.mcp\\.json)$", RegexOptions.IgnoreCase) || Regex.IsMatch(at, "(^|/)\\.git/", RegexOptions.IgnoreCase); }

    public static byte[] Download(string[] repo)
    {
        ServicePointManager.SecurityProtocol |= SecurityProtocolType.Tls12;
        string url = "https://codeload.github.com/" + repo[0] + "/" + repo[1] + "/zip/" + (repo[2] == "HEAD" ? "HEAD" : "refs/heads/" + repo[2]);
        var ask = (HttpWebRequest)WebRequest.Create(url);
        ask.UserAgent = "sync-button";
        ask.Timeout = 20000;
        ask.ReadWriteTimeout = 20000;
        try
        {
            using (WebResponse answer = ask.GetResponse())
            using (Stream s = answer.GetResponseStream())
            using (var m = new MemoryStream())
            {
                var part = new byte[81920];
                for (int n; (n = s.Read(part, 0, part.Length)) > 0;)
                {
                    m.Write(part, 0, n);
                    if (m.Length > MostBytes) throw new Trouble("That project is over 300 MB, too big for this button");
                }
                return m.ToArray();
            }
        }
        catch (WebException e)
        {
            var answer = e.Response as HttpWebResponse;
            if (answer != null && answer.StatusCode == HttpStatusCode.NotFound) throw new Trouble("GitHub can't find it. Is it private, or is the link wrong?");
            throw new Trouble("Couldn't reach GitHub");
        }
        catch (IOException) { throw new Trouble("The download was cut off. Nothing was changed"); }
    }

    /// <summary>With takeAll, files the person changed are replaced too. A save point is made before anything is written.</summary>
    public Outcome Run(string folder, bool takeAll, Func<string[], byte[]> download)
    {
        string root = SavePoint.Check(folder);
        if (Directory.Exists(root + ".git")) throw new Trouble("This folder uses Git itself");
        string[] repo = Parse(UrlFor(folder));
        if (repo == null) throw new Trouble("Paste a GitHub link first");
        Link link = links[Key(folder)];
        var done = new Outcome();
        var write = new Dictionary<string, byte[]>(StringComparer.OrdinalIgnoreCase);
        var there = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        var known = new Dictionary<string, string>(link.Files, StringComparer.OrdinalIgnoreCase);
        try
        {
            using (var zip = new ZipArchive(new MemoryStream(download(repo)), ZipArchiveMode.Read))
                foreach (ZipArchiveEntry e in zip.Entries)
                {
                    int cut = e.FullName.IndexOf('/'); // GitHub puts all in one folder, named after the project.
                    if (cut < 0 || e.FullName.EndsWith("/")) continue;
                    string at = e.FullName.Substring(cut + 1), to = SavePoint.Inside(root, at);
                    if (to == null || IsUnsafe(at)) { done.Unsafe.Add(at); continue; }
                    there.Add(at);
                    byte[] data = SavePoint.Bytes(e);
                    string sum = Sum(data), last;
                    known.TryGetValue(at, out last);
                    if (!File.Exists(to))
                    {
                        // Deleted here on purpose, and the same on GitHub since: it stays deleted.
                        if (last == sum && !takeAll) continue;
                        write[at] = data; done.New++;
                        continue;
                    }
                    string mine = Sum(SavePoint.Read(to));
                    if (mine == sum) { known[at] = sum; continue; }
                    if (mine != last && !takeAll) { done.Kept.Add(at); continue; }
                    write[at] = data; done.Changed++;
                }
        }
        catch (InvalidDataException) { throw new Trouble("The download was broken. Nothing was changed"); }
        if (there.Count == 0) throw new Trouble("That GitHub project is empty");
        var gone = new List<string>();
        foreach (string at in known.Keys.Where(k => !there.Contains(k)).ToList())
        {
            string to = SavePoint.Inside(root, at);
            if (to != null && File.Exists(to) && Sum(SavePoint.Read(to)) == known[at]) { gone.Add(at); done.Removed++; }
            else known.Remove(at);
        }
        if (write.Count + gone.Count > 0) SavePoint.Save(folder, "before sync");
        foreach (var pair in write)
            try
            {
                string to = SavePoint.Inside(root, pair.Key);
                Directory.CreateDirectory(Path.GetDirectoryName(to));
                File.WriteAllBytes(to, pair.Value);
                known[pair.Key] = Sum(pair.Value);
            }
            catch (IOException) { done.Failed++; }
            catch (UnauthorizedAccessException) { done.Failed++; }
        foreach (string at in gone)
            try { File.Delete(SavePoint.Inside(root, at)); known.Remove(at); }
            catch (IOException) { done.Failed++; }
            catch (UnauthorizedAccessException) { done.Failed++; }
        lock (links) { link.Files = known; Save(); }
        return done;
    }
}

/// <summary>A button the person made: its prompt goes to the open chat.</summary>
class OwnButton
{
    public string Name = "", Icon = "", Text = "";
    public const int Most = 12, OnBar = 2, LongestName = 18;
}

/// <summary>Key combinations that work while Claude is in front.</summary>
class Keys
{
    public static readonly string[] Actions = { "GalleryWalk", "Continue with New", "Save point", "Sync", "Logistics", "Usage", "My button 1", "My button 2", "My button 3" };
    /// <summary>Ctrl+Alt with digits, E or M types signs like @ and € on many keyboards, so those are not used here.</summary>
    static readonly string[] First = { "Ctrl+Alt+G", "Ctrl+Alt+N", "Ctrl+Alt+S", "Ctrl+Alt+Y", "Ctrl+Alt+L", "Ctrl+Alt+U", "Ctrl+Shift+F1", "Ctrl+Shift+F2", "Ctrl+Shift+F3" };

    [DllImport("user32.dll")] static extern bool RegisterHotKey(IntPtr h, int id, uint mods, uint key);
    [DllImport("user32.dll")] static extern bool UnregisterHotKey(IntPtr h, int id);

    public readonly Dictionary<string, string> Chosen = new Dictionary<string, string>();
    /// <summary>Those another app has already.</summary>
    public readonly HashSet<string> Taken = new HashSet<string>();
    /// <summary>True while a new combination is being pressed.</summary>
    public bool IsPaused;
    bool isOn;

    public Keys(object map)
    {
        for (int i = 0; i < Actions.Length; i++)
        {
            string v = Reader.Get(map, Actions[i]) as string;
            Chosen[Actions[i]] = v != null && (v == "" || Parse(v) != null) ? v : First[i];
        }
    }

    /// <summary>Modifiers and key code, or null when it is no good combination.</summary>
    public static uint[] Parse(string combo)
    {
        string[] parts = (combo ?? "").Split('+');
        uint mods = 0;
        foreach (string p in parts.Take(parts.Length - 1)) { uint m = p == "Ctrl" ? 2u : p == "Alt" ? 1u : p == "Shift" ? 4u : 0; if (m == 0) return null; mods |= m; }
        Key key;
        if (!Enum.TryParse(parts[parts.Length - 1], out key) || !IsGood(mods, key)) return null;
        return new[] { mods, (uint)KeyInterop.VirtualKeyFromKey(key) };
    }

    static bool IsGood(uint mods, Key key)
    {
        bool isKey = key >= Key.A && key <= Key.Z || key >= Key.D0 && key <= Key.D9 || key >= Key.F1 && key <= Key.F12;
        // One of these with a letter alone, such as Ctrl+C, would take that key away from Claude.
        return isKey && (mods & 3) != 0 && (mods == 3 || (mods & 4) != 0) && !(mods == 3 && (key >= Key.D0 && key <= Key.D9 || key == Key.E || key == Key.M || key == Key.Q));
    }

    public static string Name(ModifierKeys held, Key key)
    {
        string combo = ((held & ModifierKeys.Control) != 0 ? "Ctrl+" : "") + ((held & ModifierKeys.Alt) != 0 ? "Alt+" : "") + ((held & ModifierKeys.Shift) != 0 ? "Shift+" : "") + key;
        return Parse(combo) == null ? null : combo;
    }

    /// <summary>"D1" is what Windows calls the 1 key.</summary>
    public static string Show(string combo) { return combo == "" ? "off" : Regex.Replace(combo, "D([0-9])$", "$1"); }

    public void Listen(IntPtr h, bool on)
    {
        on = on && !IsPaused;
        if (on == isOn) return;
        isOn = on;
        if (on) Taken.Clear();
        for (int i = 0; i < Actions.Length; i++)
        {
            if (!on) { UnregisterHotKey(h, i + 1); continue; }
            uint[] key = Parse(Chosen[Actions[i]]);
            if (key != null && !RegisterHotKey(h, i + 1, key[0] | 0x4000, key[1])) Taken.Add(Actions[i]);
        }
    }

    public void Set(string action, string combo)
    {
        if (combo != "") foreach (string other in Actions) if (other != action && Chosen[other] == combo) Chosen[other] = "";
        Chosen[action] = combo;
    }
}

static partial class Menus
{
    public static readonly string[] Glyphs = { "\uE945", "\uE82F", "\uE8FB", "\uE943", "\uE90F", "\uE721", "\uE8A5", "\uE790", "\uE734", "\uE7FC" };
    static readonly FontFamily Signs = new FontFamily("Segoe Fluent Icons, Segoe MDL2 Assets");

    public static TextBlock Glyph(string sign, Brush color, double size = 14)
    {
        return new TextBlock { Text = sign, FontFamily = Signs, FontSize = size, Foreground = color, VerticalAlignment = VerticalAlignment.Center };
    }
    public static UIElement Disk(Brush color) { return Glyph("\uE74E", color); }
    public static UIElement Arrows(Brush color) { return Glyph("\uE895", color); }

    /// <summary>A button in one piece: an icon, and words if there is room.</summary>
    public static UIElement Whole(UIElement icon, string words, Theme theme, bool isLit)
    {
        var b = (Border)MainPart(icon, words, theme, isLit);
        b.CornerRadius = new CornerRadius(7);
        b.Padding = new Thickness(9, 0, 9, 0);
        return b;
    }

    static TextBlock Wrapped(string words, Brush color)
    {
        TextBlock t = Draw.Text(words, color, 11);
        t.TextWrapping = TextWrapping.Wrap;
        t.TextTrimming = TextTrimming.None;
        return t;
    }

    static UIElement LineBox(string label, string text, int longest, Theme theme, Action<string> onText, Action onLeave)
    {
        var all = (StackPanel)Box(label, text, theme, onText, onLeave);
        var box = (TextBox)all.Children[1];
        box.AcceptsReturn = false; box.TextWrapping = TextWrapping.NoWrap; box.Height = double.NaN; box.MaxLength = longest;
        box.VerticalScrollBarVisibility = ScrollBarVisibility.Disabled;
        return all;
    }

    static UIElement Small(string words, Brush color, Action onClick)
    {
        var t = Draw.Text(words, color, 11);
        var b = new Border { Child = t, Background = Brushes.Transparent, Cursor = Cursors.Hand, Padding = new Thickness(6, 2, 6, 2), VerticalAlignment = VerticalAlignment.Center };
        b.MouseLeftButtonUp += (s, e) => { e.Handled = true; onClick(); };
        return b;
    }

    static DockPanel Row(UIElement left, UIElement right)
    {
        var row = new DockPanel();
        DockPanel.SetDock(right, Dock.Right);
        row.Children.Add(right);
        row.Children.Add(left);
        return row;
    }

    public static UIElement Saves(MenuState state, Chat chat, Theme theme)
    {
        var all = new StackPanel();
        all.Children.Add(Draw.Text(chat == null ? "Open a Code chat first" : "Save points: " + Path.GetFileName((chat.Folder ?? "").TrimEnd('\\')), theme.Text, 12, true));
        if (chat == null || string.IsNullOrEmpty(chat.Folder)) return Frame(all, 340, theme);
        List<SavePoint> saves;
        try { saves = SavePoint.List(chat.Folder); } catch (IOException) { saves = new List<SavePoint>(); }
        if (saves.Count == 0) all.Children.Add(Gap(Draw.Text("None yet. The button saves a copy of the whole project.", theme.Dim, 11), 5));
        var list = new StackPanel();
        foreach (SavePoint each in saves)
        {
            SavePoint save = each;
            var left = Draw.Text(save.At.Date == DateTime.Today ? "Today " + save.At.ToString("HH:mm") : save.At.ToString("d MMM HH:mm", CultureInfo.InvariantCulture), theme.Text, 12);
            if (save.Label != "") left.Inlines.Add(new System.Windows.Documents.Run("  " + save.Label) { Foreground = theme.Dim, FontSize = 11 });
            left.VerticalAlignment = VerticalAlignment.Center;
            bool isAsked = state.Asked == save.File;
            list.Children.Add(Gap(Row(left, Small(isAsked ? "Sure? Click again" : "Put back", isAsked ? Draw.Of(Red) : Draw.Of(Blue), delegate
            {
                if (isAsked) { state.Asked = null; state.PutBack(save); } else { state.Asked = save.File; state.Changed(); }
            })), 2));
        }
        all.Children.Add(Gap(new Border { Child = Scroll(list, 230) }, 5));
        all.Children.Add(Gap(Wrapped("Putting one back saves how things are now first, so you can undo it. Keeps the last 8. Leaves out files over 100 MB and folders like node_modules.", theme.Dim), 8));
        all.Children.Add(Go("Make a save point", state.MakeSave));
        return Frame(all, 340, theme);
    }

    public static UIElement SyncMenu(MenuState state, Chat chat, Sync sync, Theme theme)
    {
        var all = new StackPanel();
        string folder = chat == null || string.IsNullOrEmpty(chat.Folder) ? null : chat.Folder;
        all.Children.Add(Draw.Text(folder == null ? "Open a Code chat first" : "Sync from GitHub: " + Path.GetFileName(folder.TrimEnd('\\')), theme.Text, 12, true));
        if (folder == null) return Frame(all, 340, theme);
        string typed = sync.UrlFor(folder);
        all.Children.Add(LineBox("GitHub link", typed, 300, theme, v => typed = v, delegate { if (typed.Trim() == "" || Sync.Parse(typed) != null) sync.SetUrl(folder, typed); }));
        Sync.Outcome last = state.SyncedFolder == folder ? state.Synced : null;
        if (state.SyncedFolder == folder && state.SyncWords != "") all.Children.Add(Gap(Wrapped(state.SyncWords, theme.Text), 9));
        if (last != null && last.Kept.Count > 0)
        {
            var list = new StackPanel();
            foreach (string at in last.Kept.Take(100)) list.Children.Add(Draw.Text(at, theme.Dim, 11));
            all.Children.Add(Gap(Row(Draw.Text("Not updated, yours is different (" + last.Kept.Count + ")", theme.Text, 12), Small(state.Asked == "sync" ? "Sure? Click again" : "Use GitHub's", state.Asked == "sync" ? Draw.Of(Red) : Draw.Of(Blue), delegate
            {
                if (state.Asked == "sync") { state.Asked = null; state.RunSync(true); } else { state.Asked = "sync"; state.Changed(); }
            })), 9));
            all.Children.Add(Gap(new Border { Child = Scroll(list, 110) }, 3));
        }
        if (last != null && last.Unsafe.Count > 0) all.Children.Add(Gap(Wrapped("Left out for safety: " + string.Join(", ", last.Unsafe.Take(5)), theme.Dim), 6));
        all.Children.Add(Go("Sync now", delegate
        {
            if (Sync.Parse(typed) == null) { state.SyncedFolder = folder; state.Synced = null; state.SyncWords = "That isn't a GitHub project link. It looks like github.com/name/project"; state.Changed(); return; }
            sync.SetUrl(folder, typed);
            state.RunSync(false);
        }));
        all.Children.Add(Gap(Wrapped("Makes a save point first, and leaves files you changed alone. Public projects only.", theme.Dim), 7));
        return Frame(all, 340, theme);
    }

    static readonly string[][] Starters =
    {
        new[] { "Explain", "\uE82F", "Explain what you just did in this chat in simple words, and what it means for me. Keep it short." },
        new[] { "Test it", "\uE8FB", "Test what you just made for real, the way I would use it. Tell me what works and what doesn't, and don't fix anything yet." },
        new[] { "Clean up", "\uE790", "Look for things in this project that are no longer used or are there twice. Show me the list and wait for my OK before you remove anything." }
    };

    public static UIElement Mine(MenuState state, Chat chat, Theme theme)
    {
        Choices c = state.Choices;
        var all = new StackPanel();
        var tabs = new StackPanel { Orientation = Orientation.Horizontal };
        tabs.Children.Add(Tab("My buttons", !state.IsOnKeys, theme, delegate { state.IsOnKeys = false; state.Changed(); }));
        tabs.Children.Add(Tab("Keys", state.IsOnKeys, theme, delegate { state.IsOnKeys = true; state.Editing = null; state.Changed(); }));
        all.Children.Add(tabs);
        if (state.IsOnKeys) all.Children.Add(KeyList(state, theme));
        else if (state.Editing != null) all.Children.Add(Edit(state, theme));
        else
        {
            var list = new StackPanel();
            for (int i = 0; i < c.Own.Count; i++)
            {
                OwnButton own = c.Own[i];
                var name = new StackPanel { Orientation = Orientation.Horizontal };
                name.Children.Add(Glyph(own.Icon, theme.Text));
                TextBlock words = Draw.Text(own.Name, theme.Text, 12);
                words.Margin = new Thickness(9, 0, 0, 0);
                name.Children.Add(words);
                var ends = new StackPanel { Orientation = Orientation.Horizontal };
                int at = i;
                if (i > 0) ends.Children.Add(Small("up", theme.Dim, delegate { c.Own.RemoveAt(at); c.Own.Insert(at - 1, own); c.Save(); state.Changed(); }));
                ends.Children.Add(Small("change", Draw.Of(Blue), delegate { state.Editing = own; state.Draft = new OwnButton { Name = own.Name, Icon = own.Icon, Text = own.Text }; state.Changed(); }));
                list.Children.Add(Clickable(Row(name, ends), theme, own.Text, delegate { state.Press(own); }));
            }
            all.Children.Add(Gap(list, 8));
            all.Children.Add(Gap(Draw.Text(c.Own.Count == 0 ? "Turn a prompt you use a lot into a button. Some to start with:" : "The first two also show in the title bar", theme.Dim, 11), 5));
            if (c.Own.Count == 0)
                foreach (string[] each in Starters)
                {
                    string[] s = each;
                    var row = new StackPanel { Orientation = Orientation.Horizontal };
                    row.Children.Add(Glyph(s[1], theme.Text));
                    TextBlock words = Draw.Text(s[0], theme.Text, 12);
                    words.Margin = new Thickness(9, 0, 0, 0);
                    row.Children.Add(words);
                    all.Children.Add(Gap(new Border { Child = Clickable(Row(row, Draw.Text("add", Draw.Of(Blue), 11)), theme, s[2], delegate { c.Own.Add(new OwnButton { Name = s[0], Icon = s[1], Text = s[2] }); c.Save(); state.Changed(); }) }, 2));
                }
            if (c.Own.Count < OwnButton.Most)
                all.Children.Add(Go("Make a button", delegate { state.Editing = new OwnButton(); state.Draft = new OwnButton { Icon = Glyphs[0] }; state.Changed(); }));
            TextBlock where = Draw.Text(chat == null ? "Open a Code chat to use them" : "Sends to: " + chat.Title, theme.Dim, 11);
            where.HorizontalAlignment = HorizontalAlignment.Center;
            all.Children.Add(Gap(where, 6));
        }
        return Frame(all, 340, theme);
    }

    static UIElement Edit(MenuState state, Theme theme)
    {
        Choices c = state.Choices;
        OwnButton draft = state.Draft;
        bool isOld = c.Own.Contains(state.Editing);
        var all = new StackPanel();
        all.Children.Add(LineBox("Name", draft.Name, OwnButton.LongestName, theme, v => draft.Name = v, delegate { }));
        var icons = new StackPanel();
        icons.Children.Add(Draw.Text("Icon", theme.Dim, 11));
        var row = new WrapPanel { Margin = new Thickness(0, 4, 0, 0) };
        foreach (string each in Glyphs)
        {
            string sign = each;
            bool isOn = draft.Icon == sign;
            var chip = new Border { Child = Glyph(sign, isOn ? Brushes.White : theme.Text), Background = isOn ? Draw.Of("#2F6BD8") : theme.Raised, CornerRadius = new CornerRadius(7), Padding = new Thickness(7, 6, 7, 6), Margin = new Thickness(0, 0, 3, 3), Cursor = Cursors.Hand };
            chip.MouseLeftButtonUp += delegate { draft.Icon = sign; state.Changed(); };
            row.Children.Add(chip);
        }
        icons.Children.Add(row);
        all.Children.Add(Gap(icons, 11));
        all.Children.Add(Box("Prompt it sends", draft.Text, theme, v => draft.Text = v, delegate { }));
        ((TextBox)((StackPanel)all.Children[2]).Children[1]).Height = 110;
        TextBlock missing = Draw.Text("", Draw.Of(Red), 11);
        all.Children.Add(Gap(missing, 5));
        all.Children.Add(Gap((Border)Go("Save", delegate
        {
            if (draft.Name.Trim() == "" || draft.Text.Trim() == "") { missing.Text = "Give it a name and a prompt first"; return; }
            state.Editing.Name = draft.Name.Trim(); state.Editing.Icon = draft.Icon; state.Editing.Text = draft.Text.Trim();
            if (!isOld) c.Own.Add(state.Editing);
            state.Editing = null; c.Save(); state.Changed();
        }), 6));
        all.Children.Add(Gap((Border)Row2(Small("Back", theme.Dim, delegate { state.Editing = null; state.Changed(); }),
            isOld ? Small("Delete", Draw.Of(Red), delegate { c.Own.Remove(state.Editing); state.Editing = null; c.Save(); state.Changed(); }) : new Border()), 6));
        return all;
    }

    static UIElement Row2(UIElement left, UIElement right)
    {
        ((FrameworkElement)left).HorizontalAlignment = HorizontalAlignment.Left;
        return new Border { Child = Row(left, right) };
    }

    static UIElement KeyList(MenuState state, Theme theme)
    {
        Choices c = state.Choices;
        Keys keys = c.Keys;
        var all = new StackPanel();
        for (int i = 0; i < Keys.Actions.Length; i++)
        {
            string action = Keys.Actions[i], name = action;
            if (action.StartsWith("My button ")) { int n = i - 6; name = n < c.Own.Count ? c.Own[n].Name : action; }
            var left = Draw.Text(name, theme.Text, 12);
            left.VerticalAlignment = VerticalAlignment.Center;
            if (keys.Taken.Contains(action)) left.Inlines.Add(new System.Windows.Documents.Run("  used by another app") { Foreground = Draw.Of(Red), FontSize = 11 });
            var box = new TextBox
            {
                Text = Keys.Show(keys.Chosen[action]), IsReadOnly = true, IsReadOnlyCaretVisible = false, Width = 118, TextAlignment = TextAlignment.Center, Cursor = Cursors.Hand,
                Background = theme.Raised, Foreground = theme.Text, BorderBrush = theme.Line, BorderThickness = new Thickness(1), Padding = new Thickness(4, 3, 4, 3), FontSize = 12,
                FontFamily = new FontFamily("Segoe UI Variable Text, Segoe UI")
            };
            box.GotKeyboardFocus += delegate { keys.IsPaused = true; state.KeysChanged(); box.Text = "press keys"; box.BorderBrush = Draw.Of(Blue); };
            box.LostKeyboardFocus += delegate { keys.IsPaused = false; box.Text = Keys.Show(keys.Chosen[action]); box.BorderBrush = theme.Line; };
            box.PreviewKeyDown += (s, e) =>
            {
                e.Handled = true;
                Key key = e.Key == Key.System ? e.SystemKey : e.Key;
                string combo = key == Key.Back || key == Key.Delete ? "" : Keys.Name(Keyboard.Modifiers, key);
                if (key == Key.Escape) { Keyboard.ClearFocus(); return; }
                if (combo == null)
                {
                    bool isHeld = key == Key.LeftCtrl || key == Key.RightCtrl || key == Key.LeftAlt || key == Key.RightAlt || key == Key.LeftShift || key == Key.RightShift;
                    if (!isHeld) box.Text = "use two + a key";
                    return;
                }
                keys.Set(action, combo);
                c.Save();
                Keyboard.ClearFocus();
                state.Changed();
            };
            all.Children.Add(Gap((Border)Row2(left, box), 5));
        }
        all.Children.Add(Gap(Wrapped("Click one and press new keys, such as Ctrl+Alt+K. Backspace turns it off. They only work while Claude is in front.", theme.Dim), 9));
        return Gap(all, 6);
    }
}
