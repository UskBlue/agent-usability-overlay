// Small buttons in the Claude window's title bar. This file has the usage one, with a drop-down
// that shows usage limits and every Code chat on this PC from the last 24 hours.
// It reads files Claude Code saves, looks at Claude's title bar (Look.cs), and changes nothing in Claude.
// If the person connects their PCs, over Tailscale (class Link) or in their own way (Pcs.cs), the same
// button on each swaps its list (chat names and token counts) with the others, and with nobody else.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Net;
using System.Net.Sockets;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Web.Script.Serialization;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Interop;
using System.Windows.Media;
using System.Windows.Media.Animation;
using System.Windows.Media.Imaging;
using System.Windows.Shapes;
using System.Windows.Threading;
using Path = System.IO.Path;

class Limit { public string Kind; public double Percent; public DateTime? ResetsAt; }

class Chat
{
    public string Id, Title, Color;
    /// <summary>Tokens in the last 24 hours, in the current 5-hour window, and since the chat began.</summary>
    public long Tokens, WindowTokens, TotalTokens;
    /// <summary>What the tokens in the current 5-hour window weigh for the limit: see Price.</summary>
    public double WindowCost;
    /// <summary>Estimated percent of the 5-hour limit; null while that is not known.</summary>
    public int? Percent;
    public bool IsOpen, IsWaiting, IsBusy;
    public DateTime LastAt;
    /// <summary>The app's own id for the chat, which its links take; null when it has none here.</summary>
    public string AppId;
    /// <summary>The other PC the chat is on; null for this one.</summary>
    public string Pc;
    /// <summary>The chat's project folder and saved file; null on another PC.</summary>
    public string Folder, SavedAt;
    /// <summary>The name of the project it is in: "" for none, null when an older version on another PC does not tell.</summary>
    public string Project;
    /// <summary>What tells two projects with one name apart.</summary>
    public string ProjectId;
    /// <summary>True while a usage mod that takes prompts runs in it.</summary>
    public bool CanTakePrompts;
    /// <summary>True when that mod is new enough for the person's own buttons.</summary>
    public bool CanTakeOwn;
    public List<string> Doing = new List<string>();
}

/// <summary>
/// What a model's tokens weigh for the usage limits, in dollars for a million: Anthropic's list prices. Measured on a day of readings, the 5-hour
/// limit goes up with these, not with the number of tokens. What Claude reads again on each reply is most of the tokens, but costs the least.
/// </summary>
class Price
{
    readonly double sent, again, written;
    readonly bool isMoreWhenLong;
    Price(double sent, double again, double written, bool isMoreWhenLong = false) { this.sent = sent; this.again = again; this.written = written; this.isMoreWhenLong = isMoreWhenLong; }

    // From platform.claude.com/docs/en/about-claude/pricing, 24 December 2026. The newest of a family comes first, and stands for any newer one.
    static readonly KeyValuePair<string, Price>[] List = {
        P("fable 5.2", 8, 0.2, 40), P("fable 5.1", 10, 0.25, 50), P("fable 5.0", 10, 1, 50), P("mythos 5.2", 8, 0.2, 40), P("mythos 5.1", 10, 0.25, 50), P("mythos 5.0", 10, 1, 50),
        P("opus 5.5", 4, 0.2, 20), P("opus 4.5", 5, 0.5, 25), P("opus 0.0", 15, 1.5, 75),
        P("sonnet 5.5", 2, 0.1, 10), P("sonnet 5.0", 2, 0.2, 10), P("sonnet 0.0", 3, 0.3, 15),
        new KeyValuePair<string, Price>("haiku 5.5", new Price(0.1, 0.01, 0.5, true)), P("haiku 0.0", 1, 0.1, 5) };
    static KeyValuePair<string, Price> P(string from, double sent, double again, double written) { return new KeyValuePair<string, Price>(from, new Price(sent, again, written)); }
    static readonly Price Usual = List.First(p => p.Key == "opus 5.5").Value;
    static readonly Regex Name = new Regex("(fable|mythos|opus|sonnet|haiku)-(\\d{1,2})(?!\\d)(?:-(\\d{1,2})(?!\\d))?");
    static readonly Dictionary<string, Price> known = new Dictionary<string, Price>();

    /// <summary>The price from a model's id, such as claude-opus-5-6. One it does not know counts as the usual model.</summary>
    public static Price Of(string model)
    {
        Price price;
        lock (known)
        {
            if (known.TryGetValue(model, out price)) return price;
            Match m = Name.Match(model);
            double version = !m.Success ? 0 : int.Parse(m.Groups[2].Value) + (m.Groups[3].Success ? int.Parse(m.Groups[3].Value) / 10.0 : 0);
            price = !m.Success ? null : List.Where(p => p.Key.StartsWith(m.Groups[1].Value + " ") && double.Parse(p.Key.Substring(p.Key.IndexOf(' ')), CultureInfo.InvariantCulture) <= version + 0.001).Select(p => p.Value).FirstOrDefault();
            if (known.Count < 100) known[model] = price ?? Usual;
            return price ?? Usual;
        }
    }

    /// <summary>What a reply cost, in millionths of a dollar. To save text for reading it again costs a quarter more than to send it, or twice as much when it is kept for an hour.</summary>
    public double Cost(double fresh, double saved, double savedLong, double read, double wrote)
    {
        return (sent * (fresh + 1.25 * saved + 2 * savedLong) + again * read + written * wrote) * (isMoreWhenLong && fresh + saved + savedLong + read > 100000 ? 5 : 1);
    }
}

/// <summary>The chats of one project on one PC, as a row of the usage list.</summary>
class Project
{
    public string Key, Name, Pc;
    /// <summary>Estimated percent of the 5-hour limit; null while that is not known.</summary>
    public int? Percent;
    public List<Chat> Chats;
    public long Tokens { get { return Chats.Sum(c => c.Tokens); } }
    public long WindowTokens { get { return Chats.Sum(c => c.WindowTokens); } }
    public long TotalTokens { get { return Chats.Sum(c => c.TotalTokens); } }
    public double WindowCost { get { return Chats.Sum(c => c.WindowCost); } }
    public int Waiting { get { return Chats.Count(c => c.IsWaiting); } }
    public int Busy { get { return Chats.Count(c => c.IsBusy && !c.IsWaiting); } }
    public bool IsOpen { get { return Chats.Any(c => c.IsOpen); } }

    /// <summary>The folder a chat belongs to: for a worktree, the project it was made from. "" for one the app made up for a chat without a folder.</summary>
    public static string Home(string folder)
    {
        folder = (folder ?? "").Replace('/', '\\').TrimEnd('\\');
        if (folder.IndexOf("\\scratch-workspaces\\", StringComparison.OrdinalIgnoreCase) >= 0) return "";
        int tree = folder.IndexOf("\\.claude\\worktrees\\", StringComparison.OrdinalIgnoreCase);
        return tree > 0 ? folder.Substring(0, tree) : folder;
    }
    public static string NameOf(string home) { return home.Substring(home.LastIndexOf('\\') + 1); }
}

class Snapshot
{
    public List<Limit> Limits = new List<Limit>();
    /// <summary>Nothing is known yet: the first read goes through every chat, which can take a while.</summary>
    public bool IsReading;
    public DateTime LimitsAt;
    public List<Chat> Chats = new List<Chat>();
    public List<FileUse> Files = new List<FileUse>();
    /// <summary>PCs with an older version, which leaves out most tokens.</summary>
    public HashSet<string> OldPcs = new HashSet<string>();
    /// <summary>When each other PC last wrote its list.</summary>
    public Dictionary<string, DateTime> Pcs = new Dictionary<string, DateTime>();
    /// <summary>When the 5-hour limit runs out at the present pace: null while unknown, MaxValue if it lasts.</summary>
    public DateTime? FullAt;

    public Limit Five { get { return Limits.FirstOrDefault(l => l.Kind == "five_hour"); } }
    /// <summary>Every chat the app has a record of, used lately or not. LastAt is when it was last looked at.</summary>
    public List<Chat> Known = new List<Chat>();
    Chat shown;
    /// <summary>The chat the button is about: the one on screen, or else the last one that was.</summary>
    public Chat Open { get { return Chats.FirstOrDefault(c => c.IsOpen) ?? shown ?? Chats.FirstOrDefault(c => c.Pc == null); } }

    /// <summary>Marks the chat on screen by what the window shows. Returns its id, or the last one if no chat is on screen.</summary>
    public string Show(Look look, string lastId)
    {
        if (look != null && look.IsRead)
        {
            // The window's own name goes first. Of chats with one name, it is the one last looked at.
            Chat on = look.Names.Select(n => Known.Where(c => c.Title == n).OrderByDescending(c => c.LastAt).FirstOrDefault()).FirstOrDefault(c => c != null);
            foreach (Chat c in Chats) c.IsOpen = on != null && c.Pc == null && c.Id == on.Id;
            if (on != null) lastId = on.Id;
            shown = Chats.FirstOrDefault(c => c.Pc == null && c.Id == lastId);
            Chat quiet = shown == null ? Known.FirstOrDefault(c => c.Id == lastId) : null;
            if (quiet != null) shown = new Chat { Id = quiet.Id, Title = quiet.Title, Color = "#8A8A8A", Percent = Five == null ? (int?)null : 0 };
        }
        Sort();
        return lastId;
    }

    public void Sort()
    {
        Chats = Chats.OrderBy(c => c.Pc ?? "", StringComparer.Ordinal).ThenByDescending(c => c.IsWaiting).ThenByDescending(c => c.IsOpen).ThenByDescending(c => c.WindowCost).ThenByDescending(c => c.WindowTokens).ThenByDescending(c => c.Tokens).ToList();
    }
    /// <summary>The chats by project, this PC's first. In each PC, one with a chat that waits or is on screen goes first, then the most used.</summary>
    public List<Project> Projects()
    {
        double total = Chats.Sum(c => c.WindowCost);
        // From the tokens, not the chats' own percents: those are rounded, and many small ones would add up to nothing.
        bool isKnown = Five != null && Chats.Any(c => c.Percent != null);
        var all = Chats.GroupBy(c => (c.Pc ?? "") + "|" + (c.Project == null ? "?" : c.ProjectId ?? c.Project), StringComparer.OrdinalIgnoreCase).Select(g => new Project
        {
            Key = g.Key, Pc = g.First().Pc, Chats = g.ToList(), Name = g.First().Project == null ? "Chats" : g.First().Project == "" ? "No project" : g.First().Project,
            Percent = !isKnown ? (int?)null : total == 0 ? 0 : (int)Math.Round(Five.Percent * g.Sum(c => c.WindowCost) / total)
        }).ToList();
        return all.OrderBy(p => p.Pc ?? "", StringComparer.Ordinal).ThenByDescending(p => p.Waiting > 0).ThenByDescending(p => p.IsOpen).ThenByDescending(p => p.WindowCost).ThenByDescending(p => p.WindowTokens).ThenByDescending(p => p.Tokens).ToList();
    }
    public int Waiting { get { return Chats.Count(c => c.IsWaiting && c.Pc == null); } }
    public bool IsBusy { get { return Chats.Any(c => c.IsBusy && c.Pc == null); } }
    /// <summary>True for the first minute after the 5-hour limit starts over.</summary>
    public bool IsFresh
    {
        get
        {
            if (Five == null || Five.ResetsAt == null) return false;
            double past = (DateTime.UtcNow - Five.ResetsAt.Value).TotalSeconds;
            return past >= 0 && past < 60;
        }
    }
}

/// <summary>Reads what Claude Code and the desktop app save on this PC.</summary>
class Reader
{
    /// <summary>One reply of Claude: when, all its tokens, those it was sent, and what they weigh for the limit.</summary>
    struct Reply
    {
        public DateTime At;
        public long Tokens, Sent;
        public double Cost;
        public Price Price;
        public override string ToString() { return At.Ticks + " " + Tokens + " " + Cost.ToString("R", CultureInfo.InvariantCulture); }
    }
    class Tally
    {
        public long Offset;
        /// <summary>The file's size and time when it was last opened.</summary>
        public long Size = -1;
        public DateTime Stamp;
        public Dictionary<string, Reply> Replies = new Dictionary<string, Reply>();
        public string Title = "";
        /// <summary>The name Claude gave it, for a chat the app keeps no record of.</summary>
        public string OwnTitle = "";
        /// <summary>When the person, or an app for them, last asked something.</summary>
        public DateTime AskedAt;
        public string Folder;
        /// <summary>The Claude project it is a thread of; null for a chat of its own.</summary>
        public string Project, ProjectId;
        /// <summary>Files made or changed: when last, and whether it was new.</summary>
        public Dictionary<string, KeyValuePair<DateTime, bool>> Files = new Dictionary<string, KeyValuePair<DateTime, bool>>(StringComparer.OrdinalIgnoreCase);
    }
    class AppChat { public DateTime Stamp; public string Id, Title, AppId, Folder; public double FocusedAt; }

    static readonly string[] Palette = { "#4C8DF6", "#E8833A", "#3FAF6C", "#A074E8", "#E0609B", "#2BA8A8", "#D1A12A", "#E05A4F" };
    static readonly DateTime Epoch = new DateTime(1970, 1, 1, 0, 0, 0, DateTimeKind.Utc);
    const int Chunk = 32 * 1024 * 1024, Piece = 256 * 1024;
    /// <summary>What a piece of a chat is read into, again and again: new ones would stay in memory long after.</summary>
    byte[] piece = new byte[Piece];

    readonly Dictionary<string, Tally> tallies = new Dictionary<string, Tally>();
    readonly Dictionary<string, AppChat> appChats = new Dictionary<string, AppChat>();
    readonly JavaScriptSerializer json = new JavaScriptSerializer { MaxJsonLength = int.MaxValue, RecursionLimit = 1000 };
    readonly string home = Environment.GetFolderPath(Environment.SpecialFolder.UserProfile);
    readonly string local = Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData);
    readonly string limitsFile = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "limits.json");
    readonly string historyFile = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "history.json");
    List<object> history;
    /// <summary>The line to the other PCs; null when only a picture is drawn.</summary>
    public Link Link;
    /// <summary>The same for PCs the person connected by hand.</summary>
    public Pcs Pcs;
    /// <summary>Whether another PC can ask for the chats here.</summary>
    public bool IsShared { get { return Link != null && Link.IsOn && Link.Found.Count > 0 || Pcs != null && (Pcs.Code != "" || Pcs.All.Count > 0); } }

    internal static object Get(object map, string key)
    {
        var d = map as Dictionary<string, object>;
        object value;
        return d != null && d.TryGetValue(key, out value) ? value : null;
    }
    internal static string Str(object map, string key) { return Get(map, key) as string ?? ""; }
    internal static double Num(object map, string key)
    {
        object v = Get(map, key);
        return v is int || v is long || v is decimal || v is double ? Convert.ToDouble(v, CultureInfo.InvariantCulture) : 0;
    }
    internal static IEnumerable<object> Items(object map, string key)
    {
        var list = Get(map, key) as System.Collections.IEnumerable;
        return list == null || list is string ? Enumerable.Empty<object>() : list.Cast<object>();
    }
    static string OneLine(string s) { return string.Join(" ", s.Split((char[])null, StringSplitOptions.RemoveEmptyEntries)); }
    static DateTime? Date(string s)
    {
        DateTime d;
        return DateTime.TryParse(s, CultureInfo.InvariantCulture, DateTimeStyles.AdjustToUniversal | DateTimeStyles.AssumeUniversal, out d) ? d : (DateTime?)null;
    }
    internal static string ReadText(string path)
    {
        using (var f = new FileStream(path, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
        using (var r = new StreamReader(f, Encoding.UTF8)) return r.ReadToEnd();
    }
    static IEnumerable<string> Dirs(string path, string pattern = "*") { try { return Directory.GetDirectories(path, pattern); } catch { return new string[0]; } }
    static IEnumerable<FileInfo> Files(string path, string pattern)
    {
        try { return new DirectoryInfo(path).GetFiles(pattern); } catch { return new FileInfo[0]; }
    }

    // What Claude was told at a thread's start names its project. In words quoted in a chat, the key's own quotes would have a backslash.
    static readonly Regex InProject = new Regex("Where you are\\\\n\\\\nProject: \\\\\"(.{1,400}?)\\\\\" \\(id: `(chan_[A-Za-z0-9]+)`\\)");
    void FindProject(Tally tally, string line)
    {
        Match m = InProject.Match(line);
        if (!m.Success) return;
        try { tally.Project = OneLine(json.Deserialize<string>("\"" + m.Groups[1].Value + "\"")); } catch { return; }
        tally.ProjectId = m.Groups[2].Value;
    }

    // All tokens, also what Claude reads again on each reply. Claude's own usage page counts like this, and the
    // 5-hour limit was seen to move with it. A new kind of line to look at must be added to IsNeeded too, or it never gets here.
    void CountLine(Tally tally, string line)
    {
        bool isReply = line.Contains("\"type\":\"assistant\"") && line.Contains("\"usage\"");
        bool isAsk = !isReply && line.Contains("\"type\":\"user\"") && !line.Contains("\"type\":\"tool_result\"");
        bool isFile = !isReply && !isAsk && line.Contains("\"toolUseResult\":{") && line.Contains("\"structuredPatch\"");
        if (!isReply && !isAsk && !isFile && !line.StartsWith("{\"type\":\"custom-title\"") && !line.StartsWith("{\"type\":\"ai-title\""))
        {
            if (line.Contains("\"systemPrompt\":[")) FindProject(tally, line);
            return;
        }
        object row;
        try { row = json.DeserializeObject(line); } catch { return; }
        if (Str(row, "type") == "custom-title") { tally.Title = OneLine(Str(row, "customTitle")); return; }
        if (Str(row, "type") == "ai-title") { tally.OwnTitle = OneLine(Str(row, "aiTitle")); return; }
        object message = Get(row, "message"), usage = Get(message, "usage");
        DateTime? at = Date(Str(row, "timestamp"));
        if (tally.Folder == null && Str(row, "cwd") != "") tally.Folder = Str(row, "cwd");
        if (isFile)
        {
            object result = Get(row, "toolUseResult");
            string path = Str(result, "filePath");
            if (path == "" || at == null) return;
            KeyValuePair<DateTime, bool> known;
            bool isMade = Str(result, "type") == "create" || tally.Files.TryGetValue(path, out known) && known.Value;
            tally.Files[path] = new KeyValuePair<DateTime, bool>(at.Value, isMade);
            return;
        }
        if (Get(row, "isCompactSummary") is bool && (bool)Get(row, "isCompactSummary") && at != null) CountSummary(tally, at.Value);
        // A summary when the chat got too long, or word that a helper is done, comes in the middle of a request.
        bool isAside = Get(row, "isCompactSummary") is bool && (bool)Get(row, "isCompactSummary") || (Get(message, "content") as string ?? "").StartsWith("<task-notification>", StringComparison.Ordinal);
        if (Str(row, "type") == "user" && at != null && !isAside && !(Get(row, "isMeta") is bool && (bool)Get(row, "isMeta"))) tally.AskedAt = at.Value;
        if (Str(row, "type") != "assistant" || usage == null || at == null) return;
        string id = Str(message, "id");
        if (id == "") id = Str(row, "uuid");
        double fresh = Num(usage, "input_tokens"), saved = Num(usage, "cache_creation_input_tokens"), again = Num(usage, "cache_read_input_tokens"), written = Num(usage, "output_tokens");
        double savedLong = Math.Min(saved, Num(Get(usage, "cache_creation"), "ephemeral_1h_input_tokens"));
        Price price = Price.Of(Str(message, "model"));
        double cost = price.Cost(fresh, saved - savedLong, savedLong, again, written) * (Str(usage, "speed") == "fast" ? 2 : 1);
        tally.Replies[id] = new Reply { At = at.Value, Tokens = (long)(fresh + saved + again + written), Sent = (long)(fresh + saved + again), Cost = cost, Price = price };
    }

    /// <summary>
    /// When a chat gets too long, Claude reads all of it once more to write a summary. The chat's file has the summary but not
    /// what it took. It read as much as the last reply before it. The other two numbers come from Claude's own totals of a chat with 8 summaries.
    /// </summary>
    static void CountSummary(Tally tally, DateTime at)
    {
        const double Asked = 7000, Written = 8000;
        // The line can come minutes after the summary was made, with newer replies in between.
        Reply last = tally.Replies.Values.Where(r => r.At <= at && r.Sent > 0).OrderByDescending(r => r.At).FirstOrDefault();
        if (last.Price == null) return;
        tally.Replies["summary " + at.Ticks] = new Reply { At = at, Tokens = last.Sent + (long)(Asked + Written), Cost = last.Price.Cost(Asked, 0, 0, last.Sent, Written), Price = last.Price };
    }

    /// <summary>A word to look for in bytes, and how far to move on when a byte is not its last one.</summary>
    internal class Word
    {
        readonly byte[] word;
        readonly int[] skips = new int[256];
        public Word(string s)
        {
            word = Encoding.ASCII.GetBytes(s);
            for (int i = 0; i < 256; i++) skips[i] = word.Length;
            for (int i = 0; i < word.Length - 1; i++) skips[word[i]] = word.Length - 1 - i;
        }
        public int Length { get { return word.Length; } }
        public bool IsIn(byte[] bytes, int from, int to)
        {
            int last = word.Length - 1;
            for (int at = from + last; at < to; at += skips[bytes[at]])
            {
                int i = last;
                while (i >= 0 && bytes[at - last + i] == word[i]) i--;
                if (i < 0) return true;
            }
            return false;
        }
    }
    const int Big = 85000; // From this many bytes on, .NET keeps a block among the big ones.
    /// <summary>About how many bytes of big blocks were used and let go of since the last tidying.</summary>
    long loose = long.MaxValue / 2;
    /// <summary>
    /// Clears up after a read, or .NET would let it pile up to many MB: the small things each time, which takes under a millisecond.
    /// The big blocks go when there are enough: after the first read, which goes through every chat, and later after long lines and files.
    /// </summary>
    public void Tidy()
    {
        if (loose < 1024 * 1024) { GC.Collect(1); return; }
        loose = 0;
        System.Runtime.GCSettings.LargeObjectHeapCompactionMode = System.Runtime.GCLargeObjectHeapCompactionMode.CompactOnce;
        GC.Collect(2, GCCollectionMode.Forced, true, true);
    }

    static readonly Word Assistant = new Word("\"type\":\"assistant\""), Usage = new Word("\"usage\""), User = new Word("\"type\":\"user\""), ToolResult = new Word("\"type\":\"tool_result\""),
        UseResult = new Word("\"toolUseResult\":{"), Patch = new Word("\"structuredPatch\""), Named = new Word("{\"type\":\"custom-title\""), OwnNamed = new Word("{\"type\":\"ai-title\""), Told = new Word("\"systemPrompt\":[");

    /// <summary>Whether CountLine has a use for a line, told from its bytes. Most lines are long and hold nothing to count: made into text first, they would take hundreds of MB.</summary>
    static bool IsNeeded(byte[] bytes, int from, int to)
    {
        if (Named.IsIn(bytes, from, Math.Min(to, from + Named.Length)) || OwnNamed.IsIn(bytes, from, Math.Min(to, from + OwnNamed.Length)) || Told.IsIn(bytes, from, to) || Assistant.IsIn(bytes, from, to) && Usage.IsIn(bytes, from, to)) return true;
        if (User.IsIn(bytes, from, to) && !ToolResult.IsIn(bytes, from, to)) return true;
        return UseResult.IsIn(bytes, from, to) && Patch.IsIn(bytes, from, to);
    }

    /// <summary>A file that can't be read now keeps its last count, and does not stop the others.</summary>
    Tally Count(FileInfo file)
    {
        try { return Follow(file); }
        catch (IOException) { }
        catch (UnauthorizedAccessException) { }
        Tally last;
        return tallies.TryGetValue(file.FullName, out last) ? last : new Tally();
    }

    Tally Follow(FileInfo file)
    {
        Tally tally;
        // A file that looks unchanged is not opened. While a program holds it open, Windows may tell an old size, so every fifth time it is.
        if (turn % 5 != 0 && tallies.TryGetValue(file.FullName, out tally) && tally.Size == file.Length && tally.Stamp == file.LastWriteTimeUtc) return tally;
        using (var f = new FileStream(file.FullName, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
        {
            if (!tallies.TryGetValue(file.FullName, out tally) || f.Length < tally.Offset)
                tallies[file.FullName] = tally = new Tally();
            // What was read ended with a line. If it no longer does, the file was written anew.
            f.Position = Math.Max(0, tally.Offset - 1);
            if (tally.Offset > 0 && f.ReadByte() != '\n') tallies[file.FullName] = tally = new Tally();
            // In pieces, each cut at a line's end, so a long chat is counted from its first message.
            byte[] bytes = piece;
            while (tally.Offset < f.Length)
            {
                f.Position = tally.Offset;
                int got = 0, n;
                while (got < bytes.Length && (n = f.Read(bytes, got, bytes.Length - got)) > 0) got += n;
                int end = got == 0 ? -1 : Array.LastIndexOf(bytes, (byte)'\n', got - 1, got);
                if (end < 0)
                {
                    if (got < bytes.Length) break; // A line still being written.
                    if (got < Chunk) { bytes = new byte[got * 2]; loose += got * 2; } // A line longer than the piece.
                    else tally.Offset += got;
                    continue;
                }
                for (int from = 0, to; from <= end; from = to + 1)
                {
                    to = Array.IndexOf(bytes, (byte)'\n', from);
                    if (to > from && IsNeeded(bytes, from, to)) { if ((to - from) * 2 >= Big) loose += (to - from) * 2; CountLine(tally, Encoding.UTF8.GetString(bytes, from, to - from)); }
                }
                tally.Offset += end + 1;
            }
            tally.Size = file.Length;
            tally.Stamp = file.LastWriteTimeUtc;
        }
        return tally;
    }

    /// <summary>Puts a chat under its Claude project, or else under the folder it was started in.</summary>
    static void Place(Chat chat, AppChat app, Tally tally)
    {
        if (tally != null && !string.IsNullOrEmpty(tally.Project)) { chat.Project = tally.Project; chat.ProjectId = tally.ProjectId; return; }
        string home = Project.Home(app != null && app.Folder != "" ? app.Folder : tally == null ? "" : tally.Folder);
        chat.Project = Project.NameOf(home);
        chat.ProjectId = home;
    }

    /// <summary>Two folders with one name get the folder they are in behind it.</summary>
    static void TellApart(List<Chat> chats)
    {
        foreach (var same in chats.Where(c => c.Pc == null && !string.IsNullOrEmpty(c.Project)).GroupBy(c => c.Project, StringComparer.OrdinalIgnoreCase).Where(g => g.Select(c => c.ProjectId).Distinct(StringComparer.OrdinalIgnoreCase).Count() > 1).ToList())
            foreach (Chat chat in same)
            {
                int end = chat.ProjectId.LastIndexOf('\\');
                if (end > 0) chat.Project += " (" + Project.NameOf(chat.ProjectId.Substring(0, end)) + ")";
            }
    }

    List<string> chatFolders;
    DateTime foldersAt, zoneAt;
    int turn;

    /// <summary>The app's own folders with a file for each chat. Looked up again each minute: another account has another one.</summary>
    List<string> ChatFolders()
    {
        if (chatFolders != null && Math.Abs((DateTime.UtcNow - foldersAt).TotalSeconds) < 60) return chatFolders;
        // Where the app keeps these differs with how it was installed.
        var apps = Dirs(Path.Combine(local, "Claude-Data")).ToList();
        apps.Add(Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ApplicationData), "Claude"));
        foreach (string package in Dirs(Path.Combine(local, "Packages"), "Claude_*"))
            apps.Add(Path.Combine(package, "LocalCache", "Roaming", "Claude"));
        foldersAt = DateTime.UtcNow;
        return chatFolders = apps.SelectMany(app => Dirs(Path.Combine(app, "claude-code-sessions"))).SelectMany(a => Dirs(a)).ToList();
    }

    void ReadAppChats(DateTime since)
    {
        foreach (string folder in ChatFolders())
            foreach (FileInfo file in Files(folder, "local_*.json"))
            {
                AppChat known;
                if (file.LastWriteTimeUtc < since) continue;
                if (appChats.TryGetValue(file.FullName, out known) && known.Stamp == file.LastWriteTimeUtc) continue;
                try
                {
                    if (file.Length * 2 >= Big) loose += file.Length * 4; // As it is read, and as one text.
                    object row = json.DeserializeObject(ReadText(file.FullName));
                    appChats[file.FullName] = new AppChat
                    {
                        Stamp = file.LastWriteTimeUtc,
                        Id = Str(row, "cliSessionId"),
                        AppId = Str(row, "sessionId"),
                        Title = OneLine(Str(row, "title")),
                        Folder = Str(row, "originCwd") != "" ? Str(row, "originCwd") : Str(row, "cwd"),
                        FocusedAt = Num(row, "lastFocusedAt")
                    };
                }
                catch { } // Caught mid-write: read again next time.
            }
    }

    static Dictionary<string, string> Colors(IEnumerable<string> ids)
    {
        var colors = new Dictionary<string, string>();
        var taken = new HashSet<int>();
        foreach (string id in ids.OrderBy(i => i, StringComparer.Ordinal))
        {
            int at = 0;
            foreach (char c in id) at = (at * 31 + c) % 9973;
            at %= Palette.Length;
            if (taken.Count < Palette.Length) while (taken.Contains(at)) at = (at + 1) % Palette.Length;
            taken.Add(at);
            colors[id] = Palette[at];
        }
        return colors;
    }

    /// <summary>What the usage mod leaves, under its name now or its first one.</summary>
    public static IEnumerable<FileInfo> Stores(string home)
    {
        return Files(Path.Combine(home, ".claude", "plugins", "store"), "*.json").Where(f => f.Name.StartsWith("usage-button-feed_") || f.Name.StartsWith("activity-dropdown_"));
    }

    // Limits and live activity come from the usage mod, which each Code chat runs.
    List<object> Live(double nowMs)
    {
        var live = new List<object>();
        foreach (FileInfo file in Stores(home))
            try
            {
                var store = json.DeserializeObject(ReadText(file.FullName)) as Dictionary<string, object>;
                if (store == null) continue;
                foreach (var pair in store)
                    if (pair.Key.StartsWith("session:")) live.Add(pair.Value);
            }
            catch { }
        return live;
    }

    /// <summary>Notes each new reading of the 5-hour limit, and works out when it runs out at this pace.</summary>
    void Forecast(Snapshot shot)
    {
        Limit five = shot.Five;
        if (five == null || five.ResetsAt == null || five.ResetsAt <= DateTime.UtcNow) return;
        if (history == null)
            try { history = Items(json.DeserializeObject(ReadText(historyFile)), "readings").ToList(); }
            catch { history = new List<object>(); }
        double at = (shot.LimitsAt - Epoch).TotalMilliseconds, resets = Math.Round((five.ResetsAt.Value - Epoch).TotalMinutes);
        history.RemoveAll(h => Num(h, "at") > at); // Written while the clock was wrong.
        if (history.Count == 0 || Num(history[history.Count - 1], "at") < at)
        {
            history.Add(new Dictionary<string, object> { { "at", at }, { "percent", five.Percent }, { "resets", resets } });
            history.RemoveAll(h => Num(h, "at") < at - 6 * 3600000.0);
            try { File.WriteAllText(historyFile, json.Serialize(new Dictionary<string, object> { { "readings", history } })); } catch { }
        }
        if (DateTime.UtcNow - shot.LimitsAt > TimeSpan.FromMinutes(30)) return;
        // The last hour tells the pace. Without enough of it, the whole window so far does.
        object from = history.FirstOrDefault(h => Math.Abs(Num(h, "resets") - resets) < 5 && Num(h, "at") >= at - 3600000.0);
        double minutes = from == null ? 0 : (at - Num(from, "at")) / 60000, used = from == null ? 0 : five.Percent - Num(from, "percent");
        if (minutes < 15) { minutes = (shot.LimitsAt - five.ResetsAt.Value.AddHours(-5)).TotalMinutes; used = five.Percent; }
        if (minutes < 15) return;
        double left = five.Percent >= 100 ? 0 : used <= 0 ? double.MaxValue : (100 - five.Percent) * minutes / used;
        shot.FullAt = left < (five.ResetsAt.Value - shot.LimitsAt).TotalMinutes ? shot.LimitsAt.AddMinutes(left) : DateTime.MaxValue;
    }

    static double Ms(DateTime d) { return Math.Round((d - Epoch).TotalMilliseconds); }

    /// <summary>What the other PCs get when they ask: names and counts, never what a chat is doing.</summary>
    string Answer(Snapshot shot)
    {
        return json.Serialize(new Dictionary<string, object> {
            { "chats", shot.Chats.Where(c => c.Pc == null).Select(c => (object)new Dictionary<string, object> {
                { "id", c.Id }, { "title", c.Title }, { "project", c.Project }, { "tokens", c.Tokens }, { "windowTokens", c.WindowTokens }, { "windowCost", Math.Round(c.WindowCost) }, { "totalTokens", c.TotalTokens },
                { "lastAt", Ms(c.LastAt) }, { "status", c.IsWaiting ? "waiting" : c.IsBusy ? "busy" : "idle" } }).ToList() },
            { "counts", "all" }, { "limitsAt", Ms(shot.LimitsAt) },
            { "limits", shot.Limits.Select(l => (object)new Dictionary<string, object> { { "kind", l.Kind }, { "percentUsed", l.Percent },
                { "resetsAt", l.ResetsAt == null ? null : l.ResetsAt.Value.ToString("o", CultureInfo.InvariantCulture) } }).ToList() } });
    }

    void ReadLimits(Snapshot shot, List<object> live)
    {
        object best = null;
        try { best = json.DeserializeObject(ReadText(limitsFile)); } catch { }
        // Later than now, from when the clock was wrong, would win over every true reading.
        double latest = (DateTime.UtcNow - Epoch).TotalMilliseconds + 600000;
        if (Num(best, "limitsAt") <= 0 || Num(best, "limitsAt") > latest) best = null;
        double kept = Num(best, "limitsAt");
        foreach (object s in live)
            if (Num(s, "limitsAt") > Num(best, "limitsAt") && Num(s, "limitsAt") <= latest && Items(s, "limits").Any()) best = s;
        if (best == null) return;
        shot.LimitsAt = Epoch.AddMilliseconds(Num(best, "limitsAt"));
        foreach (object l in Items(best, "limits"))
            shot.Limits.Add(new Limit { Kind = Str(l, "kind"), Percent = Num(l, "percentUsed"), ResetsAt = Date(Str(l, "resetsAt")) });
        if (Num(best, "limitsAt") > kept)
            try
            {
                File.WriteAllText(limitsFile, json.Serialize(new Dictionary<string, object> {
                    { "limitsAt", Get(best, "limitsAt") }, { "limits", Get(best, "limits") } }));
            }
            catch { }
    }

    static void ReadDoing(Chat chat, object s)
    {
        string status = Str(s, "status");
        chat.IsWaiting = status == "waiting";
        chat.IsBusy = status == "busy" || Items(s, "agents").Any();
        if (chat.IsWaiting) chat.Doing.Add("Waiting for you: " + (Str(s, "waitingFor") == "" ? "input" : Str(s, "waitingFor")));
        object last = Items(s, "doing").LastOrDefault();
        if (last != null) chat.Doing.Add(Str(last, "text"));
        var agents = Items(s, "agents").ToList();
        foreach (object a in agents.Take(2)) chat.Doing.Add("Agent " + Str(a, "name") + ": " + Str(a, "doing"));
        if (agents.Count > 2) chat.Doing.Add("+" + (agents.Count - 2) + " more agents");
        foreach (object b in Items(s, "background").Take(2)) chat.Doing.Add("Background: " + b);
        if (chat.Doing.Count == 0 && status == "busy") chat.Doing.Add("Thinking or writing");
    }

    static void AddFile(Snapshot shot, Dictionary<string, FileUse> known, Chat chat, string path, KeyValuePair<DateTime, bool> use)
    {
        // Claude's own notes and throwaway files are not the person's.
        if (path.IndexOf("\\AppData\\Local\\Temp\\", StringComparison.OrdinalIgnoreCase) >= 0 || path.IndexOf("\\.claude\\", StringComparison.OrdinalIgnoreCase) >= 0) return;
        FileUse file;
        if (!known.TryGetValue(path, out file))
        {
            if (path.StartsWith("\\\\") || !File.Exists(path)) return;
            shot.Files.Add(file = known[path] = new FileUse { Path = path });
        }
        if (use.Key > file.At) file.At = use.Key;
        file.IsMade |= use.Value;
        if (!file.Chats.Contains(chat)) file.Chats.Add(chat);
    }

    public Snapshot Read()
    {
        turn++;
        DateTime now = DateTime.UtcNow, since = now.AddHours(-24);
        // Or "full around" stays in the old time zone after a trip.
        if (Math.Abs((now - zoneAt).TotalSeconds) >= 60) { zoneAt = now; TimeZoneInfo.ClearCachedData(); }
        double nowMs = (now - Epoch).TotalMilliseconds;
        var shot = new Snapshot();
        var live = Live(nowMs);
        var others = Pcs.Merge((Link == null ? new List<object>() : Link.Others(nowMs)).Concat(Pcs == null ? new List<object>() : Pcs.Others(nowMs)));
        ReadLimits(shot, live.Concat(others).ToList());
        Forecast(shot);
        ReadAppChats(since);

        // The window ends when the 5-hour limit resets. Past that time, a new one has begun.
        Limit five = shot.Limits.FirstOrDefault(l => l.Kind == "five_hour");
        bool isKnown = five != null && five.ResetsAt != null && five.ResetsAt > now;
        DateTime windowStart = now.AddHours(-5);
        if (isKnown) windowStart = five.ResetsAt.Value.AddHours(-5);
        else if (five != null && five.ResetsAt != null && five.ResetsAt > windowStart) windowStart = five.ResetsAt.Value;

        var begun = new Dictionary<string, Tally>();
        var lastAsk = new Dictionary<string, KeyValuePair<DateTime, double[]>>(); // Its tokens and their cost.
        var files = new Dictionary<string, FileUse>(StringComparer.OrdinalIgnoreCase);
        // A copy of a chat holds the same replies again. They count for the oldest file.
        var counted = new HashSet<string>();
        foreach (FileInfo file in Dirs(Path.Combine(home, ".claude", "projects")).SelectMany(p => Files(p, "*.jsonl")).OrderBy(f => f.CreationTimeUtc))
            {
                string id = Path.GetFileNameWithoutExtension(file.Name), helpers = Path.Combine(file.DirectoryName, id, "subagents");
                if (file.LastWriteTimeUtc < since && !(tallies.ContainsKey(file.FullName) && Files(helpers, "*.jsonl").Any(f => f.LastWriteTimeUtc >= since))) continue;
                var parts = new List<Tally> { Count(file) };
                foreach (FileInfo agent in Files(helpers, "*.jsonl")) parts.Add(Count(agent));
                var all = parts.SelectMany(p => p.Replies).Where(r => r.Value.At >= since).ToList();
                begun[id] = parts[0];
                if (all.Count == 0) continue;
                var recent = all.Where(r => counted.Add(r.Key)).Select(r => r.Value).ToList();
                AppChat app = appChats.Values.FirstOrDefault(c => c.Id == id);
                string title = app != null && app.Title != "" ? app.Title : parts[0].Title != "" ? parts[0].Title : parts[0].OwnTitle;
                DateTime asked = parts[0].AskedAt;
                if (asked != default(DateTime)) lastAsk[id] = new KeyValuePair<DateTime, double[]>(asked, new[] { recent.Where(r => r.At >= asked).Sum(r => (double)r.Tokens), recent.Where(r => r.At >= asked).Sum(r => r.Cost) });
                var chat = new Chat { Folder = parts[0].Folder, SavedAt = file.FullName, Id = id, AppId = app == null || app.AppId == "" ? null : app.AppId, LastAt = all.Max(r => r.Value.At), Title = title == "" ? "Untitled chat" : title, Tokens = recent.Sum(r => r.Tokens), TotalTokens = parts.SelectMany(p => p.Replies).GroupBy(r => r.Key).Sum(g => g.First().Value.Tokens), WindowTokens = recent.Where(r => r.At >= windowStart).Sum(r => r.Tokens), WindowCost = recent.Where(r => r.At >= windowStart).Sum(r => r.Cost) };
                Place(chat, app, parts[0]);
                shot.Chats.Add(chat);
                foreach (var pair in parts.SelectMany(p => p.Files).Where(p => p.Value.Key >= since))
                    AddFile(shot, files, chat, pair.Key, pair.Value);
            }

        // A chat that is at work, or waits, before its first reply is saved.
        foreach (object s in live)
        {
            string id = Str(s, "id"), status = Str(s, "status");
            if (status == "idle" || Math.Abs(nowMs - Num(s, "at")) >= 70000 || shot.Chats.Any(c => c.Id == id)) continue;
            AppChat app = appChats.Values.FirstOrDefault(c => c.Id == id);
            Tally first;
            begun.TryGetValue(id, out first);
            var chat = new Chat { Id = id, AppId = app == null || app.AppId == "" ? null : app.AppId, LastAt = now, Title = app == null || app.Title == "" ? "New chat" : app.Title };
            Place(chat, app, first);
            shot.Chats.Add(chat);
        }
        TellApart(shot.Chats);
        // An older version on another PC does not tell the cost. Its tokens are then taken to cost as much as these here, or as was usual in a day of long chats.
        long mine = shot.Chats.Sum(c => c.WindowTokens);
        double perToken = mine > 0 ? shot.Chats.Sum(c => c.WindowCost) / mine : 0.55;
        foreach (object pc in others)
        {
            DateTime at = Epoch.AddMilliseconds(Num(pc, "at"));
            shot.Pcs[Str(pc, "pc")] = at;
            if (Str(pc, "counts") != "all") shot.OldPcs.Add(Str(pc, "pc"));
            foreach (object c in Items(pc, "chats"))
            {
                DateTime last = Epoch.AddMilliseconds(Num(c, "lastAt"));
                if (last < since || shot.Chats.Any(known => known.Id == Str(c, "id"))) continue;
                double windowTokens = at >= windowStart ? Num(c, "windowTokens") : 0;
                bool isNew = (now - at).Duration() < TimeSpan.FromMinutes(1);
                shot.Chats.Add(new Chat
                {
                    Id = Str(c, "id"), Pc = Str(pc, "pc"), Title = OneLine(Str(c, "title")), Project = Get(c, "project") is string ? OneLine(Str(c, "project")) : null, LastAt = last, Tokens = (long)Num(c, "tokens"),
                    TotalTokens = (long)Num(c, "totalTokens"), WindowTokens = (long)windowTokens, WindowCost = windowTokens <= 0 ? 0 : Num(c, "windowCost") > 0 ? Num(c, "windowCost") : windowTokens * perToken,
                    IsWaiting = isNew && Str(c, "status") == "waiting", IsBusy = isNew && Str(c, "status") == "busy"
                });
            }
        }

        AppChat open = appChats.Values.Where(c => c.FocusedAt > 0).OrderByDescending(c => c.FocusedAt).FirstOrDefault();
        double total = shot.Chats.Sum(c => c.WindowCost);
        var colors = Colors(shot.Chats.Select(c => c.Id));
        foreach (Chat chat in shot.Chats)
        {
            chat.Color = colors[chat.Id];
            // An estimate: the used part of the limit, split by what the tokens cost. Use elsewhere is spread over these chats too.
            if (isKnown) chat.Percent = total == 0 ? 0 : (int)Math.Round(five.Percent * chat.WindowCost / total);
            chat.IsOpen = open != null && open.Id == chat.Id;
            object s = live.FirstOrDefault(l => Str(l, "id") == chat.Id && Math.Abs(nowMs - Num(l, "at")) < 70000);
            if (s != null) { ReadDoing(chat, s); chat.CanTakePrompts = Get(s, "takesPrompts") is bool && (bool)Get(s, "takesPrompts"); chat.CanTakeOwn = Get(s, "takesOwn") is bool && (bool)Get(s, "takesOwn"); }
            KeyValuePair<DateTime, double[]> ask;
            if (s != null && Str(s, "status") == "idle" && chat.Doing.Count == 0 && now - chat.LastAt < TimeSpan.FromMinutes(10)
                && lastAsk.TryGetValue(chat.Id, out ask) && ask.Value[0] > 0)
            {
                string cost = "Last request: " + Draw.Tokens((long)ask.Value[0]);
                if (isKnown && total > 0 && ask.Key >= windowStart)
                {
                    double part = five.Percent * ask.Value[1] / total;
                    cost += part < 1 ? ", under 1%" : ", about " + Math.Round(part) + "%";
                }
                chat.Doing.Add(cost);
            }
            if (chat.Pc != null && chat.IsWaiting) chat.Doing.Add("Waiting for you on " + chat.Pc);
            else if (chat.Pc != null && chat.IsBusy) chat.Doing.Add("Working");
        }
        shot.Known = appChats.Values.Where(c => c.Id != "" && c.Title != "").Select(c => new Chat { Id = c.Id, Title = c.Title, LastAt = Epoch.AddMilliseconds(c.FocusedAt) }).ToList();
        shot.Sort();
        shot.Files = shot.Files.OrderByDescending(f => f.At).ToList();
        if (Link != null) Link.Answer = Answer(shot);
        if (Pcs != null) Pcs.Answer = Answer(shot);
        return shot;
    }
}

/// <summary>
/// Swaps lists with the same button on the person's other PCs, straight over Tailscale.
/// It listens on this PC's Tailscale address alone, and answers only Windows PCs of the same
/// Tailscale user. Tailscale itself vouches for who holds an address. Whoever connects is sent
/// the list and nothing else: no request is read, so none can ask for more.
/// </summary>
class Link
{
    public class Peer { public string Name; public IPAddress Address; }
    public class Net { public IPAddress Self; public List<Peer> Peers = new List<Peer>(); }

    public const int Port = 47823;
    const int Most = 1024 * 1024;
    static readonly DateTime Epoch = new DateTime(1970, 1, 1, 0, 0, 0, DateTimeKind.Utc);

    readonly Func<Net> look;
    readonly int port;
    readonly string offFile;
    readonly JavaScriptSerializer json = new JavaScriptSerializer { MaxJsonLength = Most };
    readonly Dictionary<string, Dictionary<string, object>> lists = new Dictionary<string, Dictionary<string, object>>();
    volatile Net net = new Net();
    TcpListener listener;
    IPAddress listensOn;
    /// <summary>The list as last read; empty until there is one.</summary>
    public volatile string Answer = "";

    public Link(Func<Net> look, int port, string offFile) { this.look = look; this.port = port; this.offFile = offFile; }

    public bool IsOn
    {
        get { return !File.Exists(offFile); }
        set
        {
            if (value) { File.Delete(offFile); return; }
            File.WriteAllText(offFile, "");
            lock (lists) lists.Clear();
        }
    }

    /// <summary>The names of the PCs Tailscale knows.</summary>
    public List<string> Found { get { return net.Peers.Select(p => p.Name).ToList(); } }

    public void Start()
    {
        new Thread(Run) { IsBackground = true }.Start();
    }

    void Run()
    {
        for (int turn = 0; ; turn++)
        {
            try
            {
                if (!IsOn) { StopListening(); turn = -1; }
                else
                {
                    if (turn % 12 == 0)
                    {
                        Net now = null;
                        try { now = look(); } catch (Exception) { } // No sense in it: nobody is known until there is.
                        net = now ?? new Net();
                        Listen();
                    }
                    foreach (Peer peer in net.Peers)
                        try { if (IsOn) Ask(peer); } catch (Exception) { } // Off or asleep: its last list stays.
                }
            }
            catch (Exception) { } // Tailscale is off: tried again.
            Thread.Sleep(5000);
        }
    }

    void StopListening()
    {
        TcpListener last = Interlocked.Exchange(ref listener, null);
        if (last != null) last.Stop();
        listensOn = null;
    }

    void Listen()
    {
        if (listener != null && Equals(listensOn, net.Self)) return;
        StopListening();
        if (net.Self == null) return;
        var next = new TcpListener(net.Self, port) { ExclusiveAddressUse = true };
        try { next.Start(8); }
        catch (SocketException) { next.Stop(); return; } // Something else has the port: this PC can still ask. Tried again.
        listener = next;
        listensOn = net.Self;
        new Thread(() => Serve(next)) { IsBackground = true }.Start();
    }

    void Serve(TcpListener from)
    {
        while (true)
        {
            TcpClient client;
            try { client = from.AcceptTcpClient(); }
            catch (Exception) { if (Interlocked.CompareExchange(ref listener, null, from) == from) from.Stop(); return; } // Stopped. If it broke, it is started again.
            try
            {
                using (client)
                {
                    IPAddress who = ((IPEndPoint)client.Client.RemoteEndPoint).Address;
                    if (!IsOn || !net.Peers.Any(p => p.Address.Equals(who))) continue;
                    client.SendTimeout = 3000;
                    byte[] bytes = Encoding.UTF8.GetBytes(Answer);
                    client.GetStream().Write(bytes, 0, bytes.Length);
                }
            }
            catch (Exception) { }
        }
    }

    void Ask(Peer peer)
    {
        using (var client = new TcpClient(AddressFamily.InterNetwork))
        {
            IAsyncResult wait = client.BeginConnect(peer.Address, port, null, null);
            if (!wait.AsyncWaitHandle.WaitOne(2000) || !client.Connected) return;
            client.EndConnect(wait);
            client.ReceiveTimeout = 3000;
            var all = new MemoryStream();
            var piece = new byte[16384];
            int n;
            using (new Timer(delegate { client.Close(); }, null, 8000, Timeout.Infinite)) // One that never finishes must not hold up the others.
                while ((n = client.GetStream().Read(piece, 0, piece.Length)) > 0)
                {
                    all.Write(piece, 0, n);
                    if (all.Length > Most) return;
                }
            var list = json.DeserializeObject(Encoding.UTF8.GetString(all.ToArray())) as Dictionary<string, object>;
            if (list == null) return;
            // The name Tailscale knows, and this PC's own clock.
            list["pc"] = peer.Name;
            list["at"] = (DateTime.UtcNow - Epoch).TotalMilliseconds;
            lock (lists) if (IsOn) lists[peer.Name] = list;
        }
    }

    /// <summary>The last list from each PC. One that is off keeps its last list for a day.</summary>
    public List<object> Others(double nowMs)
    {
        lock (lists) return lists.Values.Where(l => nowMs - Reader.Num(l, "at") < 86400000.0).Cast<object>().ToList();
    }

    /// <summary>Asks Tailscale for this PC's address and the same user's other Windows PCs.</summary>
    public static Net FromTailscale()
    {
        string exe = Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.ProgramFiles), "Tailscale", "tailscale.exe");
        if (!File.Exists(exe)) return null;
        var start = new ProcessStartInfo(exe, "status --json") { UseShellExecute = false, CreateNoWindow = true, RedirectStandardOutput = true, StandardOutputEncoding = Encoding.UTF8 };
        using (Process p = Process.Start(start))
        using (new Timer(delegate { try { p.Kill(); } catch (Exception) { } }, null, 10000, Timeout.Infinite))
            return Parse(p.StandardOutput.ReadToEnd());
    }

    public static Net Parse(string status)
    {
        object all = new JavaScriptSerializer { MaxJsonLength = int.MaxValue }.DeserializeObject(status), self = Reader.Get(all, "Self");
        var found = new Net { Self = V4(self) };
        string user = Convert.ToString(Reader.Get(self, "UserID"), CultureInfo.InvariantCulture);
        var peers = Reader.Get(all, "Peer") as Dictionary<string, object>;
        if (Reader.Str(all, "BackendState") != "Running" || user == "" || user == "0") return null;
        if (peers == null) return found;
        foreach (object peer in peers.Values)
            if (Convert.ToString(Reader.Get(peer, "UserID"), CultureInfo.InvariantCulture) == user && Reader.Str(peer, "OS") == "windows" && !Reader.Items(peer, "Tags").Any() && V4(peer) != null)
            {
                // Two can have one name. Their lists are kept by name, so the address tells them apart.
                string name = Reader.Str(peer, "HostName");
                if (name == "" || found.Peers.Any(p => p.Name.Equals(name, StringComparison.OrdinalIgnoreCase))) name = (name + " " + V4(peer)).Trim();
                found.Peers.Add(new Peer { Name = name, Address = V4(peer) });
            }
        return found;
    }

    static IPAddress V4(object device)
    {
        IPAddress a;
        return Reader.Items(device, "TailscaleIPs").Select(i => IPAddress.TryParse(i as string, out a) ? a : null)
            .FirstOrDefault(i => i != null && i.AddressFamily == AddressFamily.InterNetwork);
    }
}

static class Win
{
    [StructLayout(LayoutKind.Sequential)] public struct Rect { public int L, T, R, B; }
    public delegate bool EnumProc(IntPtr h, IntPtr p);
    public delegate void EventProc(IntPtr hook, uint ev, IntPtr h, int obj, int child, uint thread, uint time);
    [DllImport("user32.dll")] public static extern bool EnumWindows(EnumProc p, IntPtr l);
    [DllImport("user32.dll")] public static extern bool IsWindowVisible(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern IntPtr GetForegroundWindow();
    [StructLayout(LayoutKind.Sequential)] public struct LastInput { public int Size; public uint At; }
    [DllImport("user32.dll")] static extern bool GetLastInputInfo(ref LastInput last);
    /// <summary>Whether the keyboard or mouse was used in the last this many milliseconds; true if Windows does not tell.</summary>
    public static bool IsInUse(uint within)
    {
        var last = new LastInput { Size = 8 };
        return !GetLastInputInfo(ref last) || unchecked((uint)Environment.TickCount - last.At) < within;
    }
    [DllImport("user32.dll")] public static extern bool IsIconic(IntPtr h);
    [DllImport("user32.dll")] public static extern bool IsZoomed(IntPtr h);
    [DllImport("user32.dll")] public static extern uint GetDpiForWindow(IntPtr h);
    [DllImport("user32.dll")] public static extern uint GetWindowThreadProcessId(IntPtr h, out uint pid);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] public static extern int GetClassName(IntPtr h, StringBuilder s, int n);
    [DllImport("user32.dll")] public static extern int GetWindowLong(IntPtr h, int i);
    [DllImport("user32.dll")] public static extern int SetWindowLong(IntPtr h, int i, int v);
    [DllImport("user32.dll")] public static extern IntPtr GetWindow(IntPtr h, uint c);
    [DllImport("user32.dll")] public static extern bool SetWindowPos(IntPtr h, IntPtr after, int x, int y, int w, int t, uint f);
    [DllImport("user32.dll")] public static extern bool GetWindowRect(IntPtr h, out Rect r);
    [DllImport("user32.dll")] public static extern IntPtr SetWinEventHook(uint a, uint b, IntPtr m, EventProc p, uint pid, uint thread, uint flags);
    [DllImport("user32.dll")] public static extern bool UnhookWinEvent(IntPtr hook);
    [DllImport("user32.dll")] public static extern IntPtr SetThreadDpiAwarenessContext(IntPtr c);
    [StructLayout(LayoutKind.Sequential)] public struct Screen { public int Size; public Rect All, Work; public uint Flags; }
    [DllImport("user32.dll")] public static extern IntPtr MonitorFromWindow(IntPtr h, uint f);
    [DllImport("user32.dll")] public static extern bool GetMonitorInfo(IntPtr m, ref Screen s);
    [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out Rect r, int size);
    [DllImport("dwmapi.dll")] public static extern int DwmGetWindowAttribute(IntPtr h, int a, out int v, int size);
    [DllImport("kernel32.dll")] public static extern IntPtr OpenProcess(uint a, bool i, uint pid);
    [DllImport("kernel32.dll")] public static extern bool CloseHandle(IntPtr h);
    [DllImport("kernel32.dll")] static extern bool GetExitCodeProcess(IntPtr h, out uint code);
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] public static extern bool QueryFullProcessImageName(IntPtr h, int f, StringBuilder s, ref int n);

    /// <summary>From here on this thread gets and gives the screen's real pixels, also on a monitor with other scaling. Returns what to set back.</summary>
    public static IntPtr RealPixels() { return SetThreadDpiAwarenessContext(new IntPtr(-3)); }

    /// <summary>Where a window is, in the real pixels that Claude's own place is told in.</summary>
    public static Rect RealRect(IntPtr h)
    {
        Rect r;
        IntPtr was = RealPixels();
        GetWindowRect(h, out r);
        SetThreadDpiAwarenessContext(was);
        return r;
    }

    static string ExeOf(IntPtr h)
    {
        uint pid;
        GetWindowThreadProcessId(h, out pid);
        return ExeOf(pid);
    }

    static string ExeOf(uint pid)
    {
        IntPtr p = OpenProcess(0x1000, false, pid);
        if (p == IntPtr.Zero) return "";
        var s = new StringBuilder(1024);
        int n = s.Capacity;
        bool ok = QueryFullProcessImageName(p, 0, s, ref n);
        CloseHandle(p);
        return ok ? s.ToString() : "";
    }

    /// <summary>Whether the Claude app itself runs, also without a window. Claude Code's own program has the same name and does not count.</summary>
    public static bool IsOn(string name)
    {
        // Going through all programs takes long: only once the one that was seen has ended.
        if (seenPid != 0 && seenName == name && IsRunning(seenPid) && ExeOf(seenPid) == seenExe) return true;
        bool isOn = false;
        foreach (var p in System.Diagnostics.Process.GetProcessesByName(name))
            using (p) if (!isOn) { string exe = ExeOf((uint)p.Id); isOn = exe != "" && !new[] { "claude-code", "ClaudeCode", "\\.local\\bin\\" }.Any(part => exe.IndexOf(part, StringComparison.OrdinalIgnoreCase) >= 0); if (isOn) { seenPid = (uint)p.Id; seenName = name; seenExe = exe; } }
        return isOn;
    }

    static uint seenPid;
    static string seenName, seenExe;

    static bool IsRunning(uint pid)
    {
        IntPtr p = OpenProcess(0x1000, false, pid);
        if (p == IntPtr.Zero) return false;
        uint code;
        bool isRunning = GetExitCodeProcess(p, out code) && code == 259;
        CloseHandle(p);
        return isRunning;
    }

    /// <summary>The frontmost main window of the Claude desktop app, or zero.</summary>
    public static IntPtr FindClaude()
    {
        IntPtr found = IntPtr.Zero;
        EnumWindows((h, l) =>
        {
            const int captionWithMinimize = 0x00C00000 | 0x00020000;
            if (!IsWindowVisible(h) || (GetWindowLong(h, -16) & 0x00020000) == 0 && (GetWindowLong(h, -16) & captionWithMinimize) != captionWithMinimize) return true;
            var name = new StringBuilder(64);
            GetClassName(h, name, 64);
            if (name.ToString() != "Chrome_WidgetWin_1") return true;
            string exe = ExeOf(h);
            if (!exe.EndsWith("\\claude.exe", StringComparison.OrdinalIgnoreCase) || exe.IndexOf("claude-code", StringComparison.OrdinalIgnoreCase) >= 0) return true;
            // One that is minimized or on another desktop only counts if there is no other.
            int cloaked;
            bool isAway = IsIconic(h) || DwmGetWindowAttribute(h, 14, out cloaked, 4) == 0 && cloaked != 0;
            if (!isAway || found == IntPtr.Zero) found = h;
            return isAway;
        }, IntPtr.Zero);
        return found;
    }
}

/// <summary>
/// While a window is dragged to the top of the screen, Windows shows its snap bar and draws the window small, but still tells its full size.
/// The overlay can't shrink along, so it is out of sight until the window is let go or dragged away from there.
/// </summary>
static class Snap
{
    [StructLayout(LayoutKind.Sequential)] internal struct Point { public int X, Y; }
    struct Info { public int Size, Flags; public IntPtr Active, Focus, Capture, Menu, Moved, Caret; public Win.Rect Place; }
    [DllImport("user32.dll")] static extern bool GetGUIThreadInfo(uint thread, ref Info info);
    [DllImport("user32.dll")] static extern bool GetCursorPos(out Point p);
    [DllImport("user32.dll")] static extern IntPtr MonitorFromPoint(Point p, uint f);
    [DllImport("user32.dll", CharSet = CharSet.Unicode)] static extern IntPtr FindWindowEx(IntPtr parent, IntPtr after, string kind, string title);

    /// <summary>For the tests: they can't drag with a real mouse.</summary>
    internal static Func<bool> Pretend = null;

    static bool isDragged, isResized, isAway;
    static Point start;
    static IntPtr monitor;
    static readonly SnapBar bar = new SnapBar();

    public static bool IsNow(IntPtr claude, Win.Rect frame, double scale)
    {
        if (Pretend != null) return Pretend();
        uint pid;
        var info = new Info { Size = Marshal.SizeOf(typeof(Info)) };
        if (!GetGUIThreadInfo(Win.GetWindowThreadProcessId(claude, out pid), ref info) || (info.Flags & 2) == 0) { LetGo(); return false; }
        var screen = new Win.Screen { Size = Marshal.SizeOf(typeof(Win.Screen)) };
        Point p;
        IntPtr was = Win.RealPixels();
        bool isRead = GetCursorPos(out p);
        // The bar is on the screen the pointer is on, which can be another one than most of the window is on.
        IntPtr on = MonitorFromPoint(p, 2);
        isRead &= Win.GetMonitorInfo(on, ref screen);
        Win.SetThreadDpiAwarenessContext(was);
        return isRead && Step(p, on, screen.All.T, frame, scale, Environment.TickCount) && IsBarShown();
    }

    internal static void LetGo() { isDragged = false; }

    /// <summary>One look at a drag. Every look must come here, or a short visit to the top of the screen is missed.</summary>
    internal static bool Step(Point p, IntPtr on, int screenTop, Win.Rect frame, double scale, int now)
    {
        if (!isDragged)
        {
            isDragged = true; isAway = false; start = p; monitor = on; bar.Close();
            // Only asked at the start: in a fast move the pointer is ahead of the window.
            isResized = IsAtEdge(p.X, p.Y, frame, screenTop, scale);
        }
        if (on != monitor) { monitor = on; bar.Close(); }
        if (Math.Abs(p.X - start.X) + Math.Abs(p.Y - start.Y) > 30 * scale) isAway = true;
        bool hides = bar.Hides((p.Y - screenTop) / scale, now);
        return !isResized && isAway && hides;
    }

    internal static bool IsAtEdge(int x, int y, Win.Rect frame, int screenTop, double scale)
    {
        double edge = 6 * scale;
        return x < frame.L + edge || x > frame.R - edge || y < frame.T + edge && frame.T > screenTop || y > frame.B - edge;
    }

    /// <summary>Windows has the bar's window open during every drag, so this alone says nothing. It is never there if the bar is turned off.</summary>
    static bool IsBarShown()
    {
        for (IntPtr h = IntPtr.Zero; (h = FindWindowEx(IntPtr.Zero, h, "XamlExplorerHostIslandWindow", null)) != IntPtr.Zero; )
        {
            int cloaked;
            if (Win.IsWindowVisible(h) && (Win.DwmGetWindowAttribute(h, 14, out cloaked, 4) != 0 || cloaked == 0)) return true;
        }
        return false;
    }
}

/// <summary>
/// When the snap bar is down, told from the pointer alone, as measured on Windows 11: it comes down once the pointer is at the very top,
/// the window is small while the pointer is on it, and it goes back up about half a second after the pointer went well below it.
/// Until then the window gets small again as soon as the pointer is back on the bar.
/// </summary>
class SnapBar
{
    bool isDown;
    int? below;

    public void Close() { isDown = false; below = null; }

    /// <summary>The pointer's distance from the top of the screen, and the time in milliseconds.</summary>
    public bool Hides(double y, int now)
    {
        if (y < 12) isDown = true;
        if (y < 150) below = null;
        else if (below == null) below = now;
        else if (now - below.Value > 600) isDown = false;
        return isDown && y < 125;
    }
}

class Theme
{
    public Brush Back, Raised, Line, Text, Dim;
    static Brush B(string hex) { var b = (Brush)new BrushConverter().ConvertFromString(hex); b.Freeze(); return b; }
    public static Theme Current()
    {
        object light = Microsoft.Win32.Registry.GetValue(@"HKEY_CURRENT_USER\Software\Microsoft\Windows\CurrentVersion\Themes\Personalize", "AppsUseLightTheme", 1);
        return light is int && (int)light == 0
            ? new Theme { Back = B("#262626"), Raised = B("#333333"), Line = B("#3D3D3D"), Text = B("#ECECEC"), Dim = B("#A0A0A0") }
            : new Theme { Back = B("#FFFFFF"), Raised = B("#EFEFEC"), Line = B("#DDDDD8"), Text = B("#1F1F1E"), Dim = B("#6B6B68") };
    }
}

/// <summary>What the person has folded out, and what a click does.</summary>
class PanelState
{
    /// <summary>The projects whose chats show.</summary>
    public HashSet<string> Unfolded = new HashSet<string>();
    public bool IsOpening;
    /// <summary>How far the list of chats is scrolled, as it is drawn again every few seconds.</summary>
    public double Scrolled;
    public Action<Chat> Open = delegate { };
    public Action Changed = delegate { };
}

static class Draw
{
    const string Amber = "#D1A12A";
    public static bool CanMove { get { return SystemParameters.ClientAreaAnimation; } }

    static DoubleAnimation Move(double from, double to, int ms)
    {
        return new DoubleAnimation(from, to, TimeSpan.FromMilliseconds(ms)) { EasingFunction = new CubicEase { EasingMode = EasingMode.EaseOut } };
    }

    public static Brush Of(string hex, double opacity = 1)
    {
        var b = new SolidColorBrush((Color)ColorConverter.ConvertFromString(hex)) { Opacity = opacity };
        b.Freeze();
        return b;
    }

    public static TextBlock Text(string text, Brush color, double size, bool strong = false)
    {
        return new TextBlock
        {
            Text = text, Foreground = color, FontSize = size, FontFamily = new FontFamily("Segoe UI Variable Text, Segoe UI"),
            FontWeight = strong ? FontWeights.SemiBold : FontWeights.Normal,
            TextTrimming = TextTrimming.CharacterEllipsis, VerticalAlignment = VerticalAlignment.Center
        };
    }

    /// <summary>The dial beside the app's model name: a faint ring with a part filled.</summary>
    public static UIElement Ring(double percent, string color, double size)
    {
        double thick = size * 0.15, r = (size - thick) / 2, c = size / 2;
        var grid = new Grid { Width = size, Height = size, VerticalAlignment = VerticalAlignment.Center };
        grid.Children.Add(new Ellipse { Width = size, Height = size, Stroke = Of(color, 0.28), StrokeThickness = thick });
        percent = Math.Max(0, Math.Min(100, percent));
        if (percent >= 100) grid.Children.Add(new Ellipse { Width = size, Height = size, Stroke = Of(color), StrokeThickness = thick });
        else if (percent > 0)
        {
            double a = percent / 100 * 2 * Math.PI;
            var figure = new PathFigure { StartPoint = new Point(c, c - r) };
            figure.Segments.Add(new ArcSegment(new Point(c + r * Math.Sin(a), c - r * Math.Cos(a)), new Size(r, r), 0, percent > 50, SweepDirection.Clockwise, true));
            grid.Children.Add(new System.Windows.Shapes.Path
            {
                Data = new PathGeometry(new[] { figure }), Stroke = Of(color), StrokeThickness = thick,
                StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round
            });
        }
        return grid;
    }

    public static string Tokens(long n)
    {
        if (n < 1000) return n.ToString();
        if (n < 999500) return Math.Round(n / 1000.0) + "k";
        return (n / 1000000.0).ToString("0.0", CultureInfo.InvariantCulture) + "M";
    }

    public static string Span(TimeSpan t)
    {
        if (t.TotalMinutes < 1) return "under 1m";
        if (t.TotalHours < 1) return (int)t.TotalMinutes + "m";
        if (t.TotalDays < 1) return (int)t.TotalHours + "h " + t.Minutes + "m";
        return (int)t.TotalDays + "d " + t.Hours + "h";
    }

    static UIElement LimitCell(Limit limit, Snapshot shot, Theme theme, PanelState state)
    {
        string name = limit.Kind == "five_hour" ? "5-hour" : limit.Kind == "seven_day" ? "Weekly" : limit.Kind == "spend_limit" ? "Spend" : limit.Kind;
        bool isOver = limit.ResetsAt != null && limit.ResetsAt <= DateTime.UtcNow;
        double percent = isOver ? 0 : Math.Max(0, Math.Min(100, Math.Round(limit.Percent)));
        string note = isOver ? "has reset" : limit.ResetsAt == null ? "" : "resets in " + Span(limit.ResetsAt.Value - DateTime.UtcNow);
        var cell = new StackPanel();
        var top = new DockPanel();
        var figure = Text(percent + "%", theme.Text, 12, true);
        DockPanel.SetDock(figure, Dock.Right);
        top.Children.Add(figure);
        top.Children.Add(Text(name, theme.Text, 12));
        cell.Children.Add(top);

        var bar = new Grid { Height = 11, Margin = new Thickness(0, 1, 0, 0) };
        bar.Children.Add(new Border { Height = 5, Background = theme.Line, CornerRadius = new CornerRadius(2.5) });
        var fill = Split(percent);
        var filled = new Border { Height = 5, Background = Of(percent >= 90 ? "#E05A4F" : percent >= 70 ? Amber : "#3FAF6C"), CornerRadius = new CornerRadius(2.5) };
        if (state.IsOpening && CanMove)
        {
            var grow = new ScaleTransform(1, 1);
            filled.RenderTransform = grow;
            grow.BeginAnimation(ScaleTransform.ScaleXProperty, Move(0, 1, 380));
        }
        fill.Children.Add(filled);
        bar.Children.Add(fill);

        string second = "";
        Brush color = theme.Dim;
        if (limit.Kind == "seven_day" && !isOver && limit.ResetsAt != null)
        {
            // The mark: where the week would stand if it were used evenly.
            double even = Math.Max(0, Math.Min(100, 100 * (1 - (limit.ResetsAt.Value - DateTime.UtcNow).TotalDays / 7)));
            var mark = Split(even);
            mark.Children.Add(new Border { Width = 2, Background = theme.Text, HorizontalAlignment = HorizontalAlignment.Right });
            bar.Children.Add(mark);
            second = "even pace is " + Math.Round(even) + "%";
            if (percent > even + 5) color = Of(Amber);
        }
        if (limit.Kind == "five_hour" && !isOver && shot.FullAt != null)
        {
            bool lasts = shot.FullAt == DateTime.MaxValue;
            second = lasts ? "you'll make it to the reset" : shot.FullAt <= DateTime.UtcNow ? "about to run out" : "full around " + shot.FullAt.Value.ToLocalTime().ToShortTimeString();
            if (!lasts) color = Of(Amber);
        }
        cell.Children.Add(bar);
        cell.Children.Add(Text(note, theme.Dim, 11));
        if (second != "") cell.Children.Add(Text(second, color, 11));
        return cell;
    }

    /// <summary>A row whose first column takes that percent of the width.</summary>
    static Grid Split(double percent)
    {
        var grid = new Grid();
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(percent, GridUnitType.Star) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(100 - percent, GridUnitType.Star) });
        return grid;
    }
    static string PercentText(int? percent) { return percent == null ? "-" : "~" + percent + "%"; }

    /// <summary>The figures of a row, lined up from the right edge.</summary>
    static void AddColumns(DockPanel row, params TextBlock[] fromRight)
    {
        foreach (TextBlock cell in fromRight)
        {
            cell.Width = 48;
            cell.TextAlignment = TextAlignment.Right;
            DockPanel.SetDock(cell, Dock.Right);
            row.Children.Add(cell);
        }
    }

    static UIElement ChatRow(Chat chat, Theme theme, PanelState state)
    {
        var all = new StackPanel();
        var row = new DockPanel();
        var ring = Ring(chat.Percent ?? 0, chat.Color, 14);
        DockPanel.SetDock(ring, Dock.Left);
        row.Children.Add(ring);
        AddColumns(row, Text(Tokens(chat.TotalTokens), theme.Dim, 12), Text(Tokens(chat.Tokens), theme.Dim, 12), Text(Tokens(chat.WindowTokens), theme.Text, 12), Text(PercentText(chat.Percent), theme.Text, 12, true));
        var title = Text(chat.Title, Of(chat.Color), 12, chat.IsOpen);
        title.Margin = new Thickness(8, 0, 0, 0);
        row.Children.Add(title);
        all.Children.Add(row);
        foreach (string line in chat.Doing)
        {
            var doing = Text(line, chat.IsWaiting ? Of(Amber) : theme.Dim, 11);
            doing.Margin = new Thickness(22, 1, 0, 0);
            all.Children.Add(doing);
        }
        var frame = new Border { Child = all, Padding = new Thickness(7, 4, 7, 4), Margin = new Thickness(9, 0, -7, 0), CornerRadius = new CornerRadius(6), Background = Brushes.Transparent };
        if (chat.AppId == null) return frame;
        frame.Cursor = Cursors.Hand;
        frame.ToolTip = "Open this chat";
        frame.MouseEnter += delegate { frame.Background = theme.Raised; };
        frame.MouseLeave += delegate { frame.Background = Brushes.Transparent; };
        frame.MouseLeftButtonUp += delegate { state.Open(chat); };
        return frame;
    }

    static TextBlock Link(string text, Theme theme, Action onClick)
    {
        var link = Text(text, theme.Dim, 11);
        link.Cursor = Cursors.Hand;
        link.Background = Brushes.Transparent;
        link.MouseEnter += delegate { link.Foreground = theme.Text; };
        link.MouseLeave += delegate { link.Foreground = theme.Dim; };
        link.MouseLeftButtonUp += delegate { onClick(); };
        return link;
    }

    /// <summary>A project's own figures, and under it, once clicked, its chats.</summary>
    static UIElement ProjectRow(Project project, Theme theme, PanelState state)
    {
        bool isUnfolded = state.Unfolded.Contains(project.Key);
        var all = new StackPanel();
        var row = new DockPanel();
        var arrow = new System.Windows.Shapes.Path
        {
            Data = Geometry.Parse(isUnfolded ? "M0,0 L4,4 L8,0" : "M0,0 L4,4 L0,8"), Stroke = theme.Dim, StrokeThickness = 1.4, Width = 9, Height = 9,
            HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center, Margin = new Thickness(1, isUnfolded ? 4 : 2, 4, 0)
        };
        DockPanel.SetDock(arrow, Dock.Left);
        row.Children.Add(arrow);
        AddColumns(row, Text(Tokens(project.TotalTokens), theme.Dim, 12), Text(Tokens(project.Tokens), theme.Dim, 12), Text(Tokens(project.WindowTokens), theme.Text, 12), Text(PercentText(project.Percent), theme.Text, 12, true));
        var count = Text(project.Chats.Count == 1 ? "1 chat" : project.Chats.Count + " chats", theme.Dim, 11);
        count.Margin = new Thickness(7, 1, 0, 0);
        DockPanel.SetDock(count, Dock.Right);
        // The name gives way when both do not fit.
        var words = new DockPanel { LastChildFill = true, HorizontalAlignment = HorizontalAlignment.Left };
        words.Children.Add(count);
        words.Children.Add(Text(project.Name, theme.Text, 12, true));
        row.Children.Add(words);
        all.Children.Add(row);
        if (!isUnfolded && project.Waiting + project.Busy > 0)
        {
            string says = string.Join(", ", new[] { project.Waiting == 0 ? "" : project.Waiting + " waiting for you", project.Busy == 0 ? "" : project.Busy + " working" }.Where(w => w != ""));
            var doing = Text(says, project.Waiting > 0 ? Of(Amber) : theme.Dim, 11);
            doing.Margin = new Thickness(14, 1, 0, 0);
            all.Children.Add(doing);
        }
        var frame = new Border { Child = all, Padding = new Thickness(7, 4, 7, 4), Margin = new Thickness(-7, 0, -7, 0), CornerRadius = new CornerRadius(6), Background = Brushes.Transparent, Cursor = Cursors.Hand };
        frame.ToolTip = isUnfolded ? "Hide its chats" : "Show its chats";
        frame.MouseEnter += delegate { frame.Background = theme.Raised; };
        frame.MouseLeave += delegate { frame.Background = Brushes.Transparent; };
        frame.MouseLeftButtonUp += delegate { if (!state.Unfolded.Remove(project.Key)) state.Unfolded.Add(project.Key); state.Changed(); };
        if (!isUnfolded) return frame;
        var both = new StackPanel { Margin = new Thickness(0, 0, 0, 4) };
        both.Children.Add(frame);
        foreach (Chat chat in project.Chats) both.Children.Add(ChatRow(chat, theme, state));
        return both;
    }

    public static UIElement Panel(Snapshot shot, Theme theme, PanelState state)
    {
        var all = new StackPanel();
        if (shot.Limits.Count == 0) all.Children.Add(Text("Limits show once a Code chat has replied", theme.Dim, 11));
        else
        {
            var grid = new Grid();
            for (int i = 0; i < Math.Min(2, shot.Limits.Count); i++)
            {
                grid.ColumnDefinitions.Add(new ColumnDefinition());
                var cell = (FrameworkElement)LimitCell(shot.Limits[i], shot, theme, state);
                cell.Margin = new Thickness(i == 0 ? 0 : 9, 0, i == 0 ? 9 : 0, 0);
                Grid.SetColumn(cell, i);
                grid.Children.Add(cell);
            }
            all.Children.Add(grid);
            TimeSpan age = DateTime.UtcNow - shot.LimitsAt;
            if (age.TotalMinutes > 10) all.Children.Add(Text("Limits read " + Span(age) + " ago", theme.Dim, 11));
        }
        all.Children.Add(new Border { Height = 1, Background = theme.Line, Margin = new Thickness(0, 10, 0, 8) });
        var head = new DockPanel();
        if (shot.Chats.Count > 0) AddColumns(head, Text("Total", theme.Dim, 11), Text("24h", theme.Dim, 11), Text("5h", theme.Dim, 11), Text("5h limit", theme.Dim, 11));
        head.Children.Add(Text(shot.IsReading ? "Reading your chats..." : shot.Chats.Count == 0 ? "No Code chats in the last 24h" : "Projects, tokens", theme.Dim, 11));
        all.Children.Add(head);
        head.Margin = new Thickness(0, 0, 0, 3);
        string pc = null;
        var list = new StackPanel();
        foreach (Project project in shot.Projects())
        {
            if (project.Pc != pc)
            {
                pc = project.Pc;
                TimeSpan ago = DateTime.UtcNow - shot.Pcs[pc];
                var name = Text(pc + (ago.TotalMinutes < 2 ? "" : ", seen " + Span(ago) + " ago") + (shot.OldPcs.Contains(pc) ? ", old version, counts too low" : ""), theme.Dim, 11);
                name.Margin = new Thickness(0, 7, 0, 2);
                list.Children.Add(name);
            }
            list.Children.Add(ProjectRow(project, theme, state));
        }
        // With very many chats the panel would go off the screen.
        ScrollViewer view = Menus.Scroll(list, 460);
        view.ScrollToVerticalOffset(state.Scrolled);
        view.ScrollChanged += delegate { state.Scrolled = view.VerticalOffset; };
        all.Children.Add(new Border { Child = view });
        if (shot.Chats.Count > 0 && !shot.IsReading)
        {
            // Claude's own usage page counts these too, so its total for a project is higher.
            var missing = Text("Code chats from the last 24h. Cloud chats are not included.", theme.Dim, 11);
            missing.TextWrapping = TextWrapping.Wrap;
            missing.Margin = new Thickness(0, 8, 0, 0);
            all.Children.Add(missing);
        }
        return new Border
        {
            Width = 420, Background = theme.Back, BorderBrush = theme.Line, BorderThickness = new Thickness(1),
            CornerRadius = new CornerRadius(10), Padding = new Thickness(14, 12, 14, 13), Child = all
        };
    }

    /// <summary>A faint, still light behind the ring while a chat is at work. It never moves, so it costs nothing to keep there.</summary>
    static UIElement Glow(string color)
    {
        Color c = (Color)ColorConverter.ConvertFromString(color);
        var fill = new RadialGradientBrush(c, Color.FromArgb(0, c.R, c.G, c.B));
        fill.Freeze();
        return new Ellipse { Width = 22, Height = 22, Margin = new Thickness(-4), Opacity = 0.45, Fill = fill, HorizontalAlignment = HorizontalAlignment.Center, VerticalAlignment = VerticalAlignment.Center };
    }

    /// <summary>A full ring that unwinds to empty.</summary>
    static UIElement Unwinding(string color)
    {
        const double size = 14, thick = 2.1;
        double around = Math.PI * (size - thick) / thick;
        var grid = new Grid { Width = size, Height = size, VerticalAlignment = VerticalAlignment.Center };
        grid.Children.Add(new Ellipse { Width = size, Height = size, Stroke = Of(color, 0.35), StrokeThickness = thick });
        var ring = new Ellipse
        {
            Width = size, Height = size, Stroke = Of(color), StrokeThickness = thick, StrokeDashArray = new DoubleCollection { around, around },
            RenderTransformOrigin = new Point(0.5, 0.5), RenderTransform = new RotateTransform(-90)
        };
        if (CanMove) ring.BeginAnimation(Shape.StrokeDashOffsetProperty, Move(0, around, 2600));
        else ring.StrokeDashOffset = around;
        grid.Children.Add(ring);
        return grid;
    }

    /// <summary>All that the button's look hangs on: it is drawn again only when this changes, so its motion is not cut short.</summary>
    public static string PillKey(Snapshot shot, bool isLit, bool isOpen)
    {
        Chat open = shot.Open;
        return string.Join("|", shot.Waiting, shot.IsFresh, shot.IsBusy, isLit, isOpen, open == null ? "" : open.Color + open.Percent + open.Title);
    }

    /// <summary>The thin dotted line between a button's words and its arrow.</summary>
    public static UIElement Dots(Theme theme)
    {
        return new Line { X1 = 0.5, X2 = 0.5, Y1 = 1, Y2 = 23, Width = 1, Height = 24, Stroke = theme.Dim, Opacity = 0.75, StrokeThickness = 1, StrokeDashArray = new DoubleCollection { 1, 2 }, Margin = new Thickness(0, 0, 7, 0) };
    }

    public static Border Pill(Snapshot shot, Theme theme, bool isLit, bool isOpen)
    {
        Chat open = shot.Open;
        string color = open == null ? "#4C8DF6" : open.Color, words = open == null || open.Percent == null ? "Usage" : PercentText(open.Percent);
        Brush ink = theme.Text, back = isLit ? theme.Raised : Of("#808080", 0.01); // Nearly clear, not clear: a fully clear window lets clicks through.
        var dial = new Grid { VerticalAlignment = VerticalAlignment.Center };
        if (shot.Waiting > 0)
        {
            words = shot.Waiting + " waiting";
            back = Of(Amber, isLit ? 0.42 : 0.28);
            dial.Children.Add(Ring(100, "#E9B949", 14));
        }
        else if (shot.IsFresh)
        {
            words = "Fresh 5 hours";
            dial.Children.Add(Unwinding("#3FAF6C"));
        }
        else
        {
            if (shot.IsBusy) dial.Children.Add(Glow(color));
            dial.Children.Add(Ring(open == null ? 0 : open.Percent ?? 0, color, 14));
        }
        var row = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
        row.Children.Add(dial);
        var text = Text(words, ink, 12, shot.Waiting > 0);
        text.Margin = new Thickness(6, 0, 7, 0);
        row.Children.Add(text);
        row.Children.Add(Dots(theme));
        row.Children.Add(new System.Windows.Shapes.Path
        {
            Data = Geometry.Parse(isOpen ? "M0,3.5 L3.5,0 L7,3.5" : "M0,0 L3.5,3.5 L7,0"), Stroke = theme.Dim, StrokeThickness = 1.2, VerticalAlignment = VerticalAlignment.Center
        });
        return new Border { Height = 26, Padding = new Thickness(9, 0, 8, 0), CornerRadius = new CornerRadius(7), BorderBrush = theme.Line, BorderThickness = new Thickness(1), Background = back, Child = row };
    }

    /// <summary>Slides the panel down out of the button and fades it in.</summary>
    public static void Unfold(UIElement panel)
    {
        if (!CanMove) return;
        var slide = new TranslateTransform();
        panel.RenderTransform = slide;
        slide.BeginAnimation(TranslateTransform.YProperty, Move(-14, 0, 170));
        panel.BeginAnimation(UIElement.OpacityProperty, Move(0, 1, 150));
    }
}
/// <summary>A panel that drops down under a button.</summary>
class Fold
{
    readonly Window win;
    readonly FrameworkElement anchor;
    readonly Func<UIElement> draw;
    readonly Action onChange;
    readonly bool isRightEdge;
    readonly ScrollViewer view = new ScrollViewer { VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Focusable = false };

    public Fold(string title, FrameworkElement anchor, bool isRightEdge, Func<UIElement> draw, Action onChange)
    {
        this.anchor = anchor; this.draw = draw; this.onChange = onChange; this.isRightEdge = isRightEdge;
        win = Bar.Bare();
        win.Topmost = true;
        win.Title = title;
        view.Resources.Add(typeof(System.Windows.Controls.Primitives.ScrollBar), Menus.SlimBar);
        win.Content = view;
        win.Deactivated += delegate { Close(); };
        front.Tick += delegate { TakeKeyboard(); };
        win.KeyDown += (s, e) => { if (e.Key == Key.Escape) Close(); };
    }

    /// <summary>Where it hangs while its own button is hidden.</summary>
    public FrameworkElement Other;
    public FrameworkElement At { get { return Other == null || anchor.Visibility == Visibility.Visible ? anchor : Other; } }

    public bool IsOpen { get { return win.IsVisible; } }
    /// <summary>Goes along when its button moves.</summary>
    public void Follow() { if (win.IsVisible) Place(); }
    public IntPtr Handle { get { return new WindowInteropHelper(win).Handle; } }
    public void Close() { isPending = false; if (!win.IsVisible) return; front.Stop(); Keyboard.ClearFocus(); win.Hide(); view.Content = null; onChange(); } // Drawn anew when it opens, so nothing is kept.
    public void Redraw() { if (win.IsVisible) { view.Content = draw(); Place(); } }
    /// <summary>When the mouse button was let go, as Windows tells it: a click that had to wait is known by it.</summary>
    internal static int ClickedAt;
    static Fold clicked;
    int? lastClick;
    bool isWanted, isPending, isQuick;

    /// <summary>
    /// A click on its button. Each one counts at once, also quick ones. Where opening takes longer than the time between clicks, they have to wait:
    /// those only turn what is wanted, and that is done once for all of them. Else they would go on long after the last click.
    /// </summary>
    public void Click()
    {
        int at = ClickedAt;
        isQuick = lastClick != null && unchecked(at - lastClick.Value) < 400;
        lastClick = at;
        if (clicked != null && clicked != this) clicked.isPending = false;
        clicked = this;
        if (isPending) { isWanted = !isWanted; return; }
        if (unchecked(Environment.TickCount - at) < 60) { Toggle(); return; }
        isWanted = !IsOpen;
        isPending = true;
        // After all clicks that are waiting now.
        win.Dispatcher.BeginInvoke((Action)delegate { if (!isPending) return; isPending = false; if (IsOpen != isWanted) Toggle(); }, DispatcherPriority.Background);
    }

    /// <summary>
    /// One that opens by itself leaves the keyboard where it is. One that is clicked open takes it a moment later: Claude redraws itself each
    /// time it loses and gets the keyboard, so with quick clicks on the same button it would flicker.
    /// </summary>
    public void Toggle(bool isAsked = true, bool isByKey = false)
    {
        if (win.IsVisible) { Close(); return; }
        // By a key, while there is no room for the button: it would open out of sight and take the keyboard.
        var source = PresentationSource.FromVisual(At) as HwndSource;
        if (source == null || !Win.IsWindowVisible(source.Handle) || Win.RealRect(source.Handle).T == -4000) return;
        UIElement content = draw();
        view.Content = content;
        view.ScrollToTop();
        Fold before = last != null && last != this && last.IsOpen ? last : null;
        last = this;
        bool isNow = isAsked && (isByKey || before != null && before.win.IsActive);
        win.ShowActivated = isNow;
        win.Show();
        Place();
        if (!isQuick) Draw.Unfold(content); // In quick clicks the motion would only take time from the next one.
        isQuick = false;
        if (isNow) Front(win); else if (isAsked) front.Start();
        if (before != null) before.Close(); // One that never had the keyboard does not hear that it lost it.
        onChange();
    }

    /// <summary>Takes the keyboard. The tests count it: on a desktop that is not shown Windows gives it to nobody.</summary>
    internal static Action<Window> Front = w => w.Activate();
    static Fold last;
    readonly DispatcherTimer front = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(300) };

    void TakeKeyboard()
    {
        front.Stop();
        if (!win.IsVisible || win.IsActive) return;
        Front(win);
        // Windows refuses it once something else was clicked: then the menu is no longer wanted.
        IntPtr now = Win.GetForegroundWindow();
        uint pid;
        Win.GetWindowThreadProcessId(now, out pid);
        if (now != IntPtr.Zero && pid != Process.GetCurrentProcess().Id) Close();
    }

    /// <summary>Hangs the panel under its button, one edge in line with it, and all of it on the button's screen.</summary>
    void Place()
    {
        Win.Rect size;
        IntPtr p = new WindowInteropHelper(win).Handle;
        FrameworkElement at = At;
        bool isRight = isRightEdge && at == anchor;
        var source = PresentationSource.FromVisual(at) as HwndSource;
        if (source == null) return;
        Point a = at.PointToScreen(new Point(isRight ? at.ActualWidth : 0, at.ActualHeight));
        var screen = new Win.Screen { Size = Marshal.SizeOf(typeof(Win.Screen)) };
        bool isKnown = Win.GetMonitorInfo(Win.MonitorFromWindow(source.Handle, 2), ref screen);
        // Too tall for the space below: it scrolls. With hardly any space there, it moves up instead.
        view.MaxHeight = isKnown ? Math.Max(screen.Work.B - a.Y - 4, Math.Min(400, screen.Work.B - screen.Work.T)) / source.CompositionTarget.TransformToDevice.M22 : double.PositiveInfinity;
        win.UpdateLayout();
        Win.GetWindowRect(p, out size);
        int x = (int)a.X - (isRight ? size.R - size.L : 0), y = (int)a.Y + 4;
        if (isKnown)
        {
            x = Math.Max(screen.Work.L, Math.Min(x, screen.Work.R - (size.R - size.L)));
            y = Math.Max(screen.Work.T, Math.Min(y, screen.Work.B - (size.B - size.T)));
        }
        Win.SetWindowPos(p, IntPtr.Zero, x, y, 0, 0, 0x0001 | 0x0004 | 0x0010);
    }
}

/// <summary>The buttons: Logistics and usage left of minimize, GalleryWalk and Continue with New in the middle.</summary>
class Bar : Window
{
    readonly Reader reader = new Reader();
    readonly Win.EventProc onEvent; // Held, or it is collected while Windows still calls it.
    Snapshot shot = new Snapshot { IsReading = true };
    IntPtr handle, middleHandle, leftHandle, claude;
    readonly Window middle = Bare(), left = Bare();
    readonly PanelState state = new PanelState();
    readonly MenuState menu = new MenuState();
    readonly Courier courier = new Courier(Environment.GetFolderPath(Environment.SpecialFolder.UserProfile));
    readonly Border usageSpot, logisticsSpot, walkSpot, walkArrow, newSpot, newArrow, saveSpot, saveArrow, moreSpot, syncSpot, syncArrow, dotSpot;
    readonly Border[] ownSpots = new Border[OwnButton.OnBar];
    readonly Fold usage, logistics, walk, fresh, saves, my, syncMenu, settings;
    readonly Sync sync = new Sync(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "sync.json"));
    string pillKey, walkSays = "", newSays = "", saveSays = "", ownSays = "", syncSays = "";
    /// <summary>The program it closes with. Another name is only for checking.</summary>
    public static string With = "claude";
    /// <summary>Gets another project from GitHub. Something else is only for checking.</summary>
    public static Func<string[], byte[]> Fetch = Sync.Download;
    bool isSending, isAlone, isQuitting, isLeftBare, isReplaced;
    int ownTurn;
    string middleParts = "", measuredParts = "";
    bool isShown, isReading, isCompact, isRightCompact;
    double fullWidth, fullRight, fullUsage;
    int lastWide;
    DateTime readAt;
    uint heardPid;
    readonly List<IntPtr> hooks = new List<IntPtr>();
    readonly Watch watch;
    Look look = new Look(), lastRead;
    DateTime lookedAt;
    /// <summary>What tells the chat on screen. For a moment that the title bar can't be read, that is what it said last; after it, no chat, as words are sent to it.</summary>
    Look Seen { get { return look.IsRead || lastRead == null ? look : DateTime.UtcNow - lookedAt < TimeSpan.FromSeconds(10) ? lastRead : new Look { IsRead = true }; } }
    string lastOpen;

    public static Window Bare()
    {
        return new Window
        {
            WindowStyle = WindowStyle.None, AllowsTransparency = true, Background = Brushes.Transparent, ResizeMode = ResizeMode.NoResize,
            ShowInTaskbar = false, SizeToContent = SizeToContent.WidthAndHeight, Left = -4000, Top = -4000,
            WindowStartupLocation = WindowStartupLocation.Manual, UseLayoutRounding = true
        };
    }

    Border Spot(Panel row, double gap, Action onClick)
    {
        var spot = new Border { Cursor = Cursors.Hand, Margin = new Thickness(gap, 0, 0, 0) };
        spot.MouseEnter += delegate { Redraw(); };
        spot.MouseLeave += delegate { Redraw(); };
        spot.MouseLeftButtonUp += (s, e) => { Fold.ClickedAt = e.Timestamp; onClick(); };
        row.Children.Add(spot);
        return spot;
    }

    /// <summary>The chat on screen in the app. None is better than a guess, as words are sent to it.</summary>
    Chat Here { get { return shot.Chats.FirstOrDefault(c => c.IsOpen && c.Pc == null); } }

    public Bar()
    {
        // Without the graphics card: for these few small windows it would take some 80 MB of memory, and it is no faster.
        RenderOptions.ProcessRenderMode = RenderMode.SoftwareOnly;
        WindowStyle = WindowStyle.None; AllowsTransparency = true; Background = Brushes.Transparent; ResizeMode = ResizeMode.NoResize;
        ShowInTaskbar = false; ShowActivated = false; SizeToContent = SizeToContent.WidthAndHeight; Left = -4000; Top = -4000;
        WindowStartupLocation = WindowStartupLocation.Manual; UseLayoutRounding = true; Title = "Claude usage";
        middle.ShowActivated = false;
        middle.Title = "Claude buttons";

        menu.Choices = new Choices(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "choices.json"));
        var right = new StackPanel { Orientation = Orientation.Horizontal };
        logisticsSpot = Spot(right, 0, () => logistics.Click());
        usageSpot = Spot(right, 6, () => usage.Click());
        Content = right;
        var centre = new StackPanel { Orientation = Orientation.Horizontal };
        walkSpot = Spot(centre, 0, StartWalk);
        walkArrow = Spot(centre, 0, () => walk.Click());
        newSpot = Spot(centre, 8, StartNew);
        newArrow = Spot(centre, 0, () => fresh.Click());
        saveSpot = Spot(centre, 8, StartSave);
        saveArrow = Spot(centre, 0, () => { menu.Asked = null; saves.Click(); });
        for (int i = 0; i < ownSpots.Length; i++)
        {
            int n = i;
            ownSpots[i] = Spot(centre, 8, () => StartOwn(n));
        }
        moreSpot = Spot(centre, 8, () =>
        {
            // A button half made is still there after a look at something else.
            if (!HasDraft) menu.Editing = null;
            my.Click();
        });
        middle.Content = centre;
        left.ShowActivated = false;
        left.Title = "Claude sync";
        var far = new StackPanel { Orientation = Orientation.Horizontal };
        syncSpot = Spot(far, 0, () => StartSync(false));
        syncArrow = Spot(far, 0, () => { menu.Asked = null; menu.IsOnPcs = false; syncMenu.Click(); });
        dotSpot = Spot(far, 6, () => settings.Click());
        left.Content = far;

        logistics = new Fold("Claude logistics", logisticsSpot, true, () => Menus.Logistics(shot.Files, Theme.Current()), MenuTurned);
        usage = new Fold("Claude usage details", usageSpot, true, DrawUsage, MenuTurned);
        walk = new Fold("GalleryWalk", walkSpot, false, () =>
        {
            Chat here = Here;
            return Menus.Walk(menu, here, here != null && here.CanTakePrompts, Ask.Past(here == null ? null : here.Folder), Theme.Current());
        }, MenuTurned);
        fresh = new Fold("Continue with New", newSpot, false, () => Menus.New(menu, Here, Theme.Current()), MenuTurned);
        saves = new Fold("Save points", saveSpot, false, () => Menus.Saves(menu, Here, Theme.Current()), MenuTurned);
        my = new Fold("My overlay buttons", moreSpot, false, () => Menus.Mine(menu, Here, Theme.Current()), MenuTurned);
        menu.UpdateNow = () => StartUpdate(Here == null ? null : Here.Folder);
        menu.AddPc = AddPc;
        syncMenu = new Fold("Sync", syncSpot, false, () => menu.IsOnPcs ? Menus.MyPcs(menu, reader.Pcs, reader.Link, Pcs.Here(), Theme.Current()) : Menus.SyncMenu(menu, Here, sync, Theme.Current()), MenuTurned);
        settings = new Fold("Overlay settings", dotSpot, false, () => Menus.SettingsMenu(menu, Theme.Current()), MenuTurned);
        foreach (Fold f in new[] { logistics, usage, walk, fresh, saves, my, syncMenu }) f.Other = dotSpot;
        menu.PartsChanged = delegate
        {
            isCompact = isRightCompact = false; // How wide it all is has changed: measured again.
            Redraw();
            UpdateLayout(); middle.UpdateLayout(); left.UpdateLayout();
            Place();
            settings.Redraw();
        };
        menu.Changed = delegate { Redraw(); foreach (Fold f in new[] { walk, fresh, saves, my, syncMenu }) f.Redraw(); };
        menu.MakeSave = StartSave;
        menu.PutBack = PutBack;
        menu.RunSync = (all, folder) =>
        {
            // The menu may still show the chat before this one.
            if (folder != (Here == null || Here.Folder == "" ? null : Here.Folder)) { syncMenu.Close(); return; }
            StartSync(all);
        };
        menu.PickParts = folder => { if (Here != null && folder == Here.Folder) StartSync(false, true); else syncMenu.Close(); };
        menu.Chosen = (folder, url) =>
        {
            if (syncSays != "" || IsBusy) return;
            if (Here == null || Here.Folder != folder || !menu.HasChoice(folder, sync.UrlFor(folder))) { syncMenu.Close(); return; }
            sync.Choose(folder, menu.Parts);
            menu.Parts = null;
            StartSync(false);
        };
        menu.Press = own => { my.Close(); PressOwn(own); };
        menu.KeysChanged = ListenKeys;
        menu.Walk = delegate { walk.Close(); StartWalk(); };
        menu.New = delegate { fresh.Close(); StartNew(); };

        state.Changed = delegate { Redraw(); usage.Redraw(); };
        state.Open = chat =>
        {
            usage.Close();
            // The app's own link to a chat. The id is checked, as it comes from a file.
            if (!System.Text.RegularExpressions.Regex.IsMatch(chat.AppId, "^local_[0-9a-fA-F-]{36}$")) return;
            try { Process.Start(new ProcessStartInfo("claude://claude.ai/epitaxy/" + chat.AppId) { UseShellExecute = true }); }
            catch (System.ComponentModel.Win32Exception) { }
        };

        var quit = new MenuItem { Header = "Close the overlay" };
        quit.Click += delegate { Quit(); };
        var share = new MenuItem { Header = "My PCs" };
        share.Click += delegate { ShowPcs(); };
        left.ContextMenu = ContextMenu = new ContextMenu { Items = { share, quit } }; // Also at the dots, as all the others can be hidden.
        reader.Link = new Link(Link.FromTailscale, Link.Port, Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "linking-off"));
        reader.Link.Start();
        reader.Pcs = new Pcs(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "pcs.json"));
        reader.Pcs.Start();

        SourceInitialized += delegate
        {
            handle = Quiet(this);
            HwndSource.FromHwnd(handle).AddHook(OnMessage);
        };
        left.SourceInitialized += delegate { leftHandle = Quiet(left); };
        middle.SourceInitialized += delegate { middleHandle = Quiet(middle); };
        Redraw();

        watch = new Watch(seen => Dispatcher.BeginInvoke((Action)delegate
        {
            look = seen;
            if (seen.IsRead) { lastRead = seen; lookedAt = DateTime.UtcNow; }
            Place();
            lastOpen = shot.Show(Seen, lastOpen);
            Redraw();
            usage.Redraw();
        }));
        // 0x800C: the window got another name, as it does when another chat is opened. 0x0009: a click in Claude ended. 0x8005: something else in it has the keyboard.
        onEvent = (hook, ev, h, obj, child, thread, time) =>
        {
            if (ev == 0x8005) { watch.Soon(); return; }
            if (obj != 0 || (ev == 0x800B || ev == 0x800C) && h != claude) return;
            // Windows calls this itself, outside the net in Main: a mistake here would end the program.
            try
            {
                if (ev == 0x800C || ev == 0x0003 || ev == 0x0009) watch.Soon();
                if (ev == 0x0003) ListenKeys(); // Before anything else can be typed in another app.
                if (ev == 0x0003 && !IsInFront() && Win.GetForegroundWindow() != IntPtr.Zero) CloseMenus();
                if (ev != 0x800C && ev != 0x0009) Place();
            }
            catch (Exception) { } // The timer below does the same within half a second, inside the net.
        };
        // 0x000A and 0x000B: a drag of a window starts, and ends. Heard at the start, a drag is told from a resize before the pointer gets ahead of the window.
        foreach (uint ev in new uint[] { 0x0003, 0x000A, 0x000B, 0x0016, 0x0017 })
            Win.SetWinEventHook(ev, ev, IntPtr.Zero, onEvent, 0, 0, 0);
        var follow = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(400) };
        follow.Tick += delegate { claude = Win.FindClaude(); HearClaude(); Place(); ListenKeys(); };
        follow.Start();
        // Closes with Claude. Two looks in a row, as Claude is away for a moment when it updates itself.
        int misses = 0;
        var leave = new DispatcherTimer { Interval = TimeSpan.FromSeconds(3) };
        leave.Tick += delegate
        {
            if (With == "claude" && claude != IntPtr.Zero || Win.IsOn(With)) { misses = 0; isAlone = false; return; }
            isAlone = ++misses >= 2;
            if (isAlone && !IsWriting && !isSending) Application.Current.Shutdown();
        };
        After(20, leave.Start);
        After(8, () => LookForNew(true));
        var news = new DispatcherTimer { Interval = TimeSpan.FromHours(1) };
        news.Tick += delegate { LookForNew(false); };
        news.Start();
        var refresh = new DispatcherTimer { Interval = TimeSpan.FromSeconds(4) };
        refresh.Tick += delegate { if (IsDue(isShown, reader.IsShared, (DateTime.UtcNow - readAt).TotalSeconds)) Refresh(); };
        refresh.Start();
        Refresh();
    }

    /// <summary>Hears of moves and new names from Claude alone: every move of the mouse, in any app, is told as a move too.</summary>
    void HearClaude()
    {
        uint pid = 0;
        if (claude != IntPtr.Zero) Win.GetWindowThreadProcessId(claude, out pid);
        if (pid == heardPid) return;
        heardPid = pid;
        foreach (IntPtr hook in hooks) Win.UnhookWinEvent(hook);
        hooks.Clear();
        if (pid != 0) foreach (uint ev in new uint[] { 0x0009, 0x8005, 0x800B, 0x800C }) hooks.Add(Win.SetWinEventHook(ev, ev, IntPtr.Zero, onEvent, pid, 0, 0));
    }

    /// <summary>Never takes the keyboard, and stays out of Alt+Tab.</summary>
    static IntPtr Quiet(Window w)
    {
        IntPtr h = new WindowInteropHelper(w).Handle;
        Win.SetWindowLong(h, -20, Win.GetWindowLong(h, -20) | 0x08000000 | 0x80);
        return h;
    }

    UIElement DrawUsage()
    {
        state.IsOpening = !usage.IsOpen;
        UIElement content = Draw.Panel(shot, Theme.Current(), state);
        state.IsOpening = false;
        return content;
    }

    /// <summary>Nobody sees it while Claude is hidden: half a minute is enough then, unless another PC may be showing it.</summary>
    internal static bool IsDue(bool isShown, bool isShared, double seconds) { return isShown || isShared || seconds < 0 || seconds >= 30; }

    void Refresh()
    {
        if (isReading) return;
        readAt = DateTime.UtcNow;
        isReading = true;
        ThreadPool.QueueUserWorkItem(delegate
        {
            Snapshot next = null;
            try { next = reader.Read(); } catch (Exception) { } // Tried again in a few seconds.
            reader.Tidy();
            Dispatcher.BeginInvoke((Action)delegate
            {
                isReading = false;
                if (next == null) return;
                shot = next;
                lastOpen = shot.Show(Seen, lastOpen);
                Redraw();
                // The other panels stay as they are: a list would jump back up, a text lose its cursor.
                usage.Redraw();
            });
        });
    }

    void Redraw()
    {
        if (settings == null) return;
        Choices bar = menu.Choices;
        Action<string, FrameworkElement[]> show = (part, spots) => { foreach (FrameworkElement s in spots) s.Visibility = bar.Shows(part) ? Visibility.Visible : Visibility.Collapsed; };
        show("Usage", new[] { usageSpot }); show("Logistics", new[] { logisticsSpot }); show("GalleryWalk", new[] { walkSpot, walkArrow }); show("Continue with New", new[] { newSpot, newArrow });
        show("Save point", new[] { saveSpot, saveArrow }); show("My overlay buttons", new[] { moreSpot }); show("Sync", new[] { syncSpot, syncArrow });
        // A hidden button can still be used by its key: what it says then shows at the dots.
        string says = !bar.Shows("GalleryWalk") && walkSays != "" ? walkSays : !bar.Shows("Continue with New") && newSays != "" ? newSays : !bar.Shows("Save point") && saveSays != "" ? saveSays
            : !bar.Shows("My overlay buttons") && ownSays != "" ? ownSays : !bar.Shows("Sync") ? syncSays : "";
        Theme theme = Theme.Current();
        bool isLit = usageSpot.IsMouseOver || usage.IsOpen;
        int shared = shot.Files.Count(f => f.Chats.Count > 1);
        if (says == "" && syncSays == "") isLeftBare = false;
        middleParts = string.Join("/", bar.Hidden) + "|" + string.Join("/", bar.Own.Take(ownSpots.Length).Select(o => o.Name));
        string key = string.Join("|", isLeftBare, Draw.PillKey(shot, isLit, usage.IsOpen), theme.Text, shared, logisticsSpot.IsMouseOver, logistics.IsOpen, walkSpot.IsMouseOver, walkArrow.IsMouseOver,
            walk.IsOpen, newSpot.IsMouseOver, newArrow.IsMouseOver, fresh.IsOpen, walkSays, newSays, isCompact, isRightCompact, menu.Choices.Count, Here == null ? "" : Here.Title + Here.CanTakePrompts,
            saveSays, ownSays, syncSays, saveSpot.IsMouseOver, saveArrow.IsMouseOver, saves.IsOpen, moreSpot.IsMouseOver, my.IsOpen, syncSpot.IsMouseOver, syncArrow.IsMouseOver, syncMenu.IsOpen, menu.HasNew, dotSpot.IsMouseOver, settings.IsOpen, string.Join("/", bar.Hidden), says,
            string.Join("/", ownSpots.Select(o => o.IsMouseOver)), string.Join("/", menu.Choices.Own.Take(ownSpots.Length).Select(o => o.Icon + o.Name + o.Text)));
        if (key == pillKey) return;
        pillKey = key;
        Border pill = Draw.Pill(shot, theme, isLit, usage.IsOpen);
        Chat top = shot.Waiting > 0 ? shot.Chats.First(c => c.IsWaiting) : shot.Open;
        usageSpot.ToolTip = usage.IsOpen || top == null ? null : top.Title;
        usageSpot.Child = pill;
        logisticsSpot.Child = Menus.LogisticsPill(shared, theme, logisticsSpot.IsMouseOver || logistics.IsOpen, logistics.IsOpen, isRightCompact);
        logisticsSpot.ToolTip = logistics.IsOpen ? null : shared == 0 ? "Files your chats made" : shared + (shared == 1 ? " file" : " files") + " changed by more than one chat";

        walkSpot.Child = Menus.MainPart(Menus.Frames(theme.Text), isCompact ? "" : walkSays != "" ? walkSays : "GalleryWalk", theme, walkSpot.IsMouseOver);
        walkArrow.Child = Menus.ArrowPart(theme, walkArrow.IsMouseOver, walk.IsOpen);
        walkSpot.ToolTip = "GalleryWalk: " + menu.Choices.Count + " ideas. " + (Here != null && Here.CanTakePrompts ? "Sends to: " + Here.Title : "Opens a new chat");
        newSpot.Child = Menus.MainPart(Menus.Baton(theme.Text), isCompact ? "" : newSays != "" ? newSays : "Continue with New", theme, newSpot.IsMouseOver);
        newArrow.Child = Menus.ArrowPart(theme, newArrow.IsMouseOver, fresh.IsOpen);
        newSpot.ToolTip = Here == null ? "Open a Code chat first" : "Continue \"" + Here.Title + "\" in a new chat";

        saveSpot.Child = Menus.MainPart(Menus.Disk(theme.Text), isCompact ? "" : saveSays != "" ? saveSays : "Save point", theme, saveSpot.IsMouseOver);
        saveArrow.Child = Menus.ArrowPart(theme, saveArrow.IsMouseOver, saves.IsOpen);
        saveSpot.ToolTip = Here == null ? "Open a Code chat first" : isCompact && saveSays != "" ? saveSays : "Save a copy of this project";
        for (int i = 0; i < ownSpots.Length; i++)
        {
            OwnButton own = i < menu.Choices.Own.Count ? menu.Choices.Own[i] : null;
            ownSpots[i].Visibility = own == null || !bar.Shows("My overlay buttons") ? Visibility.Collapsed : Visibility.Visible;
            if (own == null) continue;
            ownSpots[i].Child = Menus.Whole(Menus.Glyph(own.Icon, theme.Text), isCompact ? "" : own.Name, theme, ownSpots[i].IsMouseOver);
            ownSpots[i].ToolTip = own.Name + (Here == null ? "" : ". Sends to: " + Here.Title);
        }
        moreSpot.Child = Menus.Whole(Menus.Glyph("\uE710", theme.Text, 12), isCompact ? "" : ownSays, theme, moreSpot.IsMouseOver || my.IsOpen);
        moreSpot.ToolTip = my.IsOpen ? null : "My overlay buttons and keys";
        syncSpot.Child = Menus.MainPart(Menus.SyncIcon(menu.HasNew, theme), isLeftBare ? "" : syncSays, theme, syncSpot.IsMouseOver);
        syncArrow.Child = Menus.ArrowPart(theme, syncArrow.IsMouseOver, syncMenu.IsOpen);
        dotSpot.Child = Menus.Whole(Menus.SettingsIcon(menu.HasNew && !bar.Shows("Sync"), theme), isLeftBare ? "" : says, theme, dotSpot.IsMouseOver || settings.IsOpen);
        dotSpot.ToolTip = settings.IsOpen ? null : isLeftBare && says != "" ? says : "Overlay settings";
        syncSpot.ToolTip = Here == null || Sync.Parse(sync.UrlFor(Here.Folder)) == null ? menu.HasNew ? "The latest version of the overlay is ready. Click to update" : "Get the latest version of the overlay" : "Get the newest version of this project from GitHub";
    }

    void After(double seconds, Action act)
    {
        var timer = new DispatcherTimer { Interval = TimeSpan.FromSeconds(seconds) };
        timer.Tick += delegate { timer.Stop(); act(); };
        timer.Start();
    }

    /// <summary>Other words make the row wider or narrower: it goes to its new place at once, not at the next look.</summary>
    void Resay() { Redraw(); if (!middle.IsVisible) return; middle.UpdateLayout(); Place(); }

    void SayWalk(string words, bool isLast) { walkSays = words; Resay(); if (isLast) After(4, delegate { walkSays = ""; Resay(); }); }
    void SayNew(string words, bool isLast) { newSays = words; Resay(); if (isLast) After(4, delegate { newSays = ""; Resay(); }); }

    void SaySave(string words, bool isLast) { saveSays = words; Resay(); if (isLast) After(5, delegate { saveSays = ""; Resay(); }); }
    void SayOwn(string words, bool isLast) { int turn = ++ownTurn; ownSays = words; Resay(); if (isLast) After(4, delegate { if (turn != ownTurn) return; ownSays = ""; Resay(); }); } // Another button can be pressed while the last words still show.
    public void SaySync(string words, bool isLast) { syncSays = words; Redraw(); if (isLast) After(5, delegate { syncSays = ""; Redraw(); }); }

    IntPtr OnMessage(IntPtr h, int message, IntPtr w, IntPtr l, ref bool isDone)
    {
        if (message != 0x0312) return IntPtr.Zero; // First: other messages hold numbers of any size.
        long n = w.ToInt64() - 1;
        if (n < 0 || n >= Keys.Actions.Length) return IntPtr.Zero;
        isDone = true;
        Press((int)n);
        return IntPtr.Zero;
    }

    void Press(int n)
    {
        switch (n)
        {
            case 0: StartWalk(); break;
            case 1: StartNew(); break;
            case 2: StartSave(); break;
            case 3: StartSync(false); break;
            case 4: logistics.Toggle(true, true); break;
            case 5: usage.Toggle(true, true); break;
            default: StartOwn(n - 6); break;
        }
    }

    /// <summary>The keys are taken only while Claude, or one of these menus, is in front.</summary>
    void ListenKeys()
    {
        if (handle == IntPtr.Zero) return;
        menu.Choices.Keys.Listen(handle, isShown && IsInFront());
    }
    bool IsInFront()
    {
        IntPtr front = Win.GetForegroundWindow();
        uint pid;
        Win.GetWindowThreadProcessId(front, out pid);
        return front != IntPtr.Zero && (front == claude || pid == ownPid);
    }
    static readonly uint ownPid = (uint)Process.GetCurrentProcess().Id;

    void StartOwn(int n) { if (n < menu.Choices.Own.Count) PressOwn(menu.Choices.Own[n]); }
    void PressOwn(OwnButton own) { SendOwn(own.Text, SayOwn); }

    /// <summary>Sends words to the open chat. If it cannot take them, they are ready to paste.</summary>
    void SendOwn(string text, Action<string, bool> say)
    {
        if (isSending) return;
        Chat here = Here;
        if (here == null) { say("Open a Code chat first", true); return; }
        Action copy = delegate
        {
            bool isCopied = true;
            try { Clipboard.SetText(text); } catch (ExternalException) { isCopied = false; }
            say(isCopied ? "Copied, paste it in" : "Didn't work", true);
        };
        if (!here.CanTakeOwn) { copy(); return; }
        try { courier.Send(here.Id, text, "own"); }
        catch (Exception) { copy(); return; }
        say("Sending...", false);
        WaitTaken(isTaken => { if (isTaken) say("Sent to Claude", true); else copy(); });
    }

    /// <summary>A project's files are being saved or changed. Ending now would stop that half-way.</summary>
    bool IsBusy { get { return saveSays == "Saving..." || saveSays == "Putting back..." || syncSays == "Syncing..."; } }

    void StartSave()
    {
        if (saveSays != "" || IsBusy) return; // Not in the middle of a Sync, or the copy would be half old and half new.
        Chat here = Here;
        if (here == null || string.IsNullOrEmpty(here.Folder)) { SaySave("Open a Code chat first", true); return; }
        SaySave("Saving...", false);
        Work(delegate { int n = SavePoint.Save(here.Folder, "").LeftOut; return n == 0 ? "Saved" : "Saved, " + n + (n == 1 ? " file" : " files") + " left out"; }, words => { SaySave(words, true); saves.Redraw(); });
    }

    void PutBack(SavePoint save)
    {
        Chat here = Here;
        // The list may have been drawn for another chat than the one open now.
        if (saveSays != "" || IsBusy || here == null || !SavePoint.List(here.Folder).Any(s => s.File == save.File)) { saves.Close(); return; }
        saves.Close();
        SaySave("Putting back...", false);
        Work(delegate { int failed = SavePoint.Restore(here.Folder, save.File); return failed == 0 ? "Put back" : failed + (failed == 1 ? " file" : " files") + " not put back"; }, words => SaySave(words, true));
    }

    /// <summary>Opens the choice of parts once Claude and that chat are in front, and no other menu is open.</summary>
    void ShowParts(int turn = 0)
    {
        if (menu.Parts == null || turn > 120) return;
        bool isHere = Here != null && menu.HasChoice(Here.Folder, sync.UrlFor(Here.Folder));
        if (isHere && syncMenu.IsOpen && !menu.IsOnPcs) { syncMenu.Redraw(); return; }
        if (!isHere || !IsInFront() || IsInHand(true)) { After(1, () => ShowParts(turn + 1)); return; }
        menu.IsOnPcs = false;
        syncMenu.Toggle(false);
    }

    void AskParts(string folder, string url, List<Sync.Part> parts)
    {
        menu.Parts = parts; menu.PartsFolder = folder; menu.PartsUrl = url; menu.PartsAt = 0;
        SaySync("", false);
        ShowParts();
    }

    /// <summary>With picks, the person wants to choose the parts anew.</summary>
    void StartSync(bool takeAll, bool picks = false)
    {
        if (syncSays != "") return;
        Chat here = Here;
        string folder = here == null ? null : here.Folder;
        // Without a project's own link, it is the link of these buttons.
        if (Sync.Parse(sync.UrlFor(folder)) == null) { StartUpdate(folder); return; }
        if (IsBusy) return;
        string url = sync.UrlFor(folder);
        if (menu.HasChoice(folder, url)) { ShowParts(); return; } // Still to be answered.
        menu.Parts = null;
        bool asks = !Update.IsOurs(url), usesGit = Sync.UsesGit(folder);
        if (usesGit && !asks) { syncMenu.Close(); SendOwn(sync.Words(folder), SaySync); return; }
        if (usesGit || picks)
        {
            menu.SyncedFolder = folder; menu.Synced = null; menu.SyncWords = "";
            SaySync("Looking...", false);
            List<Sync.Part> parts = null;
            Work(delegate { parts = sync.Look(folder, picks, Fetch); return ""; }, words =>
            {
                if (words != "") { menu.SyncWords = words; SaySync("Didn't work", true); if (syncMenu.IsOpen) syncMenu.Redraw(); else if (IsInFront()) syncMenu.Toggle(false); return; }
                if (parts != null) { AskParts(folder, url, parts); return; }
                SaySync("", false);
                // The words are for the chat that was open when Sync was pressed.
                if (Here == null || Here.Folder != folder || sync.UrlFor(folder) != url) return;
                syncMenu.Close();
                SendOwn(sync.Words(folder), SaySync);
            });
            return;
        }
        menu.SyncedFolder = folder; menu.Synced = null; menu.SyncWords = "";
        SaySync("Syncing...", false);
        Sync.Outcome done = null;
        Work(delegate
        {
            done = sync.Run(folder, takeAll, Fetch, asks);
            if (done.Ask != null) return "";
            if (done.Failed > 0) return done.Failed + (done.Failed == 1 ? " file" : " files") + " not updated";
            return done.IsUpToDate ? done.Kept.Count > 0 ? done.Kept.Count + " not updated" : "Up to date" : (done.New + done.Changed + done.Removed) + " updated";
        }, words =>
        {
            if (done != null && done.Ask != null) { AskParts(folder, url, done.Ask); return; }
            menu.Synced = done;
            menu.SyncWords = done == null ? words : done.IsUpToDate ? "Nothing new to get." : done.New + " new, " + done.Changed + " changed, " + done.Removed + " removed" + (done.Failed > 0 ? ", " + done.Failed + " could not be written" : "") + ".";
            SaySync(done == null ? "Didn't work" : words, true);
            // What went wrong, or was left alone, is told in the menu.
            if (syncMenu.IsOpen) syncMenu.Redraw(); else if ((done == null || done.Kept.Count > 0) && IsInFront()) syncMenu.Toggle(false);
        });
    }

    void ShowPcs() { menu.Asked = null; menu.PcWords = ""; menu.IsOnPcs = true; if (syncMenu.IsOpen) syncMenu.Redraw(); else syncMenu.Toggle(); }

    /// <summary>Looks for a newer version beside the buttons, for the red dot. It is installed when Sync is pressed, or at the start if Auto sync is on.</summary>
    void LookForNew(bool isStart, int turn = 0)
    {
        bool isNew = false, isFirst = isStart || !Update.HasAnswer; // Without a network at the start, the first answer counts as the start.
        Work(delegate { isNew = Update.IsNewer(Update.ReadPublished); return ""; }, words =>
        {
            // The PC may just have woken up, without a network yet.
            if (isStart && !Update.HasAnswer && turn < 5) { After(60, () => LookForNew(true, turn + 1)); return; }
            if (isNew == menu.HasNew || !isNew) return; // A failed look takes no dot away.
            menu.HasNew = true;
            Redraw();
            if (isFirst) AutoSync();
        });
    }

    /// <summary>Waits while a menu is open, so nothing disappears under the person's hands.</summary>
    void AutoSync()
    {
        if (!menu.Choices.IsAutoSync || !menu.HasNew) return;
        if (syncSays != "" || IsInHand(true)) { After(5, AutoSync); return; }
        StartUpdate(Here == null ? null : Here.Folder, true);
    }

    /// <summary>A menu is open, or an overlay button is half made. The Sync menu itself does not count while it only tells how the update goes.</summary>
    bool IsInHand(bool withSync)
    {
        return new[] { usage, logistics, walk, fresh, saves, my, settings }.Any(f => f.IsOpen) || syncMenu.IsOpen && (withSync || menu.IsOnPcs || menu.Parts != null) || HasDraft;
    }

    bool HasDraft { get { OwnButton was = menu.Editing, draft = menu.Draft; return was != null && draft != null && (was.Name != draft.Name || was.Text != draft.Text); } }

    void AddPc(string address)
    {
        if (menu.PcWords == "Connecting...") return;
        menu.PcWords = "Connecting...";
        syncMenu.Redraw();
        Work(delegate { return reader.Pcs.Add(address); }, words => { menu.PcWords = words; if (menu.IsOnPcs) syncMenu.Redraw(); });
    }

    static string AppFolder { get { return AppDomain.CurrentDomain.BaseDirectory; } }

    void StartUpdate(string folder, bool isAuto = false)
    {
        if (syncSays != "") return;
        menu.IsOnPcs = false;
        menu.SyncedFolder = folder; menu.Synced = null; menu.SyncWords = "";
        SaySync("Checking...", false);
        bool isNew = false;
        Work(delegate { isNew = Update.Run(AppFolder, Sync.Download); return "Latest version"; }, words =>
        {
            if (isNew) { SaySync("Updating...", false); Restart(); return; }
            bool isFine = words == "Latest version";
            if (isFine) menu.HasNew = false;
            menu.SyncWords = isFine ? "You already have the latest version of the overlay." : words;
            SaySync(isFine ? words : "Didn't work", true);
            if (syncMenu.IsOpen) syncMenu.Redraw(); else if (!isFine && !isAuto && IsInFront()) syncMenu.Toggle(false);
        });
    }

    /// <summary>Files are being written: a save point, a note, a project from GitHub or a new version.</summary>
    bool IsWriting { get { return saveSays != "" || newSays != "" || syncSays != ""; } }

    /// <summary>Windows wants to log off or shut down: it waits only while files are really being written.</summary>
    public bool HoldsUp { get { return saveSays != "" || newSays != "" || syncSays != "" && !isReplaced; } }

    /// <summary>Closes, once no file can be left half written.</summary>
    void Quit() { isQuitting = true; if (IsWriting || isSending) After(1, Quit); else Application.Current.Shutdown(); }

    /// <summary>Starts the new version once nothing is being saved or sent, and no menu is open. A half made button is waited for at most ten minutes.</summary>
    void Restart() { isReplaced = true; Restart(0); }
    void Restart(int waited)
    {
        bool isEnding = isQuitting || isAlone;
        if (saveSays != "" || newSays != "" || isSending || !isEnding && IsInHand(false) && !(waited > 600 && !my.IsOpen)) { After(1, () => Restart(waited + 1)); return; }
        if (isEnding) { Application.Current.Shutdown(); return; } // The new version is in place, and starts the next time.
        try { Update.StartNew(AppFolder); }
        catch (System.ComponentModel.Win32Exception) { isReplaced = false; SaySync(Update.PutBack(AppFolder) ? "Didn't work" : "Close and open me", true); return; }
        Application.Current.Shutdown();
    }

    /// <summary>Does something slow beside the buttons, then tells how it went.</summary>
    void Work(Func<string> act, Action<string> then)
    {
        ThreadPool.QueueUserWorkItem(delegate
        {
            string words;
            try { words = act(); }
            catch (Trouble e) { words = e.Message; }
            catch (Exception) { words = "Didn't work"; }
            Dispatcher.BeginInvoke((Action)delegate { then(words); });
        });
    }

    void WaitTaken(Action<bool> then)
    {
        isSending = true;
        int turns = 0;
        bool wasTaken = false;
        var wait = new DispatcherTimer { Interval = TimeSpan.FromSeconds(1) };
        wait.Tick += delegate
        {
            bool isTaken = courier.IsTaken();
            // The mod takes nothing older than 8 seconds, so past 12 it can no longer arrive.
            if (!isTaken && ++turns < 12) return;
            if (isTaken && !wasTaken) { wasTaken = true; return; } // One more look, whether it was refused after all.
            isTaken = isTaken && !courier.HasFailed();
            wait.Stop();
            isSending = false;
            try { courier.Cancel(); } catch (IOException) { } catch (UnauthorizedAccessException) { }
            then(isTaken);
        };
        wait.Start();
    }

    void StartWalk()
    {
        // While it says something, a click has just been taken: a second one would start a second walk.
        if (walkSays != "" || isSending) return;
        Chat here = Here;
        string text = Ask.Walk(menu.Choices);
        if (here == null || !here.CanTakePrompts) { WalkInNew(here, text); return; }
        try { courier.Send(here.Id, text); }
        catch (Exception) { WalkInNew(here, text); return; }
        SayWalk("Sending...", false);
        WaitTaken(isTaken => { if (isTaken) SayWalk("Sent to Claude", true); else WalkInNew(here, text); });
    }

    void WalkInNew(Chat here, string text)
    {
        bool isOpen = false;
        try
        {
            string folder = here == null ? null : here.Folder;
            if (string.IsNullOrEmpty(folder)) { SayWalk("Open a Code chat first", true); return; }
            if (!Directory.Exists(folder)) throw new DirectoryNotFoundException(); // Not made again, empty.
            Directory.CreateDirectory(Path.Combine(folder, Ask.Ideas));
            string title = here.Title.Length > 80 ? here.Title.Substring(0, 80) : here.Title;
            File.WriteAllText(Path.Combine(folder, Ask.Ideas, "next-walk.md"), "\"This chat\" below means the project in this folder, last worked on in the chat \"" + title + "\".\n\n" + text, Ask.Plain);
            isOpen = Ask.OpenNew(folder, "Do the GalleryWalk described in " + Ask.Ideas + "/next-walk.md");
        }
        catch (Exception) { }
        SayWalk(isOpen ? "Press Enter there" : "Didn't work", true);
    }

    void StartNew()
    {
        if (newSays != "") return;
        Chat here = Here;
        if (here == null || string.IsNullOrEmpty(here.Folder) || here.SavedAt == null) { SayNew("Open a Code chat first", true); return; }
        SayNew("Writing note...", false);
        var files = shot.Files.Where(f => f.Chats.Any(c => c.Id == here.Id)).ToList();
        ThreadPool.QueueUserWorkItem(delegate
        {
            string words = null;
            try
            {
                string setup = Ask.Setup(here.Folder, menu.Choices.Agents);
                Ask.Save(here.Folder, Ask.Note(here.SavedAt, here.Title, menu.Choices, files, setup));
                words = Ask.Continue(here.Title, setup != "", menu.Choices);
            }
            catch (Exception) { }
            GC.Collect(); // A long chat went through memory, and the overlay is idle most of the time.
            Dispatcher.BeginInvoke((Action)delegate { SayNew(words != null && Ask.OpenNew(here.Folder, words) ? "Press Enter there" : "Didn't work", true); });
        });
    }

    public void Try(int step)
    {
        Fold[] all = { logistics, usage, walk, fresh, saves, my, syncMenu, settings };
        if (step > 0 && step <= all.Length) all[step - 1].Close();
        if (step < all.Length) all[step].Toggle();
    }

    void SetShown(bool shown)
    {
        if (shown == isShown) return;
        isShown = shown;
        if (shown) { Show(); return; }
        CloseMenus();
        Hide();
        middle.Hide();
        left.Hide();
    }

    /// <summary>The menus are on top of everything, so they may not stay when another app comes to the front.</summary>
    void CloseMenus()
    {
        foreach (Fold f in new[] { logistics, usage, walk, fresh, saves, my, syncMenu, settings }) f.Close();
        ContextMenu.IsOpen = false;
    }

    int turnedAt;
    void MenuTurned() { turnedAt = Environment.TickCount; Redraw(); Raise(); }

    static bool IsTopmost(IntPtr h) { return (Win.GetWindowLong(h, -20) & 8) != 0; }

    /// <summary>
    /// While a menu is open the buttons are on top, right under it. Once it closes, Windows puts Claude in front, and so over the buttons:
    /// they would be gone until the next look. Place puts them back, directly over Claude, when that is done.
    /// </summary>
    void Raise()
    {
        Fold open = Menu();
        if (open == null) return;
        foreach (IntPtr h in new[] { handle, middleHandle, leftHandle })
            if (h != IntPtr.Zero && !IsTopmost(h)) Win.SetWindowPos(h, open.Handle, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010);
    }

    void Lower()
    {
        var mine = new[] { handle, middleHandle, leftHandle };
        if (Menu() != null || !mine.Any(IsTopmost)) return;
        // Claude may still be on its way to the front, and would then land over them. Another app never has to wait.
        if (unchecked(Environment.TickCount - turnedAt) < 200 && !IsOtherInFront()) return;
        IntPtr above = Win.GetWindow(claude, 3);
        while (above != IntPtr.Zero && mine.Contains(above)) above = Win.GetWindow(above, 3);
        if (above == IntPtr.Zero || IsTopmost(above)) above = new IntPtr(-2);
        foreach (IntPtr h in mine) if (IsTopmost(h)) Win.SetWindowPos(h, above, 0, 0, 0, 0, 0x0001 | 0x0002 | 0x0010);
    }

    bool IsOtherInFront()
    {
        IntPtr front = Win.GetForegroundWindow();
        uint pid;
        Win.GetWindowThreadProcessId(front, out pid);
        return front != IntPtr.Zero && pid != ownPid && pid != heardPid;
    }

    Fold Menu() { return new[] { logistics, usage, walk, fresh, saves, my, syncMenu, settings }.FirstOrDefault(f => f.IsOpen); }

    /// <summary>Puts a window directly over another one, never over other apps.</summary>
    static bool Put(IntPtr h, IntPtr under, int x, int y)
    {
        Win.Rect mine = Win.RealRect(h);
        IntPtr above = Win.GetWindow(under, 3);
        bool isOver = above == h || IsTopmost(h); // On top while a menu is open: only its place counts then.
        if (isOver && mine.L == x && mine.T == y) return false;
        IntPtr after = IntPtr.Zero;
        if (!isOver)
            after = above == IntPtr.Zero || (Win.GetWindowLong(above, -20) & 8) != 0 ? new IntPtr(-2) : above;
        IntPtr was = Win.RealPixels();
        Win.SetWindowPos(h, after, x, y, 0, 0, 0x0001 | 0x0010 | (isOver ? 0x0004u : 0));
        Win.SetThreadDpiAwarenessContext(was);
        return mine.L != x || mine.T != y;
    }

    void Place()
    {
        Win.Rect frame;
        int cloaked = 0;
        if (claude == IntPtr.Zero || !Win.IsWindow(claude) || !Win.IsWindowVisible(claude) || Win.IsIconic(claude)
            || Win.DwmGetWindowAttribute(claude, 9, out frame, 16) != 0
            || Win.DwmGetWindowAttribute(claude, 14, out cloaked, 4) == 0 && cloaked != 0) { watch.Target = IntPtr.Zero; SetShown(false); return; }
        watch.Target = claude;
        double scale = Win.GetDpiForWindow(claude) / 96.0;
        if (Snap.IsNow(claude, frame, scale)) { SetShown(false); return; }
        SetShown(true);
        Lower();
        Func<double, int> px = v => (int)Math.Round(v * scale);
        int y = frame.T + px(22), gap = px(8), wide = frame.R - frame.L;
        // Windows' three buttons take 46 pixels each; the app's own reach about 300 in from the left.
        int from = px(300), to = wide - px(3 * 46 + 6);
        if (wide != lastWide) { lastWide = wide; watch.Soon(); }
        List<Span> taken = look.TakenAt(wide);

        var row = (FrameworkElement)Content;
        if (!isRightCompact && row.ActualWidth > 0) { fullRight = row.ActualWidth; fullUsage = usageSpot.ActualWidth; }
        // The usage button's own words change too, also while Logistics is without its word.
        bool isTight = Span.Fit(taken, from, to, px(fullRight + usageSpot.ActualWidth - fullUsage), to, gap) == null;
        if (isTight != isRightCompact) { isRightCompact = isTight; Redraw(); UpdateLayout(); }
        // From the content and Claude's own scaling: out of sight, the window has the size of another screen.
        Func<double, int> up = v => (int)Math.Ceiling(Math.Round(v * scale, 2));
        int width = up(row.ActualWidth), high = up(row.ActualHeight);
        bool isEmpty = !menu.Choices.Shows("Logistics") && !menu.Choices.Shows("Usage");
        int? at = isEmpty ? null : Span.Fit(taken, from, to, width, to - width, gap);
        // No room at all: out of sight, as it must not cover the app's own buttons.
        if (at == null && !isEmpty) foreach (Fold f in new[] { logistics, usage }) if (f.At != dotSpot) f.Close(); // One whose button is hidden hangs at the dots.
        if (Put(handle, claude, at == null ? -4000 : frame.L + at.Value, at == null ? -4000 : y - high / 2)) { logistics.Follow(); usage.Follow(); }

        if (at != null) taken.Add(new Span(at.Value - gap, at.Value + width + gap));
        // Sync: as far left as it can be, beside the app's own Chat and Code buttons, with as much room there as above it.
        if (!left.IsVisible) left.Show();
        left.UpdateLayout();
        var far = (FrameworkElement)left.Content;
        width = up(far.ActualWidth); high = up(far.ActualHeight);
        at = Span.FitSync(taken, px(286), to, width, y - high / 2 - frame.T);
        if (at == null && !isLeftBare && dotSpot.IsVisible)
        {
            // Without its words it may still fit. With no words shown this changes nothing.
            isLeftBare = true; Redraw(); left.UpdateLayout();
            width = up(far.ActualWidth);
            at = Span.FitSync(taken, px(286), to, width, y - high / 2 - frame.T);
        }
        if (at == null) { foreach (Fold f in new[] { logistics, usage, walk, fresh, saves, my, syncMenu, settings }) if (f == syncMenu || f == settings || f.At == dotSpot) f.Close(); }
        else taken.Add(new Span(at.Value - gap, at.Value + width + gap));
        if (Put(leftHandle, middle.IsVisible ? middleHandle : handle, at == null ? -4000 : frame.L + at.Value, at == null ? -4000 : y - high / 2)) foreach (Fold f in new[] { logistics, usage, walk, fresh, saves, my, syncMenu, settings }) f.Follow();

        row = (FrameworkElement)middle.Content;
        bool isSaying = walkSays != "" || newSays != "" || saveSays != "" || ownSays != "";
        if (measuredParts != middleParts && !isSaying)
        {
            measuredParts = middleParts; // Other buttons than before: measured with their words again.
            if (isCompact) { isCompact = false; Redraw(); middle.UpdateLayout(); }
        }
        if (!isCompact && !isSaying && row.ActualWidth > 0) fullWidth = row.ActualWidth;
        isTight = Span.Fit(taken, from, to, px(fullWidth), (wide - px(fullWidth)) / 2, gap) == null
            || isSaying && (isCompact || Span.Fit(taken, from, to, px(row.ActualWidth), (wide - px(row.ActualWidth)) / 2, gap) == null); // Longer words may not push all the buttons away.
        if (isTight != isCompact) { isCompact = isTight; Redraw(); middle.UpdateLayout(); }
        if (!middle.IsVisible) middle.Show();
        width = up(row.ActualWidth); high = up(row.ActualHeight);
        isEmpty = new[] { "GalleryWalk", "Continue with New", "Save point", "My overlay buttons" }.All(p => !menu.Choices.Shows(p));
        at = isEmpty ? null : Span.Fit(taken, from, to, width, (wide - width) / 2, gap);
        if (at == null && !isEmpty) { walk.Close(); fresh.Close(); saves.Close(); my.Close(); }
        if (Put(middleHandle, handle, at == null ? -4000 : frame.L + at.Value, at == null ? -4000 : y - high / 2)) { walk.Follow(); fresh.Follow(); saves.Follow(); my.Follow(); }
    }
}

static class Program
{
    static void Save(UIElement drawing, string path)
    {
        var host = new Border { Child = drawing, Padding = new Thickness(12), Background = Draw.Of("#1B1B1B") };
        host.Measure(new Size(double.PositiveInfinity, double.PositiveInfinity));
        host.Arrange(new System.Windows.Rect(host.DesiredSize));
        host.UpdateLayout();
        var image = new RenderTargetBitmap((int)(host.ActualWidth * 2), (int)(host.ActualHeight * 2), 192, 192, PixelFormats.Pbgra32);
        image.Render(host);
        var png = new PngBitmapEncoder();
        png.Frames.Add(BitmapFrame.Create(image));
        using (var f = File.Create(path)) png.Save(f);
    }

    /// <summary>Made-up chats in every state, for a look at all of them at once.</summary>
    static Snapshot Sample()
    {
        DateTime now = DateTime.UtcNow;
        var shot = new Snapshot { LimitsAt = now, FullAt = now.AddMinutes(95) };
        shot.Limits.Add(new Limit { Kind = "five_hour", Percent = 62, ResetsAt = now.AddMinutes(150) });
        shot.Limits.Add(new Limit { Kind = "seven_day", Percent = 58, ResetsAt = now.AddDays(3.9) });
        shot.Pcs["OtherPC"] = now.AddMinutes(-4);
        shot.Chats.Add(new Chat { Id = "a", AppId = "x", Project = "School", Title = "Essay help", Color = "#D1A12A", Percent = 9, WindowTokens = 7000000, Tokens = 7000000, TotalTokens = 21000000, IsWaiting = true, LastAt = now, Doing = { "Waiting for you: input" } });
        shot.Chats.Add(new Chat { Id = "b", AppId = "x", Project = "Holiday", Title = "Holiday plan", Color = "#4C8DF6", Percent = 22, WindowTokens = 18000000, Tokens = 24000000, TotalTokens = 64000000, IsOpen = true, IsBusy = true, LastAt = now, Doing = { "Editing plan.md" } });
        shot.Chats.Add(new Chat { Id = "c", AppId = "x", Project = "My game", Title = "Game save bug", Color = "#3FAF6C", Percent = 19, WindowTokens = 15000000, Tokens = 25000000, TotalTokens = 110000000, LastAt = now, Doing = { "Last request: 4.8M, about 6%" } });
        shot.Chats.Add(new Chat { Id = "d", Pc = "OtherPC", Project = "Photos", Title = "Photo sorter", Color = "#E0609B", Percent = 12, WindowTokens = 9500000, Tokens = 9500000, TotalTokens = 9500000, IsBusy = true, LastAt = now, Doing = { "Working" } });
        int older = 0;
        foreach (string color in new[] { "#A074E8", "#E8833A", "#2BA8A8" })
            shot.Chats.Add(new Chat { Id = color, Project = "Holiday", Title = new[] { "Packing list", "Find a hotel", "Train times" }[older], Color = color, Percent = 0, Tokens = 2400000 / ++older, TotalTokens = 5200000 / older, LastAt = now.AddHours(-6) });
        foreach (Chat chat in shot.Chats) chat.WindowCost = chat.Percent ?? 0; // So each project's % is the sum of its chats'.
        shot.Files.Add(new FileUse { Path = "C:\\Shop\\index.html", At = now.AddMinutes(-4), Chats = { shot.Chats[1], shot.Chats[2] } });
        int n = 0;
        foreach (string name in new[] { "plan.docx", "map.png", "save.js", "a file with quite a long name that has to be cut somewhere.txt" })
            shot.Files.Add(new FileUse { Path = "C:\\Shop\\" + name, At = now.AddMinutes(-15 * ++n), IsMade = n != 3, Chats = { shot.Chats[n % 3] } });
        return shot;
    }

    [STAThread]
    static void Main(string[] args)
    {
        // For checking the look: draws the button and the panel to a picture and ends.
        if (args.Length == 2 && (args[0] == "--picture" || args[0] == "--sample"))
        {
            Snapshot shot = args[0] == "--sample" ? Sample() : new Reader().Read();
            Theme theme = Theme.Current();
            var both = new StackPanel();
            var pills = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Right, Margin = new Thickness(0, 0, 0, 4) };
            if (args[0] == "--sample")
            {
                var reset = new Snapshot();
                reset.Limits.Add(new Limit { Kind = "five_hour", Percent = 80, ResetsAt = DateTime.UtcNow.AddSeconds(-5) });
                pills.Children.Add(Draw.Pill(reset, theme, false, false));
                var busy = Sample();
                foreach (Chat c in busy.Chats) c.IsWaiting = false;
                pills.Children.Add(Draw.Pill(busy, theme, false, false));
            }
            pills.Children.Add(Draw.Pill(shot, theme, true, true));
            both.Children.Add(pills);
            both.Children.Add(Draw.Panel(shot, theme, new PanelState { Unfolded = { "|Holiday" } }));
            // The new buttons and panels, beside the usage ones.
            var row = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Center, Margin = new Thickness(0, 0, 0, 4) };
            row.Children.Add(Menus.MainPart(Menus.Frames(theme.Text), "GalleryWalk", theme, false));
            row.Children.Add(Menus.ArrowPart(theme, false, true));
            row.Children.Add(Menus.MainPart(Menus.Baton(theme.Text), "Continue with New", theme, false));
            row.Children.Add(Menus.ArrowPart(theme, false, false));
            row.Children.Add(Menus.LogisticsPill(shot.Files.Count(f => f.Chats.Count > 1), theme, true, true));
            Chat here = shot.Open;
            var samplePlace = new Chat { Title = "Holiday plan", Folder = Path.Combine(Path.GetTempPath(), "Shop") };
            var past = Ask.Past(here == null ? null : here.Folder);
            var choices = new Choices(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "choices.json"));
            var panels = new WrapPanel { Width = 1600 };
            foreach (UIElement panel in new[] { both, Menus.Logistics(shot.Files, theme), Menus.Walk(new MenuState { Choices = args[0] == "--sample" ? new Choices("") { Count = "33" } : choices }, here, true, past, theme),
                Menus.Walk(new MenuState { Choices = choices, IsOnPast = true }, here, true, past, theme), Menus.New(new MenuState { Choices = choices }, here, theme),
                Menus.Mine(new MenuState { Choices = new Choices("") }, here, theme), Menus.Mine(new MenuState { Choices = new Choices("") { Own = { new OwnButton { Name = "Explain", Icon = Menus.Glyphs[1], Text = "x" }, new OwnButton { Name = "Test it", Icon = Menus.Glyphs[2], Text = "x" } } } }, here, theme),
                Menus.Mine(new MenuState { Choices = new Choices(""), IsOnKeys = true }, here, theme), Menus.Mine(new MenuState { Choices = new Choices(""), Editing = new OwnButton(), Draft = new OwnButton { Name = "Explain", Icon = Menus.Glyphs[1], Text = "Explain what you just did" } }, here, theme),
                Menus.SettingsMenu(new MenuState { Choices = new Choices("") { Hidden = { "Logistics" } } }, theme), Menus.Saves(new MenuState(), samplePlace, theme), Menus.SyncMenu(new MenuState { Choices = new Choices("") { IsAutoSync = true }, SyncedFolder = samplePlace.Folder, SyncWords = "You already have the latest version of the overlay." }, samplePlace, new Sync(""), theme), Menus.SampleParts(samplePlace, theme), Menus.MyPcs(new MenuState { IsOnPcs = true }, new Pcs("", "MY-LAPTOP", System.Net.IPAddress.Loopback, 0, 0), null, "192.168.1.20", theme) })
                panels.Children.Add(new Border { Child = panel, Margin = new Thickness(0, 0, 14, 14), VerticalAlignment = VerticalAlignment.Top });
            var page = new StackPanel();
            page.Children.Add(row);
            page.Children.Add(panels);
            row.Children.Add(Menus.MainPart(Menus.Disk(theme.Text), "Save point", theme, false));
            row.Children.Add(Menus.ArrowPart(theme, false, false));
            row.Children.Add(Menus.Whole(Menus.Glyph(Menus.Glyphs[1], theme.Text), "Explain", theme, false));
            row.Children.Add(Menus.Whole(Menus.Glyph("\uE710", theme.Text, 12), "", theme, false));
            row.Children.Add(Menus.MainPart(Menus.SyncIcon(true, theme), "", theme, false));
            row.Children.Add(Menus.ArrowPart(theme, false, false));
            row.Children.Add(Menus.Whole(Menus.SettingsIcon(false, theme), "", theme, false));
            foreach (Panel line in new[] { row, pills }) foreach (Border b in line.Children) if (b.CornerRadius.TopLeft > 0) b.Margin = new Thickness(8, 0, 0, 0);
            Save(page, args[1]);
            return;
        }
        if (args.Length == 2 && args[0] == "--with") Bar.With = args[1];
        bool isUpdated = args.Length == 2 && args[0] == "--after";
        if (isUpdated) Update.After(args[1], AppDomain.CurrentDomain.BaseDirectory);
        using (var one = new Mutex(false, "ClaudeUsageBar"))
        {
            // A short wait, as the one before may be closing just now, when Claude is closed and opened again.
            try { if (!one.WaitOne(5000)) return; }
            catch (AbandonedMutexException) { } // It ended, so this one is next.
            var app = new Application { ShutdownMode = ShutdownMode.OnExplicitShutdown };
            // One mistake must not take all the buttons away. It is written down, and only many in a row end it.
            var errors = new Queue<DateTime>();
            app.DispatcherUnhandledException += (from, e) =>
            {
                errors.Enqueue(DateTime.UtcNow);
                while (errors.Peek() < DateTime.UtcNow.AddMinutes(-1)) errors.Dequeue();
                try { File.WriteAllText(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "last-error.txt"), DateTime.Now.ToString("s") + "\r\n" + e.Exception); } catch (Exception) { }
                e.Handled = errors.Count < 20;
            };
            var bar = new Bar();
            new WindowInteropHelper(bar).EnsureHandle();
            app.SessionEnding += (from, e) => { e.Cancel = bar.HoldsUp; };
            if (isUpdated) bar.SaySync("Updated", true);
            // For checking: opens each panel by itself, one after the other.
            if (args.Length == 1 && args[0] == "--try")
            {
                int step = 0;
                var tries = new DispatcherTimer { Interval = TimeSpan.FromSeconds(3) };
                tries.Tick += delegate { bar.Try(step); if (++step == 8) tries.Stop(); };
                tries.Start();
            }
            app.Run();
        }
    }
}
