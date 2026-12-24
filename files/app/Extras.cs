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
    /// <summary>How many files are not in a copy just made: over 100 MB, in use, or with a name Windows can't open.</summary>
    public int LeftOut { get { return left.Count; } }
    List<string> left = new List<string>();
    /// <summary>The files in a copy just made, with their size and time then.</summary>
    readonly Dictionary<string, string> held = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase);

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
        if (full.Equals(Path.GetPathRoot(full).TrimEnd('\\') + "\\", StringComparison.OrdinalIgnoreCase)) throw new Trouble("This chat's folder is not a project folder");
        if ((Root + "\\").StartsWith(full, StringComparison.OrdinalIgnoreCase) || full.StartsWith(Root + "\\", StringComparison.OrdinalIgnoreCase)) throw new Trouble("This chat's folder is not a project folder");
        return full;
    }

    [StructLayout(LayoutKind.Sequential, CharSet = CharSet.Unicode, Pack = 4)]
    struct Found
    {
        public uint Attributes; public long Made, Used, Written; public uint SizeHigh, SizeLow, Tag, Other;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 260)] public string Name;
        [MarshalAs(UnmanagedType.ByValTStr, SizeConst = 14)] public string ShortName;
    }
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindFirstFileW(string path, out Found found);
    [DllImport("kernel32.dll")] static extern bool FindClose(IntPtr find);

    /// <summary>A symbolic link or junction. Files of OneDrive and the like have the same mark but are the person's own.</summary>
    static bool IsLink(string path)
    {
        Found found;
        IntPtr find = FindFirstFileW(path, out found);
        if (find == new IntPtr(-1)) return false;
        FindClose(find);
        return (found.Attributes & (uint)FileAttributes.ReparsePoint) != 0 && (found.Tag & 0x20000000) != 0;
    }

    /// <summary>The path goes through a link, so it is really a file somewhere else.</summary>
    internal static bool HasLink(string root, string path)
    {
        for (string p = path; p.Length > root.Length; p = Path.GetDirectoryName(p)) if (IsLink(p)) return true;
        return false;
    }

    static string Stamp(FileInfo f) { return f.Length + " " + f.LastWriteTimeUtc.Ticks; }

    /// <summary>Whether this file, as it is now, is in the copy just made, so it can be written over.</summary>
    internal bool Holds(string at, string path) { string stamp; return held.TryGetValue(at, out stamp) && stamp == Stamp(new FileInfo(path)); }

    static void Remove(string path) { try { System.IO.File.Delete(path); } catch (IOException) { } catch (UnauthorizedAccessException) { } }

    /// <summary>Takes the room on the disk first, so a full disk does not leave half a file.</summary>
    internal static void Write(string to, byte[] data)
    {
        bool isNew = !System.IO.File.Exists(to), isOpen = false;
        try
        {
            using (var f = new FileStream(to, FileMode.OpenOrCreate, FileAccess.Write, FileShare.Read))
            {
                isOpen = true;
                if (data.Length > f.Length) f.SetLength(data.Length);
                f.Write(data, 0, data.Length);
                f.SetLength(data.Length);
            }
        }
        catch (IOException) { if (isNew && isOpen) Remove(to); throw; }
    }

    /// <summary>Windows reads "..." or "a." as another name, so such a file can't be told from its neighbor, and such a folder never ends.</summary>
    static bool IsOdd(string name) { return name.EndsWith(".") || name.EndsWith(" "); }

    static IEnumerable<FileInfo> Walk(DirectoryInfo dir, List<string> odd, bool isTop = true)
    {
        FileInfo[] files = null;
        DirectoryInfo[] dirs = null;
        for (int turn = 0; dirs == null; turn++)
            try { files = dir.GetFiles(); dirs = dir.GetDirectories(); }
            catch (DirectoryNotFoundException) { if (isTop) throw; break; } // Gone since its parent was read.
            catch (UnauthorizedAccessException) { if (isTop || turn == 3) throw; System.Threading.Thread.Sleep(20); } // As Windows also says of a folder that is just being deleted.
        if (dirs == null) yield break;
        foreach (string name in files.Select(f => f.Name).Concat(dirs.Select(d => d.Name)).Where(IsOdd)) odd.Add(Path.Combine(dir.FullName, "x").TrimEnd('x') + name);
        foreach (FileInfo f in files) if (!IsOdd(f.Name) && ((f.Attributes & FileAttributes.ReparsePoint) == 0 || !IsLink(f.FullName))) yield return f;
        foreach (DirectoryInfo d in dirs)
            if (!IsOdd(d.Name) && (((d.Attributes & FileAttributes.ReparsePoint) == 0 || !IsLink(d.FullName)) && !Skipped.Contains(d.Name, StringComparer.OrdinalIgnoreCase)))
                foreach (FileInfo f in Walk(d, odd, false)) yield return f;
    }

    internal static byte[] Read(string path)
    {
        using (var f = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
        return Take(f, f.Length);
    }

    /// <summary>All of a stream, in one array of the size it is said to have: a growing one takes three times the memory.</summary>
    static byte[] Take(Stream s, long size)
    {
        var data = new byte[size <= BiggestFile ? size : 0]; // What a download says of itself is not believed when it is huge.
        int got = 0;
        for (int n; got < data.Length && (n = s.Read(data, got, data.Length - got)) > 0;) got += n;
        if (got < data.Length) { Array.Resize(ref data, got); return data; }
        int more = s.ReadByte();
        if (more < 0) return data;
        using (var m = new MemoryStream()) { m.Write(data, 0, got); m.WriteByte((byte)more); s.CopyTo(m); return m.ToArray(); }
    }

    static bool IsSame(string path, byte[] data)
    {
        if (new FileInfo(path).Length != data.Length) return false;
        byte[] mine = Read(path);
        if (mine.Length != data.Length) return false;
        for (int i = 0; i < mine.Length; i++) if (mine[i] != data[i]) return false;
        return true;
    }

    /// <summary>Copies the project's files into a new zip. Files left out are listed beside it.</summary>
    public static SavePoint Save(string folder, string label, string keep = null)
    {
        long most;
        SavePoint made = Make(folder, label, keep, out most);
        if (most > 4 << 20) GC.Collect(); // The overlay is idle most of the time, so the memory of big files would stay taken.
        return made;
    }

    [System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.NoInlining)]
    static SavePoint Make(string folder, string label, string keep, out long most)
    {
        string root = Check(folder);
        lock (one)
        {
            List<FileInfo> files;
            var left = new List<string>();
            try { files = Walk(new DirectoryInfo(root), left).ToList(); }
            catch (UnauthorizedAccessException) { throw new Trouble("Windows doesn't let me read all of this folder"); }
            catch (PathTooLongException) { throw new Trouble("A file path in this folder is too long to save"); }
            left = left.Select(f => f.Substring(root.Length).Replace('\\', '/')).ToList();
            if (files.Sum(f => f.Length > BiggestFile ? 0 : f.Length) > BiggestFolder) throw new Trouble("This folder is over 1 GB, too big to save");
            most = files.Select(f => f.Length <= BiggestFile ? f.Length : 0).DefaultIfEmpty().Max();
            string place = Place(root);
            Directory.CreateDirectory(place);
            foreach (string half in Directory.GetFiles(place, "*.tmp")) Remove(half); // The overlay was closed while it saved.
            DateTime now = DateTime.Now;
            Func<string> named = () => Path.Combine(place, now.ToString("yyyy-MM-dd HH.mm.ss.fff", CultureInfo.InvariantCulture) + (label == "" ? "" : " " + label));
            while (System.IO.File.Exists(named() + ".zip")) now = now.AddMilliseconds(1); // Windows' clock can stand still for 16 ms.
            string name = named();
            var made = new SavePoint { File = name + ".zip", Label = label, At = now, left = left };
            try
            {
                using (var to = new FileStream(name + ".tmp", FileMode.Create))
                using (var zip = new ZipArchive(to, ZipArchiveMode.Create, false, Encoding.UTF8))
                foreach (Got g in Ahead(files))
                {
                    FileInfo f = g.File;
                    string at = f.FullName.Substring(root.Length).Replace('\\', '/'), stamp = g.Stamp;
                    byte[] data = g.Data;
                    if (data == null) { left.Add(at); continue; }
                    made.held[at] = stamp;
                    ZipArchiveEntry e = zip.CreateEntry(at, CompressionLevel.Fastest);
                    if (f.LastWriteTime.Year >= 1980 && f.LastWriteTime.Year < 2100) e.LastWriteTime = f.LastWriteTime;
                    using (Stream s = e.Open()) s.Write(data, 0, data.Length);
                }
            }
            catch (Exception) { Remove(name + ".tmp"); throw; }
            if (left.Count > 0) System.IO.File.WriteAllLines(name + ".left-out.txt", left);
            System.IO.File.Move(name + ".tmp", name + ".zip");
            foreach (SavePoint old in List(folder).Skip(Most))
                if (old.File != made.File && (keep == null || !old.File.Equals(keep, StringComparison.OrdinalIgnoreCase)))
                {
                    Remove(old.File);
                    Remove(Beside(old.File));
                }
            return made;
        }
    }

    class Got { public FileInfo File; public string Stamp = ""; public byte[] Data; }

    /// <summary>The files in order, read a few at a time: the first look at a new file mostly waits, for the virus scanner. Data stays null when it can't be read.</summary>
    static IEnumerable<Got> Ahead(List<FileInfo> files)
    {
        for (int from = 0; from < files.Count;)
        {
            var part = new List<Got>();
            for (long size = 0; from < files.Count && part.Count < 64 && (part.Count == 0 || size + files[from].Length < 16 << 20); from++) { size += files[from].Length; part.Add(new Got { File = files[from] }); }
            System.Threading.Tasks.Parallel.ForEach(part, new System.Threading.Tasks.ParallelOptions { MaxDegreeOfParallelism = 4 }, g =>
            {
                try { g.File.Refresh(); g.Stamp = Stamp(g.File); if (g.File.Length <= BiggestFile) g.Data = Read(g.File.FullName); }
                catch (IOException) { } catch (UnauthorizedAccessException) { } catch (ArgumentException) { } catch (NotSupportedException) { } // The last two for a name like "nul".
            });
            for (int i = 0; i < part.Count; i++) { yield return part[i]; part[i] = null; }
        }
    }

    static string Beside(string zip) { return zip.Substring(0, zip.Length - 4) + ".left-out.txt"; }

    /// <summary>The newest first.</summary>
    public static List<SavePoint> List(string folder)
    {
        var all = new List<SavePoint>();
        try { if (string.IsNullOrEmpty(folder) || !Directory.Exists(Place(folder))) return all; }
        catch (ArgumentException) { return all; } // Not a folder of this PC.
        catch (NotSupportedException) { return all; }
        catch (PathTooLongException) { return all; }
        foreach (string file in Directory.GetFiles(Place(folder), "*.zip"))
        {
            string name = Path.GetFileNameWithoutExtension(file);
            DateTime at;
            if (name.Length >= 23 && DateTime.TryParseExact(name.Substring(0, 23), "yyyy-MM-dd HH.mm.ss.fff", CultureInfo.InvariantCulture, DateTimeStyles.None, out at))
                all.Add(new SavePoint { File = file, At = at, Label = name.Substring(23).Trim() });
        }
        // By when they were written: the clock on the wall goes back in autumn and on a journey.
        return all.OrderByDescending(s => System.IO.File.GetLastWriteTimeUtc(s.File)).ThenByDescending(s => s.At).ToList();
    }

    /// <summary>The full path of a file from a zip, or null when it would land outside the folder or under another name.</summary>
    internal static string Inside(string root, string at)
    {
        try
        {
            string full = Path.GetFullPath(Path.Combine(root, at.Replace('/', '\\')));
            // Windows drops dots and spaces at the end of a name, so ".claude./x" would become ".claude/x".
            return full.Equals(root + at.Replace('/', '\\'), StringComparison.OrdinalIgnoreCase) && full.Length > root.Length && at.IndexOf(':') < 0 && at.IndexOf('\\') < 0 ? full : null;
        }
        catch (ArgumentException) { return null; }
        catch (NotSupportedException) { return null; }
        catch (PathTooLongException) { return null; }
    }

    static readonly System.Reflection.FieldInfo sum = typeof(ZipArchiveEntry).GetField("_crc32", System.Reflection.BindingFlags.NonPublic | System.Reflection.BindingFlags.Instance);
    static readonly uint[] sums = Enumerable.Range(0, 256).Select(n => { uint c = (uint)n; for (int i = 0; i < 8; i++) c = (c & 1) != 0 ? 0xEDB88320 ^ c >> 1 : c >> 1; return c; }).ToArray();

    /// <summary>A file from a zip. Windows' own reader does not look whether it is damaged, so that is done here.</summary>
    internal static byte[] Bytes(ZipArchiveEntry e)
    {
        byte[] data;
        using (Stream s = e.Open()) data = Take(s, e.Length);
        object told = sum == null ? null : sum.GetValue(e);
        if (!(told is uint)) return data;
        uint c = 0xFFFFFFFF;
        foreach (byte b in data) c = sums[(c ^ b) & 255] ^ c >> 8;
        if (~c != (uint)told) throw new InvalidDataException();
        return data;
    }

    /// <summary>Takes away a folder that holds only empty folders, as a file needs its name. Throws when there is a file in it.</summary>
    internal static void DropEmpty(string dir)
    {
        foreach (string d in Directory.GetDirectories(dir)) if (!IsLink(d)) DropEmpty(d);
        Directory.Delete(dir);
    }

    /// <summary>Makes the project's files as they were. What is there now is saved first. Returns how many files could not be put back.</summary>
    public static int Restore(string folder, string file)
    {
        try { return PutBack(folder, file); } finally { GC.Collect(); }
    }

    [System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.NoInlining)]
    static int PutBack(string folder, string file)
    {
        string root = Check(folder);
        SavePoint now = Save(folder, "before going back", file);
        int failed = 0;
        var then = new HashSet<string>(StringComparer.OrdinalIgnoreCase);
        using (ZipArchive zip = ZipFile.OpenRead(file)) foreach (ZipArchiveEntry e in zip.Entries) then.Add(e.FullName);
        if (System.IO.File.Exists(Beside(file)))
            foreach (string at in System.IO.File.ReadAllLines(Beside(file)))
            {
                then.Add(at);
                // Not in the save point either: counted when it is gone, or was changed since.
                string to = Inside(root, at);
                if (to != null && (!System.IO.File.Exists(to) || System.IO.File.GetLastWriteTimeUtc(to) > System.IO.File.GetLastWriteTimeUtc(file))) failed++;
            }
        foreach (string at in now.left) { string to = Inside(root, at); if (!then.Contains(at) && to != null && System.IO.File.Exists(to)) failed++; }
        // First, as an old file may need the name of a new folder. Files made since then go away, but only those that are in the copy just made.
        using (ZipArchive safe = ZipFile.OpenRead(now.File))
            foreach (ZipArchiveEntry e in safe.Entries)
                if (!then.Contains(e.FullName))
                    try
                    {
                        string to = Inside(root, e.FullName);
                        if (to == null || HasLink(root, to)) { failed++; continue; }
                        if (!System.IO.File.Exists(to)) continue;
                        if (!now.Holds(e.FullName, to)) { failed++; continue; }
                        System.IO.File.SetAttributes(to, System.IO.File.GetAttributes(to) & ~FileAttributes.ReadOnly);
                        System.IO.File.Delete(to);
                    }
                    catch (IOException) { failed++; }
                    catch (UnauthorizedAccessException) { failed++; }
        using (ZipArchive zip = ZipFile.OpenRead(file))
            foreach (ZipArchiveEntry e in zip.Entries)
            {
                string to = Inside(root, e.FullName);
                if (to == null || HasLink(root, to)) { failed++; continue; }
                try
                {
                    byte[] data = Bytes(e);
                    bool isThere = System.IO.File.Exists(to);
                    if (isThere && IsSame(to, data)) continue;
                    // Not in the copy just made (over 100 MB, in use, or changed since): what is there is the only one.
                    if (isThere && !now.Holds(e.FullName, to)) { failed++; continue; }
                    Directory.CreateDirectory(Path.GetDirectoryName(to));
                    if (Directory.Exists(to)) DropEmpty(to);
                    bool isLocked = isThere && (System.IO.File.GetAttributes(to) & FileAttributes.ReadOnly) != 0;
                    if (isLocked) System.IO.File.SetAttributes(to, System.IO.File.GetAttributes(to) & ~FileAttributes.ReadOnly);
                    try
                    {
                        Write(to, data);
                        System.IO.File.SetLastWriteTime(to, e.LastWriteTime.LocalDateTime);
                    }
                    finally { if (isLocked) System.IO.File.SetAttributes(to, System.IO.File.GetAttributes(to) | FileAttributes.ReadOnly); }
                }
                catch (InvalidDataException) { failed++; }
                catch (IOException) { failed++; }
                catch (UnauthorizedAccessException) { failed++; }
            }
        return failed;
    }
}

/// <summary>Takes the newest version of a GitHub project into a chat's folder.</summary>
class Sync
{
    /// <summary>Something of a project that is taken or left out as a whole: a kind of thing for Claude, a top folder (its key ends with /), or the files beside them (no key).</summary>
    public class Part
    {
        public string Key; public int Files; public bool IsTaken = true, IsNew;
        public SortedSet<string> Names = new SortedSet<string>(StringComparer.OrdinalIgnoreCase);
        public string Name { get { return NameOf(Key); } }
        public bool IsForClaude { get { return ForClaude.ContainsKey(Key); } }
    }

    /// <summary>What Claude acts on by itself, wherever in a project it lies.</summary>
    static readonly Dictionary<string, string> ForClaude = new Dictionary<string, string>
    {
        { ".claude/skills", "Claude skills" }, { ".claude/agents", "Claude agents" }, { ".claude/commands", "Claude commands" }, { "CLAUDE.md", "Instructions for Claude" }, { ".claude", "Other Claude files" }
    };

    /// <summary>Not taken unless the person turns them on.</summary>
    static readonly string[] StartsOff = { ".claude/skills", ".claude/agents", ".claude/commands" };

    public static string NameOf(string key) { string name; return ForClaude.TryGetValue(key, out name) ? name : key == "" ? "Files in the top folder" : key.TrimEnd('/'); }

    /// <summary>The key of the part a file belongs to, and its name in there.</summary>
    public static string PartOf(string at, out string name)
    {
        const RegexOptions Any = RegexOptions.IgnoreCase | RegexOptions.CultureInvariant;
        Match m = Regex.Match(at, "(?:^|/)\\.claude/(skills|agents|commands)/([^/]+)", Any);
        if (m.Success) { name = Regex.Replace(m.Groups[2].Value, "\\.md$", "", Any); return ".claude/" + m.Groups[1].Value.ToLowerInvariant(); }
        name = at;
        if (Regex.IsMatch(at, "(^|/)(CLAUDE(\\.local)?|AGENTS(\\.override)?)\\.md$|(^|/)\\.claude/rules/", Any)) return "CLAUDE.md";
        if (Regex.IsMatch(at, "(^|/)\\.claude(-plugin)?(/|$)", Any)) return ".claude";
        int cut = at.IndexOf('/');
        return cut < 0 ? "" : at.Substring(0, cut + 1);
    }

    public class Outcome { /// <summary>Set when the person has to choose first. Nothing was written then.</summary>
        public List<Part> Ask; public int New, Changed, Removed; public List<string> Kept = new List<string>(), Unsafe = new List<string>(); public int Failed; public bool IsUpToDate { get { return New + Changed + Removed + Failed == 0; } } }

    /// <summary>Parts is what the person chose to take or leave out; null when they were not asked yet.</summary>
    class Link { public Dictionary<string, bool> Parts; public string Url; public Dictionary<string, string> Files = new Dictionary<string, string>(StringComparer.OrdinalIgnoreCase); }

    readonly string file;
    readonly Dictionary<string, Link> links = new Dictionary<string, Link>(StringComparer.OrdinalIgnoreCase);
    const long MostBytes = 300L * 1024 * 1024;

    public Sync(string file)
    {
        this.file = file;
        object map = Settings.Read(file);
        foreach (var pair in map as Dictionary<string, object> ?? new Dictionary<string, object>())
        {
            var link = new Link { Url = Reader.Str(pair.Value, "url") };
            foreach (var f in Reader.Get(pair.Value, "files") as Dictionary<string, object> ?? new Dictionary<string, object>()) link.Files[f.Key] = f.Value as string ?? "";
            var parts = Reader.Get(pair.Value, "parts") as Dictionary<string, object>;
            if (parts != null) { link.Parts = NoParts(); foreach (var p in parts) if (p.Value is bool) link.Parts[p.Key] = (bool)p.Value; }
            links[pair.Key] = link;
        }
    }

    static Dictionary<string, bool> NoParts() { return new Dictionary<string, bool>(StringComparer.OrdinalIgnoreCase); }

    void Save()
    {
        var map = links.ToDictionary(l => l.Key, l =>
        {
            var link = new Dictionary<string, object> { { "url", l.Value.Url }, { "files", l.Value.Files } };
            if (l.Value.Parts != null) link["parts"] = l.Value.Parts;
            return (object)link;
        });
        Settings.Write(file, map);
    }

    static string Key(string folder)
    {
        try { return Path.GetFullPath(folder).TrimEnd('\\'); }
        catch (ArgumentException) { return folder; } // Not a folder of this PC.
        catch (NotSupportedException) { return folder; }
        catch (PathTooLongException) { return folder; }
    }

    /// <summary>In a worktree, as Claude makes them, .git is a file.</summary>
    public static bool UsesGit(string folder) { string git = Path.Combine(folder, ".git"); return Directory.Exists(git) || File.Exists(git); }

    /// <summary>Owner, project and branch out of a GitHub link; null when it is not one.</summary>
    public static string[] Parse(string url)
    {
        Match m = Regex.Match((url ?? "").Trim(), "^(?:https?://)?(?:www\\.)?github\\.com/([A-Za-z0-9-]{1,39})/([A-Za-z0-9._-]{1,100}?)(?:\\.git)?(?:/tree/([\\w./@+()%-]{1,200}?))?/?(?:[?#].*)?$", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant);
        string branch = Uri.UnescapeDataString(m.Groups[3].Value);
        if (!m.Success || m.Groups[2].Value.Trim('.') == "" || branch.Contains("..") || branch.Any(c => c < 33 || "\\?*:[~^".IndexOf(c) >= 0)) return null;
        return new[] { m.Groups[1].Value, m.Groups[2].Value, branch != "" ? branch : "HEAD" };
    }

    public string UrlFor(string folder) { Link l; return !string.IsNullOrEmpty(folder) && links.TryGetValue(Key(folder), out l) ? l.Url : ""; }

    /// <summary>Another project's link starts afresh: nothing in the folder counts as taken from it yet.</summary>
    public void SetUrl(string folder, string url)
    {
        url = url.Trim();
        if (url == UrlFor(folder)) return;
        string[] was = Parse(UrlFor(folder)), now = Parse(url);
        bool isSame = was != null && now != null && string.Equals(string.Join("/", was), string.Join("/", now), StringComparison.OrdinalIgnoreCase);
        lock (links) { if (isSame) links[Key(folder)].Url = url; else if (url == "") links.Remove(Key(folder)); else links[Key(folder)] = new Link { Url = url }; Save(); }
    }

    /// <summary>The names of what the person leaves out of this folder's project; null when they were not asked yet.</summary>
    public List<string> LeftOut(string folder)
    {
        Link link;
        if (string.IsNullOrEmpty(folder) || !links.TryGetValue(Key(folder), out link) || link.Parts == null) return null;
        return link.Parts.Where(p => !p.Value).Select(p => NameOf(p.Key)).ToList();
    }

    /// <summary>Keeps what the person chose for this folder's project.</summary>
    public void Choose(string folder, IEnumerable<Part> parts)
    {
        string root = Path.GetFullPath(folder).TrimEnd('\\') + "\\", name;
        lock (links)
        {
            Link link = links[Key(folder)];
            if (link.Parts == null) link.Parts = NoParts();
            foreach (Part part in parts)
            {
                bool was;
                // Wanted again: a file of it that is gone was not deleted to keep it out for good.
                if (part.IsTaken && link.Parts.TryGetValue(part.Key, out was) && !was)
                    foreach (string at in link.Files.Keys.Where(k => string.Equals(PartOf(k, out name), part.Key, StringComparison.OrdinalIgnoreCase) && !File.Exists(root + k.Replace('/', '\\'))).ToList()) link.Files.Remove(at);
                link.Parts[part.Key] = part.IsTaken;
            }
            Save();
        }
    }

    static bool IsLeftOut(Link link, string at) { bool isTaken; string name; return link.Parts != null && link.Parts.TryGetValue(PartOf(at, out name), out isTaken) && !isTaken; }

    static List<Part> PartsOf(Link link, IEnumerable<string> files)
    {
        var parts = new Dictionary<string, Part>(StringComparer.OrdinalIgnoreCase);
        foreach (string at in files)
        {
            string name, key = PartOf(at, out name);
            Part part;
            if (!parts.TryGetValue(key, out part)) parts[key] = part = NewPart(link, key);
            part.Files++;
            part.Names.Add(name);
        }
        List<string> first = ForClaude.Keys.ToList();
        return parts.Values.OrderBy(p => p.IsForClaude ? first.IndexOf(p.Key) : p.Key != "" ? first.Count : first.Count + 1).ThenBy(p => p.Key, StringComparer.OrdinalIgnoreCase).ToList();
    }

    static Part NewPart(Link link, string key)
    {
        bool isTaken;
        bool isKnown = link.Parts != null && link.Parts.TryGetValue(key, out isTaken);
        return new Part { Key = key, IsTaken = isKnown ? link.Parts[key] : !StartsOff.Contains(key), IsNew = link.Parts != null && !isKnown };
    }

    static bool HasUnasked(Link link, List<Part> parts) { return link.Parts == null || parts.Any(p => p.IsNew); }

    /// <summary>The files of a project by their place in it. What must never be taken goes to "unsafes".</summary>
    static Dictionary<string, ZipArchiveEntry> Files(ZipArchive zip, string root, HashSet<string> there, List<string> unsafes)
    {
        if (zip.Entries.Sum(e => e.Length) > 1L << 30) throw new Trouble("That project is over 1 GB, too big for the overlay"); // A small zip can hold a huge project.
        var files = new Dictionary<string, ZipArchiveEntry>(StringComparer.OrdinalIgnoreCase);
        foreach (ZipArchiveEntry e in zip.Entries)
        {
            int cut = e.FullName.IndexOf('/'); // GitHub puts all in one folder, named after the project.
            if (cut < 0 || e.FullName.EndsWith("/")) continue;
            string at = e.FullName.Substring(cut + 1), to = SavePoint.Inside(root, at);
            if (!there.Add(at)) continue; // Two names that are one file on Windows.
            if (to == null || IsUnsafe(at) || SavePoint.HasLink(root, to)) unsafes.Add(at); else files[at] = e;
        }
        return files;
    }

    /// <summary>
    /// The parts of this folder's project, to choose from; null when all of them were chosen about before, unless "always". When GitHub does
    /// not show the project, as with a private one, only the kinds of things for Claude are known: they have no files then.
    /// </summary>
    public List<Part> Look(string folder, bool always, Func<string[], byte[]> download)
    {
        Link link = links[Key(folder)];
        List<Part> parts;
        try
        {
            using (var zip = new ZipArchive(new MemoryStream(download(Parse(link.Url))), ZipArchiveMode.Read)) parts = PartsOf(link, Files(zip, Path.GetFullPath(folder).TrimEnd('\\') + "\\", new HashSet<string>(StringComparer.OrdinalIgnoreCase), new List<string>()).Keys);
            if (parts.Count == 0) throw new Trouble("That GitHub project is empty");
        }
        catch (Trouble)
        {
            if (!UsesGit(folder)) throw;
            if (link.Parts != null && !always) return null; // Chosen before. Claude is told to ask about the kinds that were not there then.
            parts = ForClaude.Keys.Select(k => NewPart(link, k)).ToList();
        }
        catch (InvalidDataException) { throw new Trouble("The download was broken. Nothing was changed"); }
        catch (ArgumentException) { throw new Trouble("This project has a file name that Windows can't use. Nothing was changed"); }
        finally { GC.Collect(); }
        return always || HasUnasked(link, parts) ? parts : null;
    }

    /// <summary>What Claude is asked in a folder that uses Git, with what the person leaves out.</summary>
    public string Words(string folder)
    {
        Link link = links[Key(folder)];
        string[] repo = Parse(link.Url);
        var not = new List<string> { ".claude/settings*.json", ".claude/hooks", ".mcp.json" };
        Func<string, string> say = key => key == "" ? "the files that lie directly in the top folder" : key == "CLAUDE.md" ? "every CLAUDE.md, CLAUDE.local.md, AGENTS.md and .claude/rules" : key == ".claude" ? "everything else in .claude and .claude-plugin folders"
            : key.EndsWith("/") ? "the top folder \"" + (key.Length > 100 ? key.Substring(0, 100) + "..." : key).Replace('"', '\'') + "\"" : "every " + key + " folder";
        if (link.Parts != null) not.AddRange(link.Parts.Where(p => !p.Value).Select(p => say(p.Key)));
        List<string> unasked = link.Parts == null ? new List<string>() : ForClaude.Keys.Where(k => !link.Parts.ContainsKey(k)).Select(say).ToList();
        return "Get the newest version of https://github.com/" + repo[0] + "/" + repo[1] + (repo[2] == "HEAD" ? "" : " (branch " + repo[2] + ")") + " from GitHub into this folder. Do not overwrite or lose anything I changed that is not on GitHub yet, and tell me in a few lines what is new.\n\n"
            + "I do not want these from GitHub. Leave them exactly as they are in this folder, and do not follow or run anything in GitHub's version of them:\n- " + string.Join("\n- ", not) + "\n\nIf you can't leave them out, change nothing and tell me why."
            + (unasked.Count == 0 ? "" : "\n\nI have not chosen about these yet. If GitHub's version has any of them, ask me before you take them:\n- " + string.Join("\n- ", unasked));
    }

    static string Sum(byte[] data) { using (var sha = SHA1.Create()) return Convert.ToBase64String(sha.ComputeHash(data)); }

    /// <summary>Settings that make Claude run or connect to things are not taken from a download.</summary>
    static bool IsUnsafe(string at) { return Regex.IsMatch(at, "(^|/)(\\.claude/(settings[^/]*\\.json|hooks/.*)|\\.mcp\\.json)$", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant) || Regex.IsMatch(at, "(^|/)\\.git(/|$)", RegexOptions.IgnoreCase | RegexOptions.CultureInvariant); }

    public static byte[] Download(string[] repo)
    {
        ServicePointManager.SecurityProtocol |= SecurityProtocolType.Tls12;
        string url = "https://codeload.github.com/" + repo[0] + "/" + repo[1] + "/zip/" + (repo[2] == "HEAD" ? "HEAD" : "refs/heads/" + string.Join("/", repo[2].Split('/').Select(Uri.EscapeDataString)));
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
                    if (m.Length > MostBytes) throw new Trouble("That project is over 300 MB, too big for the overlay");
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

    /// <summary>
    /// With takeAll, files the person changed are replaced too. A save point is made before anything is written. With asks, nothing is
    /// written while there is a part the person has not chosen about.
    /// </summary>
    public Outcome Run(string folder, bool takeAll, Func<string[], byte[]> download, bool asks = false)
    {
        try { return Take(folder, takeAll, download, asks); } finally { GC.Collect(); } // The whole project was in memory.
    }

    [System.Runtime.CompilerServices.MethodImpl(System.Runtime.CompilerServices.MethodImplOptions.NoInlining)]
    Outcome Take(string folder, bool takeAll, Func<string[], byte[]> download, bool asks)
    {
        string root = SavePoint.Check(folder);
        if (UsesGit(root)) throw new Trouble("This folder uses Git itself");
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
            {
                Dictionary<string, ZipArchiveEntry> files = Files(zip, root, there, done.Unsafe);
                if (asks && files.Count > 0)
                {
                    List<Part> parts = PartsOf(link, files.Keys);
                    if (HasUnasked(link, parts)) return new Outcome { Ask = parts };
                }
                foreach (var each in files)
                {
                    string at = each.Key, to = SavePoint.Inside(root, at);
                    if (IsLeftOut(link, at)) continue;
                    byte[] data = SavePoint.Bytes(each.Value);
                    string sum = Sum(data), last;
                    known.TryGetValue(at, out last);
                    if (!File.Exists(to))
                    {
                        // Deleted here on purpose, and the same on GitHub since: it stays deleted.
                        if (last == sum && !takeAll) continue;
                        write[at] = data;
                        continue;
                    }
                    string mine;
                    try { mine = Sum(SavePoint.Read(to)); }
                    catch (IOException) { done.Failed++; continue; }
                    catch (UnauthorizedAccessException) { done.Failed++; continue; }
                    if (mine == sum) { known[at] = sum; continue; }
                    if (mine != last && !takeAll) { done.Kept.Add(at); continue; }
                    write[at] = data;
                }
            }
        }
        catch (InvalidDataException) { throw new Trouble("The download was broken. Nothing was changed"); }
        catch (ArgumentException) { throw new Trouble("This project has a file name that Windows can't use. Nothing was changed"); }
        if (there.Count == 0) throw new Trouble("That GitHub project is empty");
        var gone = new List<string>();
        foreach (string at in known.Keys.Where(k => !there.Contains(k) && !IsLeftOut(link, k)).ToList()) // What is left out stays as it is here, also when GitHub removes it.
        {
            string to = SavePoint.Inside(root, at);
            try
            {
                if (to != null && !SavePoint.HasLink(root, to) && File.Exists(to) && Sum(SavePoint.Read(to)) == known[at]) gone.Add(at);
                else known.Remove(at);
            }
            catch (IOException) { done.Failed++; }
            catch (UnauthorizedAccessException) { done.Failed++; }
        }
        SavePoint safe = write.Count + gone.Count > 0 ? SavePoint.Save(folder, "before sync") : null;
        try
        {
            // The removed ones first, as a new file can have the name of a folder that is gone.
            foreach (string at in gone)
                try
                {
                    string to = SavePoint.Inside(root, at);
                    if (File.Exists(to) && Sum(SavePoint.Read(to)) == known[at]) { File.Delete(to); done.Removed++; }
                    for (string up = Path.GetDirectoryName(to); up.Length > root.Length && Directory.Exists(up) && !Directory.EnumerateFileSystemEntries(up).Any(); up = Path.GetDirectoryName(up)) Directory.Delete(up);
                    known.Remove(at);
                }
                catch (IOException) { done.Failed++; }
                catch (UnauthorizedAccessException) { done.Failed++; }
            foreach (var pair in write)
                try
                {
                    string to = SavePoint.Inside(root, pair.Key), last;
                    if (to == null) { done.Unsafe.Add(pair.Key); continue; } // Another name for a folder this very sync has made.
                    bool isThere = File.Exists(to);
                    known.TryGetValue(pair.Key, out last);
                    // Looked at again, as saving takes a while. The person's own version only goes when the save point has it.
                    if (isThere && Sum(SavePoint.Read(to)) != last && !(takeAll && safe.Holds(pair.Key, to))) { done.Kept.Add(pair.Key); continue; }
                    Directory.CreateDirectory(Path.GetDirectoryName(to));
                    SavePoint.Write(to, pair.Value);
                    known[pair.Key] = Sum(pair.Value);
                    if (isThere) done.Changed++; else done.New++;
                }
                catch (IOException) { done.Failed++; }
                catch (UnauthorizedAccessException) { done.Failed++; }
        }
        finally { lock (links) { link.Files = known; Save(); } } // Also when it stops halfway: what was written came from GitHub.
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
    public static readonly string[] Actions = { "GalleryWalk", "Continue with New", "Save point", "Sync", "Logistics", "Usage", "My overlay button 1", "My overlay button 2", "My overlay button 3" };
    /// <summary>Ctrl+Alt with digits, E or M types signs like @ and € on many keyboards, so those are not used here.</summary>
    static readonly string[] First = { "Ctrl+Alt+G", "Ctrl+Alt+N", "Ctrl+Alt+S", "Ctrl+Alt+Y", "Ctrl+Alt+L", "Ctrl+Alt+U", "Ctrl+Shift+F1", "Ctrl+Shift+F2", "Ctrl+Shift+F3" };

    [DllImport("user32.dll")] static extern bool RegisterHotKey(IntPtr h, int id, uint mods, uint key);
    [DllImport("user32.dll")] static extern bool UnregisterHotKey(IntPtr h, int id);
    [DllImport("user32.dll")] static extern uint GetWindowThreadProcessId(IntPtr h, IntPtr none);
    [DllImport("user32.dll")] static extern IntPtr GetKeyboardLayout(uint thread);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern int ToUnicodeEx(uint key, uint scan, byte[] held, StringBuilder text, int size, uint flags, IntPtr layout);

    public readonly Dictionary<string, string> Chosen = new Dictionary<string, string>();
    /// <summary>Those another app has already.</summary>
    public readonly HashSet<string> Taken = new HashSet<string>();
    /// <summary>Those that type a letter or sign on this keyboard, as AltGr+S does in Polish. They are left alone.</summary>
    public readonly HashSet<string> Typing = new HashSet<string>();
    IntPtr layout;
    /// <summary>True while a new combination is being pressed.</summary>
    public bool IsPaused;
    bool isOn;

    public Keys(object map)
    {
        for (int i = 0; i < Actions.Length; i++)
        {
            string v = (Reader.Get(map, Actions[i]) ?? Reader.Get(map, Actions[i].Replace("My overlay", "My"))) as string; // Their name in the first version.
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

    /// <summary>Windows sends AltGr as Ctrl+Alt, so such a key would be taken away from someone who is writing.</summary>
    internal static bool IsTyping(uint[] key, IntPtr layout)
    {
        if ((key[0] & 3) != 3) return false;
        var held = new byte[256];
        held[0x11] = held[0x12] = 0x80;
        if ((key[0] & 4) != 0) held[0x10] = 0x80;
        return ToUnicodeEx(key[1], 0, held, new StringBuilder(8), 8, 4, layout) != 0; // 4: leaves a half-typed accent as it is.
    }

    public void Listen(IntPtr h, bool on)
    {
        on = on && !IsPaused;
        IntPtr now = on ? GetKeyboardLayout(GetWindowThreadProcessId(Win.GetForegroundWindow(), IntPtr.Zero)) : layout;
        if (on == isOn && now == layout) return;
        if (on && isOn) for (int i = 0; i < Actions.Length; i++) UnregisterHotKey(h, i + 1); // Another keyboard language was picked.
        isOn = on;
        layout = now;
        if (on) { Taken.Clear(); Typing.Clear(); }
        for (int i = 0; i < Actions.Length; i++)
        {
            if (!on) { UnregisterHotKey(h, i + 1); continue; }
            uint[] key = Parse(Chosen[Actions[i]]);
            if (key != null && IsTyping(key, layout)) Typing.Add(Actions[i]);
            else if (key != null && !RegisterHotKey(h, i + 1, key[0] | 0x4000, key[1])) Taken.Add(Actions[i]);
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
        b.BorderThickness = new Thickness(1);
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

    /// <summary>A switch: blue with the knob at the right when on, gray with the knob at the left when off.</summary>
    public static Border Switch(bool isOn, Theme theme, Action onClick)
    {
        var knob = new System.Windows.Shapes.Ellipse { Width = 12, Height = 12, Fill = isOn ? Brushes.White : theme.Dim, Margin = new Thickness(2, 0, 2, 0), HorizontalAlignment = isOn ? HorizontalAlignment.Right : HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Center };
        var track = new Border { Child = knob, Width = 30, Height = 16, CornerRadius = new CornerRadius(8), Background = isOn ? Draw.Of(Blue) : theme.Line };
        // A little larger than it looks, so it is easy to hit.
        var all = new Border { Child = track, Tag = isOn ? "on" : "off", Background = Brushes.Transparent, Cursor = Cursors.Hand, Padding = new Thickness(6, 2, 0, 2), VerticalAlignment = VerticalAlignment.Center };
        all.MouseLeftButtonUp += (s, e) => { e.Handled = true; onClick(); };
        return all;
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
        if (saves.Count == 0) all.Children.Add(Gap(Draw.Text("None yet. This overlay button saves a copy of the whole project.", theme.Dim, 11), 5));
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

    static UIElement SyncTabs(MenuState state, Theme theme)
    {
        var tabs = new StackPanel { Orientation = Orientation.Horizontal };
        tabs.Children.Add(Tab("Sync", !state.IsOnPcs, theme, delegate { state.IsOnPcs = false; state.Asked = null; state.Changed(); }));
        tabs.Children.Add(Tab("My PCs", state.IsOnPcs, theme, delegate { state.IsOnPcs = true; state.Asked = null; state.PcWords = ""; state.Changed(); }));
        return tabs;
    }

    /// <summary>The Sync arrows, with a red dot at the top right when there is a new version.</summary>
    public static UIElement SyncIcon(bool hasNew, Theme theme) { return Dotted(Arrows(theme.Text), hasNew); }

    /// <summary>Three dots, one above the other: Claude's own lie side by side. The red dot is here while Sync is hidden.</summary>
    public static UIElement SettingsIcon(bool hasNew, Theme theme)
    {
        var dots = new StackPanel { Width = 10, VerticalAlignment = VerticalAlignment.Center };
        for (int i = 0; i < 3; i++) dots.Children.Add(new System.Windows.Shapes.Ellipse { Width = 2.6, Height = 2.6, Fill = theme.Text, Margin = new Thickness(0, i == 0 ? 0 : 2.2, 0, 0) });
        return Dotted(dots, hasNew);
    }

    /// <summary>What shows in the title bar.</summary>
    public static UIElement SettingsMenu(MenuState state, Theme theme)
    {
        Choices c = state.Choices;
        var all = new StackPanel();
        all.Children.Add(Draw.Text("Settings", theme.Text, 12, true));
        all.Children.Add(Gap(Draw.Text("Show in the title bar", theme.Dim, 11), 3));
        foreach (string each in Choices.Parts)
        {
            string part = each;
            bool isShown = c.Shows(part);
            Brush color = isShown ? theme.Text : theme.Dim;
            UIElement icon = part == "Sync" ? Arrows(color) : part == "GalleryWalk" ? Frames(color) : part == "Continue with New" ? Baton(color) : part == "Save point" ? Disk(color)
                : part == "Logistics" ? Road(color) : part == "Usage" ? Draw.Ring(35, isShown ? Blue : "#808080", 14) : Glyph("\uE710", color, 12);
            var name = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
            var words = Draw.Text(part, color, 12);
            words.VerticalAlignment = VerticalAlignment.Center;
            name.Children.Add(new Border { Child = icon, Width = 24 });
            name.Children.Add(words);
            ((FrameworkElement)icon).HorizontalAlignment = HorizontalAlignment.Left;
            // The whole row can be clicked, and a line sets it apart from the next.
            Action turn = delegate
            {
                if (isShown) c.Hidden.Add(part); else c.Hidden.Remove(part);
                c.Save();
                state.PartsChanged();
            };
            Border row = Clickable(Row(name, Switch(isShown, theme, turn)), theme, null, turn);
            row.Padding = new Thickness(7, 6, 7, 6);
            if (part != Choices.Parts[0]) all.Children.Add(new Border { Height = 1, Background = theme.Line });
            all.Children.Add(Gap(row, 2));
            row.Margin = new Thickness(-7, 2, -7, 2);
        }
        all.Children.Add(Gap(new Border { Height = 1, Background = theme.Line }, 0));
        all.Children.Add(Gap(Wrapped("Hidden ones still work with their keys.", theme.Dim), 9));
        if (c.Hidden.Count > 0) all.Children.Add(Go("Show all", delegate { c.Hidden.Clear(); c.Save(); state.PartsChanged(); }));
        return Frame(all, 270, theme);
    }

    static UIElement Dotted(UIElement drawing, bool hasNew)
    {
        var icon = new Grid();
        icon.Children.Add(drawing);
        if (hasNew) icon.Children.Add(new System.Windows.Shapes.Ellipse { Width = 6, Height = 6, Fill = Draw.Of(Red), HorizontalAlignment = HorizontalAlignment.Right, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, -2, -4, 0) });
        return icon;
    }

    /// <summary>Shown before anything is taken from a project that is not the overlay's own.</summary>
    static UIElement PartsMenu(MenuState state, string folder, string url, Theme theme)
    {
        string[] repo = Sync.Parse(url);
        var all = new StackPanel();
        bool isKnown = state.Parts.Any(p => p.Files > 0);
        all.Children.Add(Draw.Text("This isn't the overlay's own project", theme.Text, 13, true));
        all.Children.Add(Gap(Wrapped("The link goes to " + repo[0] + "/" + repo[1] + ". Choose what Sync may put in your folder \"" + Path.GetFileName(folder.TrimEnd('\\')) + "\".", theme.Text), 4));
        if (state.Parts.Any(p => p.IsNew)) all.Children.Add(Gap(Wrapped("It has something new since you last chose.", Draw.Of(Blue)), 4));
        var list = new StackPanel();
        Action<string, string, List<Sync.Part>> group = (title, words, parts) =>
        {
            if (parts.Count == 0) return;
            list.Children.Add(Gap(Draw.Text(title, theme.Text, 12, true), list.Children.Count == 0 ? 0 : 12));
            list.Children.Add(Gap(Wrapped(words, theme.Dim), 1));
            foreach (Sync.Part each in parts)
            {
                Sync.Part part = each;
                var name = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
                TextBlock line = Draw.Text(part.Name, part.IsTaken ? theme.Text : theme.Dim, 12);
                if (part.Files > 0) line.Inlines.Add(new System.Windows.Documents.Run("  " + part.Files + (part.Files == 1 ? " file" : " files")) { Foreground = theme.Dim, FontSize = 11 });
                if (part.IsNew) line.Inlines.Add(new System.Windows.Documents.Run("  New") { Foreground = Draw.Of(Blue), FontSize = 11 });
                name.Children.Add(line);
                if (part.Names.Count > 0 && (part.IsForClaude || part.Key == "")) name.Children.Add(Draw.Text(string.Join(", ", part.Names.Take(12)) + (part.Names.Count > 12 ? ", ..." : ""), theme.Dim, 11));
                Action turn = delegate { part.IsTaken = !part.IsTaken; state.Changed(); };
                Border row = Clickable(Row(name, Switch(part.IsTaken, theme, turn)), theme, part.Files > 0 ? string.Join("\n", part.Names.Take(30)) + (part.Names.Count > 30 ? "\n..." : "") : null, turn);
                row.Padding = new Thickness(7, 5, 7, 5);
                row.Margin = new Thickness(-7, 2, -7, 0);
                list.Children.Add(row);
            }
        };
        group("Things Claude acts on", "These can make Claude run things on your PC, so skills, agents and commands start off. Only take them from people you trust.", state.Parts.Where(p => p.IsForClaude).ToList());
        group("The project's files", "Everything else in the project.", state.Parts.Where(p => !p.IsForClaude).ToList());
        // As high as it was, also after a click on a switch.
        ScrollViewer view = Scroll(list, 330);
        view.ScrollChanged += delegate { if (view.IsLoaded) state.PartsAt = view.VerticalOffset; };
        view.Loaded += delegate { view.ScrollToVerticalOffset(state.PartsAt); };
        all.Children.Add(Gap(new Border { Child = view }, 11));
        if (!isKnown) all.Children.Add(Gap(Wrapped("GitHub doesn't show me what is in this project, so I can only ask about these. All its other files come along.", theme.Dim), 9));
        all.Children.Add(Gap(Wrapped("Never taken: Claude settings, hooks and .mcp.json. What you leave out stays as it is in your folder.", theme.Dim), 9));
        bool isAny = !isKnown || state.Parts.Any(p => p.IsTaken);
        all.Children.Add(Go(isAny ? "Sync what is on" : "Turn on at least one", delegate { if (isAny) state.Chosen(folder, url); }));
        var cancel = Small("Cancel, get nothing", theme.Dim, delegate { state.Parts = null; state.Changed(); });
        ((Border)cancel).HorizontalAlignment = HorizontalAlignment.Center;
        all.Children.Add(Gap((Border)cancel, 7));
        return Frame(all, 340, theme);
    }

    /// <summary>The choice for a made-up project, for the picture of all menus.</summary>
    public static UIElement SampleParts(Chat chat, Theme theme)
    {
        const string Url = "https://github.com/someone/web-shop";
        var parts = new List<Sync.Part>
        {
            new Sync.Part { Key = ".claude/skills", Files = 5, Names = { "deploy", "tidy-up" }, IsTaken = false }, new Sync.Part { Key = ".claude/commands", Files = 1, Names = { "release" }, IsTaken = false }, new Sync.Part { Key = "CLAUDE.md", Files = 1, Names = { "CLAUDE.md" } },
            new Sync.Part { Key = "images/", Files = 24, Names = { "images/logo.png" } }, new Sync.Part { Key = "src/", Files = 61, Names = { "src/shop.js" } }, new Sync.Part { Key = "", Files = 3, Names = { "index.html", "package.json", "README.md" } }
        };
        return PartsMenu(new MenuState { Parts = parts }, chat.Folder, Url, theme);
    }

    public static UIElement SyncMenu(MenuState state, Chat chat, Sync sync, Theme theme)
    {
        var all = new StackPanel();
        string folder = chat == null || string.IsNullOrEmpty(chat.Folder) ? null : chat.Folder;
        string typed = sync.UrlFor(folder);
        if (state.HasChoice(folder, typed)) return PartsMenu(state, folder, typed, theme);
        if (Sync.Parse(typed) == null) typed = Update.Home;
        bool isHome = Update.IsHome(typed);
        all.Children.Add(SyncTabs(state, theme));
        if (state.HasNew) all.Children.Add(Gap(Row(Draw.Text("The latest version of the overlay is ready", theme.Text, 12, true), Small("Update", Draw.Of(Blue), delegate { state.UpdateNow(); })), 10));
        Choices c = state.Choices;
        if (c != null)
        {
            all.Children.Add(Gap(Row(Draw.Text("Auto sync", theme.Text, 12), Switch(c.IsAutoSync, theme, delegate
            {
                c.IsAutoSync = !c.IsAutoSync;
                c.Save();
                if (c.IsAutoSync && state.HasNew) state.UpdateNow(); else state.Changed();
            })), 11));
            all.Children.Add(Wrapped(c.IsAutoSync ? "Each time you open Claude, the latest version of the overlay is installed by itself." : "Turn it on to get the latest version of the overlay by itself each time you open Claude.", theme.Dim));
            all.Children.Add(Gap(new Border { Height = 1, Background = theme.Line }, 11));
        }
        all.Children.Add(Gap(Draw.Text(isHome ? "Sync the overlay" : "Sync from GitHub: " + Path.GetFileName(folder.TrimEnd('\\')), theme.Text, 12, true), 10));
        // The link of the buttons is what a project without its own link has, so it is never kept for one.
        Action keep = delegate { if (folder != null && (typed.Trim() == "" || Sync.Parse(typed) != null)) sync.SetUrl(folder, Update.IsHome(typed) ? "" : typed); };
        all.Children.Add(LineBox("GitHub link", typed, 300, theme, v => typed = v, keep));
        List<string> leftOut = isHome ? null : sync.LeftOut(folder);
        if (leftOut != null) all.Children.Add(Gap(Row(Draw.Text(leftOut.Count == 0 ? "Takes everything" : "Leaves out: " + string.Join(", ", leftOut), theme.Dim, 11), Small("Choose parts", Draw.Of(Blue), delegate { keep(); state.PickParts(folder); })), 7));
        Sync.Outcome last = state.SyncedFolder == folder ? state.Synced : null;
        if (state.SyncedFolder == folder && state.SyncWords != "") all.Children.Add(Gap(Wrapped(state.SyncWords, theme.Text), 9));
        if (last != null && last.Kept.Count > 0)
        {
            var list = new StackPanel();
            foreach (string at in last.Kept.Take(100)) list.Children.Add(Draw.Text(at, theme.Dim, 11));
            all.Children.Add(Gap(Row(Draw.Text("Not updated, yours is different (" + last.Kept.Count + ")", theme.Text, 12), Small(state.Asked == "sync" ? "Sure? Click again" : "Use GitHub's", state.Asked == "sync" ? Draw.Of(Red) : Draw.Of(Blue), delegate
            {
                if (state.Asked == "sync") { state.Asked = null; state.RunSync(true, folder); } else { state.Asked = "sync"; state.Changed(); }
            })), 9));
            all.Children.Add(Gap(new Border { Child = Scroll(list, 110) }, 3));
        }
        if (last != null && last.Unsafe.Count > 0) all.Children.Add(Gap(Wrapped("Left out for safety: " + string.Join(", ", last.Unsafe.Take(5)), theme.Dim), 6));
        all.Children.Add(Go("Sync now", delegate
        {
            if (typed.Trim() != "" && Sync.Parse(typed) == null) { state.SyncedFolder = folder; state.Synced = null; state.SyncWords = "That isn't a GitHub project link. It looks like github.com/name/project"; state.Changed(); return; }
            if (folder == null && typed.Trim() != "" && !Update.IsHome(typed)) { state.SyncedFolder = folder; state.Synced = null; state.SyncWords = "Open a Code chat first, so I know which folder it goes in."; state.Changed(); return; }
            keep();
            state.RunSync(false, folder);
        }));
        all.Children.Add(Gap(Wrapped(isHome ? "Gets the latest version of the overlay. To sync this chat's project instead, paste its GitHub link here." : "Lets you choose what to take, makes a save point first, and leaves files you changed alone. Public projects only. Empty the link to go back to the overlay.", theme.Dim), 7));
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
        tabs.Children.Add(Tab("My overlay buttons", !state.IsOnKeys, theme, delegate { state.IsOnKeys = false; state.Changed(); }));
        tabs.Children.Add(Tab("Keys", state.IsOnKeys, theme, delegate { state.IsOnKeys = true; state.Changed(); }));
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
            all.Children.Add(Gap(Draw.Text(c.Own.Count == 0 ? "Prompts you use a lot, as an overlay button:" : "The first two also show in the title bar", theme.Dim, 11), 5));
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
                all.Children.Add(Go("Make an overlay button", delegate { state.Editing = new OwnButton(); state.Draft = new OwnButton { Icon = Glyphs[0] }; state.Changed(); }));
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
            if (action.StartsWith("My overlay button ")) { int n = i - 6; name = n < c.Own.Count ? c.Own[n].Name : action; }
            var left = Draw.Text(name, theme.Text, 12);
            left.VerticalAlignment = VerticalAlignment.Center;
            string why = keys.Typing.Contains(action) ? "types a sign on your keyboard" : keys.Taken.Contains(action) ? "used by another app" : "";
            if (why != "") { left.Inlines.Add(new System.Windows.Documents.LineBreak()); left.Inlines.Add(new System.Windows.Documents.Run(why) { Foreground = Draw.Of(Red), FontSize = 11 }); }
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
                state.KeysChanged(); // Tried at once, so the list tells if another app has it.
                state.Changed();
            };
            all.Children.Add(Gap((Border)Row2(left, box), 5));
        }
        all.Children.Add(Gap(Wrapped("Click one and press new keys, such as Ctrl+Alt+K. Backspace turns it off. They only work while Claude is in front.", theme.Dim), 9));
        return Gap(all, 6);
    }
}
