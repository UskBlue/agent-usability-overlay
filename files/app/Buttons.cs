// The buttons beside the usage one: Logistics, GalleryWalk and Continue with New.
// GalleryWalk hands its prompt to the usage mod in the open chat, through a small file.
// Continue with New writes HANDOFF.md about the open chat into that chat's folder, and opens a new
// chat that is told to read it. Nothing here leaves this PC.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Net;
using System.Text;
using System.Text.RegularExpressions;
using System.Web.Script.Serialization;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Input;
using System.Windows.Media;
using Path = System.IO.Path;

/// <summary>A file one or more chats made or changed in the last 24 hours.</summary>
class FileUse
{
    public string Path;
    public DateTime At;
    public bool IsMade;
    public List<Chat> Chats = new List<Chat>();
}

class Idea { public string Walk, Name, What, Page; public int Number; }

/// <summary>Reads and writes a settings file so that a cut-off or locked one loses nothing. The version before is kept beside it, as .old.</summary>
static class Settings
{
    /// <summary>The file as last written, or else the version before it; null when there is neither.</summary>
    public static object Read(string file)
    {
        foreach (string each in new[] { file, file + ".old" })
            for (int turn = 0; turn < (each == file ? 30 : 5); turn++) // Waits rather long for the first: the one before it would lose what was changed last.
                try
                {
                    var map = new JavaScriptSerializer { MaxJsonLength = int.MaxValue }.DeserializeObject(File.ReadAllText(each)) as Dictionary<string, object>;
                    if (map != null) return map;
                    break;
                }
                catch (FileNotFoundException) { break; }
                catch (IOException) { System.Threading.Thread.Sleep(100); } // In use for a moment, as by a virus scanner.
                catch (Exception) { break; } // Not whole.
        return null;
    }

    /// <summary>Written beside it first, then swapped in, so the file is never half there.</summary>
    public static void Write(string file, object map)
    {
        string text = new JavaScriptSerializer { MaxJsonLength = int.MaxValue }.Serialize(map);
        for (int turn = 0; turn < 3; turn++)
            try
            {
                File.WriteAllText(file + ".new", text, Ask.Plain);
                if (File.Exists(file)) File.Replace(file + ".new", file, file + ".old", true); else File.Move(file + ".new", file);
                return;
            }
            catch (IOException) { System.Threading.Thread.Sleep(50); }
            catch (UnauthorizedAccessException) { return; }
    }
}

/// <summary>What the person picked in the two menus, kept between runs.</summary>
class Choices
{
    public static readonly string[] Counts = { "10", "25", "50", "75", "100" };
    public static readonly string[] Levels = { "Quick", "Normal", "Deep" };
    /// <summary>What the ideas are about, and how that is put to Claude.</summary>
    public static readonly Dictionary<string, string> Styles = new Dictionary<string, string> {
        { "Visual", "how it looks: colors, shapes, icons, type" },
        { "Function", "new things it can do" },
        { "Optimization", "making it faster, lighter and cheaper to run" },
        { "Layout", "where things sit, and what is seen first" },
        { "Ease of use", "fewer clicks, clearer words, easier to learn" },
        { "Automation", "things it could do by itself" },
        { "Motion", "animation, transitions and feedback when something happens" },
        { "Reliability", "fewer errors, and safer when something goes wrong" },
        { "Connections", "working together with other apps, files and devices" },
        { "Cleanup", "what to simplify, merge or take away" } };
    public static readonly string[] Sizes = { "Short", "Medium", "Long" };
    public static readonly string[] Actions = { "Just catch up", "Next step", "Keep going" };

    public string Count = "50", Level = "Normal", WalkExtra = "", Detail = "Medium", Agents = "Short", Action = "Next step", NewExtra = "";
    /// <summary>The person's own buttons and keys.</summary>
    public List<OwnButton> Own = new List<OwnButton>();
    public Keys Keys;
    /// <summary>The styles picked. None means random.</summary>
    public List<string> Picked = new List<string> { "Visual", "Function" };
    public bool IsRemembering = true;
    /// <summary>A new version of the buttons is put in place by itself when they start, which is when Claude starts. On until the person turns it off.</summary>
    public bool IsAutoSync { get { return autoSync ?? true; } set { autoSync = value; } }
    /// <summary>What the person chose; null when they never touched the switch, and then it isn't saved either. Versions 2 to 11 saved "off" for both, so an "off" in the file stays off.</summary>
    bool? autoSync;
    /// <summary>What can be left out of the title bar, in the order it has there. The three dots always show, or nothing could be brought back.</summary>
    public static readonly string[] Parts = { "Sync", "GalleryWalk", "Continue with New", "Save point", "My overlay buttons", "Logistics", "Usage" };
    public List<string> Hidden = new List<string>();
    public bool Shows(string part) { return !Hidden.Contains(part); }
    readonly string file;

    static string OneOf(object map, string key, string[] all, string other) { string v = Reader.Str(map, key); return all.Contains(v) ? v : other; }

    public const int MostIdeas = 200;

    /// <summary>Takes a typed number of ideas, at most 200. Anything else changes nothing.</summary>
    public bool SetCount(string text)
    {
        int n;
        if (!int.TryParse(text, System.Globalization.NumberStyles.None, System.Globalization.CultureInfo.InvariantCulture, out n) || n < 1) return false;
        Count = Math.Min(n, MostIdeas).ToString(System.Globalization.CultureInfo.InvariantCulture);
        return true;
    }

    public Choices(string file)
    {
        this.file = file;
        object map = Settings.Read(file);
        SetCount(Reader.Str(map, "count"));
        Level = OneOf(map, "level", Levels, Level);
        var picked = Styles.Keys.Where(s => Reader.Items(map, "styles").Contains(s)).ToList();
        if (picked.Count > 0 || Reader.Get(map, "styles") != null) Picked = picked;
        foreach (object row in Reader.Items(map, "own").Take(OwnButton.Most))
            if (Reader.Str(row, "name") != "" && Reader.Str(row, "text") != "") Own.Add(new OwnButton { Name = Reader.Str(row, "name"), Icon = Reader.Str(row, "icon"), Text = Reader.Str(row, "text") });
        Keys = new Keys(Reader.Get(map, "keys"));
        Detail = OneOf(map, "detail", Sizes, Detail);
        Agents = OneOf(map, "agents", Sizes, Agents);
        Action = OneOf(map, "action", Actions, Action);
        WalkExtra = Reader.Str(map, "walkExtra");
        NewExtra = Reader.Str(map, "newExtra");
        if (Reader.Get(map, "remember") is bool) IsRemembering = (bool)Reader.Get(map, "remember");
        Hidden = Parts.Where(p => Reader.Items(map, "hidden").Contains(p)).ToList();
        autoSync = Reader.Get(map, "autoSync") as bool?;
    }

    public void Save()
    {
        var map = new Dictionary<string, object> {
            { "count", Count }, { "level", Level }, { "styles", Picked }, { "walkExtra", WalkExtra }, { "remember", IsRemembering }, { "hidden", Hidden },
            { "detail", Detail }, { "agents", Agents }, { "action", Action }, { "newExtra", NewExtra },
            { "own", Own.Select(o => new Dictionary<string, object> { { "name", o.Name }, { "icon", o.Icon }, { "text", o.Text } }).ToList() }, { "keys", Keys.Chosen } };
        if (autoSync != null) map["autoSync"] = autoSync.Value;
        Settings.Write(file, map);
    }
}

/// <summary>The words the buttons send, and what they read to write them.</summary>
static class Ask
{
    public const string Ideas = "gallery-walk";
    public const string Notes = "continue-notes";
    public const string Handoff = "HANDOFF.md";
    /// <summary>Puts a mark for half an emoji, where the usual one stops and leaves the file empty.</summary>
    public static readonly Encoding Plain = new UTF8Encoding(false);

    public static bool Has(string folder, string name) { return File.Exists(Path.Combine(folder, name)); }

    /// <summary>What the new chat is told about AGENTS.md and CLAUDE.md; empty when the project has both.</summary>
    public static string Setup(string folder, string size)
    {
        bool hasAgents = Has(folder, "AGENTS.md"), isInside = !Has(folder, "CLAUDE.md") && Has(folder, ".claude\\CLAUDE.md"), hasClaude = isInside || Has(folder, "CLAUDE.md");
        if (hasAgents && hasClaude) return "";
        var s = new StringBuilder("\n## Do this first: AGENTS.md and CLAUDE.md\n\nOther agents read AGENTS.md in the top folder of a project, and Claude reads CLAUDE.md. The description is kept in AGENTS.md alone, so that all of them read the same one. The top folder here is " + folder + ".\n\n");
        s.Append(hasAgents ? "- AGENTS.md is already there. Leave it as it is.\n"
            : "- Make AGENTS.md, " + (size == "Long" ? "in full but under 200 lines. Describe the project: what it is, what it is for, how its parts fit together, and how to run and check it. Explain its file and folder structure: every folder, and what each file that matters holds. Leave out folders that tools fill by themselves."
                : size == "Medium" ? "in under 100 lines. Describe the project: what it is, what it is for, and how to run and check it. Explain its file and folder structure: each main folder in a line, and the few files to know first."
                : "in under 40 lines. Describe the project in a few lines, say how to run and check it, and name only the main folders.")
                + " Add what is confusing or easy to break, and the rules I gave in the old chat that still hold. Look at the real files first, and write only what you find.\n");
        s.Append(hasClaude ? "- " + (isInside ? ".claude/CLAUDE.md is already there. Add the line `@../AGENTS.md`" : "CLAUDE.md is already there. Add the line `@AGENTS.md`") + " at its top if it is missing, and leave the rest as it is.\n"
            : "- Make CLAUDE.md with this one line in it: `@AGENTS.md`\n");
        s.Append("- Keep passwords, keys and other private details out of both.\n");
        return s.ToString();
    }

    /// <summary>Writes HANDOFF.md. One that is there already is kept in the notes folder.</summary>
    public static void Save(string folder, string note)
    {
        string file = Path.Combine(folder, Handoff);
        if (File.Exists(file))
        {
            string kept = Path.Combine(folder, Notes, File.GetLastWriteTime(file).ToString("yyyy-MM-dd HHmmss") + " " + Handoff);
            Directory.CreateDirectory(Path.GetDirectoryName(kept));
            File.Copy(file, kept, true);
        }
        File.WriteAllText(file, note, Plain);
    }

    public static string Walk(Choices c)
    {
        var s = new StringBuilder();
        s.Append("GalleryWalk: brainstorm at least " + c.Count + " unique ideas for what we are working on in this chat, and show them as a gallery I can walk through and pick from.\n\n");
        s.Append(c.Level == "Quick" ? "- Level: quick. Come up with them yourself, without helpers, and keep each idea short.\n"
            : c.Level == "Deep" ? "- Level: deep. Start 4 helper agents that each brainstorm in a different direction, then keep the best and merge the ones that are too alike.\n"
            : "- Level: normal. Come up with them yourself, look at the project first, and drop ideas that are too alike.\n");
        if (c.Picked.Count == 0) s.Append("- Style: random. I don't know what I feel like, so surprise me: choose the directions yourself, as different from each other as you can, and let me filter the gallery by them.\n");
        else s.Append("- Style: " + (c.Picked.Count == 1 ? "every idea is about this:\n" : "every idea is about one of these, spread evenly, and the gallery can be filtered by them:\n"));
        foreach (string style in Choices.Styles.Keys.Where(c.Picked.Contains)) s.Append("  - " + style + ": " + Choices.Styles[style] + "\n");
        s.Append("- The gallery is one web page. Each idea is a numbered card with its own small drawing, a short name, what it does in a plain sentence or two, how big the job is, and what to know first. Add filters, a pick button on every card and a \"Copy my picks\" button. Make it a private artifact if you can, or else an HTML file in the " + Ideas + " folder.\n");
        if (c.IsRemembering)
            s.Append("- Remember ideas: " + Ideas + "/ideas.jsonl in this chat's folder lists the ideas from earlier walks. If it is there, read it first, do not repeat or reword any of them, and carry on its numbering. Afterwards add one line for each new idea, and leave the old lines alone: {\"walk\":\"<date> <short title>\",\"n\":1,\"name\":\"<name>\",\"what\":\"<one sentence>\",\"page\":\"<link or path of the gallery>\"}\n");
        if (c.WalkExtra.Trim() != "") s.Append("- Also: " + c.WalkExtra.Trim() + "\n");
        s.Append("\nThen give me the link and your five favorites. Do not build any of them until I have picked.");
        return s.ToString();
    }

    public static List<Idea> Past(string folder)
    {
        var all = new List<Idea>();
        if (string.IsNullOrEmpty(folder)) return all;
        var json = new JavaScriptSerializer();
        try
        {
            foreach (string line in File.ReadLines(Path.Combine(folder, Ideas, "ideas.jsonl"), Encoding.UTF8))
                try
                {
                    object row = json.DeserializeObject(line);
                    if (Reader.Str(row, "name") != "")
                        all.Add(new Idea { Walk = Reader.Str(row, "walk"), Name = Reader.Str(row, "name"), What = Reader.Str(row, "what"), Page = Reader.Str(row, "page"), Number = (int)Reader.Num(row, "n") });
                }
                catch (ArgumentException) { }
        }
        catch (IOException) { }
        catch (UnauthorizedAccessException) { }
        catch (ArgumentException) { } // Not a folder's name.
        return all;
    }

    /// <summary>Without halves of emoji, which can't be put in a link.</summary>
    internal static string Whole(string s) { return Regex.Replace(s, "[\uD800-\uDBFF](?![\uDC00-\uDFFF])|(?<![\uD800-\uDBFF])[\uDC00-\uDFFF]", ""); }

    /// <summary>A line without the pictures pasted in it, which are most of a long chat and slow to read.</summary>
    static string Light(string line) { return line.Length < 50000 ? line : Regex.Replace(line, "\"data\":\"[A-Za-z0-9+/=]{1000,}\"", "\"data\":\"\""); }

    class Turn { public string Asked, Answer = ""; public bool IsPosted; }

    static string Clip(string s, int most)
    {
        s = s.Trim();
        if (s.Length <= most) return s;
        if (char.IsHighSurrogate(s[most - 1])) most--; // Never half an emoji.
        return s.Substring(0, most).TrimEnd() + " [cut]";
    }

    static IEnumerable<string> Texts(object content)
    {
        if (content is string) return new[] { (string)content };
        var blocks = content as object[];
        return blocks == null ? new string[0] : blocks.Where(b => Reader.Str(b, "type") == "text").Select(b => Reader.Str(b, "text"));
    }

    /// <summary>The person's own words in a saved prompt, without what the app wraps around them.</summary>
    public static string Words(string text)
    {
        if (Regex.IsMatch(text, "<(wake|cited) [a-z-]+=\""))
        {
            var own = Regex.Matches(text, "<message [^>]*from=\"human\"[^>]*>(.*?)</message>|<cited [^>]*author=\"user\"[^>]*>(.*?)</cited>", RegexOptions.Singleline)
                .Cast<Match>().Select(m => WebUtility.HtmlDecode(m.Groups[1].Value + m.Groups[2].Value).Trim());
            return string.Join("\n", own);
        }
        text = Regex.Replace(text, "<(system-reminder)[^>]*>.*?</\\1>", "", RegexOptions.Singleline).Trim();
        return Regex.IsMatch(text, "^(<(relay|channel|tick|command-(name|message|args|contents)|local-command-(stdout|stderr|caveat)|bash-(input|stdout|stderr)|task-notification|agent-message|cross-session-message|teammate-message|project_claude_message|coordinator-relay|user-prompt-submit-hook|ide_[a-z_]+|persisted-output|tool_use_error|tools-used-before-summary|side-sessions-event|ci-monitor-event)[ >]|\\[SYSTEM NOTIFICATION|\\[Request interrupted|This session is being continued|Another Claude session|Caveat: The messages below )") ? "" : text;
    }

    /// <summary>A note about a saved chat, made of its own lines: no model writes it, so it costs nothing.</summary>
    public static string Note(string transcript, string title, Choices c, IEnumerable<FileUse> files, string setup)
    {
        var json = new JavaScriptSerializer { MaxJsonLength = int.MaxValue, RecursionLimit = 1000 };
        var turns = new List<Turn>();
        string summary = "";
        using (var f = new FileStream(transcript, FileMode.Open, FileAccess.Read, FileShare.ReadWrite | FileShare.Delete))
        using (var r = new StreamReader(f, Encoding.UTF8))
        {
            string line;
            while ((line = r.ReadLine()) != null)
            {
                bool isAsk = line.Contains("\"type\":\"user\"") && !line.Contains("\"type\":\"tool_result\"");
                bool isAnswer = !isAsk && line.Contains("\"type\":\"assistant\"") && (line.Contains("\"type\":\"text\"") || line.Contains("post_message"));
                if (!isAsk && !isAnswer) continue;
                object row;
                try { row = json.DeserializeObject(Light(line)); } catch (ArgumentException) { continue; }
                if (Reader.Get(row, "isSidechain") is bool && (bool)Reader.Get(row, "isSidechain")) continue;
                object content = Reader.Get(Reader.Get(row, "message"), "content");
                if (Reader.Str(row, "type") == "user")
                {
                    string text = string.Join("\n", Texts(content));
                    if (Reader.Get(row, "isCompactSummary") is bool && (bool)Reader.Get(row, "isCompactSummary")) { summary = text; continue; }
                    if (Reader.Get(row, "isMeta") is bool && (bool)Reader.Get(row, "isMeta") && !text.Contains("<wake ")) continue;
                    string words = Words(text);
                    if (words != "" && (turns.Count == 0 || turns[turns.Count - 1].Asked != words)) turns.Add(new Turn { Asked = words });
                }
                else if (Reader.Str(row, "type") == "assistant" && turns.Count > 0)
                {
                    Turn turn = turns[turns.Count - 1];
                    // In a project thread the person reads what was posted, not the text beside it.
                    foreach (object b in content as object[] ?? new object[0])
                        if (Reader.Str(b, "name").EndsWith("post_message")) { turn.Answer = Reader.Str(Reader.Get(b, "input"), "text"); turn.IsPosted = true; }
                    string said = string.Join("\n", Texts(content)).Trim();
                    if (!turn.IsPosted && said != "") turn.Answer = said;
                }
            }
        }
        int most = c.Detail == "Short" ? 3 : c.Detail == "Long" ? 60 : 10, answer = c.Detail == "Short" ? 500 : c.Detail == "Long" ? 2500 : 1200;
        var s = new StringBuilder();
        s.Append("# Handoff from: " + title + "\n\nWritten " + DateTime.Now.ToString("yyyy-MM-dd HH:mm") + " by the Continue with New overlay button. These are lines from the old chat, not a summary, so long ones are cut.\n");
        if (c.NewExtra.Trim() != "") s.Append("\n## What I want now\n\n" + c.NewExtra.Trim() + "\n");
        s.Append(setup);
        if (turns.Count > 0) s.Append("\n## How it started\n\n**I asked:** " + Clip(turns[0].Asked, 800) + "\n"
            + (turns.Count > most || turns[0].Answer == "" ? "" : "\n**Claude answered:** " + Clip(turns[0].Answer, answer) + "\n"));
        if (c.Detail == "Long" && summary != "") s.Append("\n## Claude's own summary of the earlier part\n\n" + Clip(summary, 12000) + "\n");
        s.Append("\n## The latest part, oldest first\n");
        foreach (Turn turn in turns.Skip(Math.Max(1, turns.Count - most)))
            s.Append("\n**I asked:** " + Clip(turn.Asked, 1500) + "\n" + (turn.Answer == "" ? "" : "\n**Claude answered:** " + Clip(turn.Answer, answer) + "\n"));
        var list = files.Take(c.Detail == "Short" ? 10 : 40).ToList();
        if (list.Count > 0) s.Append("\n## Files it made or changed in the last 24 hours\n\n" + string.Join("\n", list.Select(x => "- " + x.Path + (x.IsMade ? " (new)" : ""))) + "\n");
        if (c.Detail == "Long") s.Append("\n## If something is missing\n\nThe whole old chat is saved at " + transcript + ". It is long, so search it instead of reading it all.\n");
        return s.ToString();
    }

    public static string Continue(string title, bool isSetup, Choices c)
    {
        string act = c.Action == "Just catch up" ? "Then tell me in a few lines where we are and what is left, and wait for me."
            : c.Action == "Keep going" ? "Then check where things stand and carry on with what is left until it is done."
            : "Then check where things stand, do the next step only, and show me the result.";
        return "Continue from my earlier chat \"" + Clip(title, 80).Replace('"', '\'') + "\". First read " + Handoff + (isSetup ? " and set up AGENTS.md and CLAUDE.md as it says. " : ". ") + act;
    }

    /// <summary>Opens a new Code chat with these words ready to send. Windows takes only short links, so the words must be few.</summary>
    public static bool OpenNew(string folder, string words)
    {
        try
        {
            string link = "claude://code/new?q=" + Uri.EscapeDataString(Whole(words)) + (string.IsNullOrEmpty(folder) ? "" : "&folder=" + Uri.EscapeDataString(folder));
            Process.Start(new ProcessStartInfo(link) { UseShellExecute = true });
            return true;
        }
        catch (Exception) { return false; } // The button must be able to say so.
    }
}

/// <summary>Hands a prompt to the usage mod in one chat, which says in its own record that it took it.</summary>
class Courier
{
    static readonly DateTime Epoch = new DateTime(1970, 1, 1, 0, 0, 0, DateTimeKind.Utc);
    readonly string home, file;
    string number;

    public Courier(string home) { this.home = home; file = Path.Combine(home, ".claude", "usage-button", "request.json"); }

    /// <summary>The kind is "own" for the words of the person's own buttons.</summary>
    public void Send(string chat, string text, string kind = "walk")
    {
        number = Guid.NewGuid().ToString();
        Directory.CreateDirectory(Path.GetDirectoryName(file));
        string next = file + ".new";
        File.WriteAllText(next, new JavaScriptSerializer().Serialize(new Dictionary<string, object> {
            { "number", number }, { "chat", chat }, { "kind", kind }, { "at", Math.Round((DateTime.UtcNow - Epoch).TotalMilliseconds) }, { "text", text } }), Ask.Plain);
        Cancel();
        File.Move(next, file);
    }

    public void Cancel() { File.Delete(file); }

    public bool IsTaken() { return Holds(number); }
    /// <summary>Taken by the mod, but then refused by Claude Code.</summary>
    public bool HasFailed() { return Holds("\"failed\":\"" + number) || Holds("\"failed\": \"" + number); }

    bool Holds(string text)
    {
        foreach (FileInfo store in Reader.Stores(home))
            try { if (Reader.ReadText(store.FullName).Contains(text)) return true; }
            catch (IOException) { }
            catch (UnauthorizedAccessException) { }
        return false;
    }
}

/// <summary>What the menus call back.</summary>
class MenuState
{
    public Choices Choices;
    public bool IsOnPast;
    public bool IsOnKeys;
    /// <summary>The button being changed, and how it looks so far.</summary>
    public OwnButton Editing, Draft;
    /// <summary>What was clicked once and needs a second click.</summary>
    public string Asked;
    public string SyncedFolder, SyncWords = "", PcWords = "";
    public Action<string> AddPc = delegate { };
    /// <summary>GitHub has a newer version of these buttons.</summary>
    public bool HasNew;
    public bool IsOnPcs;
    public Action UpdateNow = delegate { }, PartsChanged = delegate { };
    public Sync.Outcome Synced;
    /// <summary>The parts of another project to choose from, before anything is taken from it. For that folder and link only.</summary>
    public List<Sync.Part> Parts;
    public string PartsFolder, PartsUrl;
    public double PartsAt;
    public bool HasChoice(string folder, string url) { return Parts != null && folder != null && folder == PartsFolder && url == PartsUrl; }
    /// <summary>With the folder and link the person chose for.</summary>
    public Action<string, string> Chosen = delegate { };
    public Action<string> PickParts = delegate { };
    public Action Changed = delegate { }, Walk = delegate { }, New = delegate { }, MakeSave = delegate { }, KeysChanged = delegate { };
    public Action<SavePoint> PutBack = delegate { };
    /// <summary>With the folder the menu was drawn for.</summary>
    public Action<bool, string> RunSync = delegate { };
    public Action<OwnButton> Press = delegate { };
}

static partial class Menus
{
    const string Red = "#E05A4F", Blue = "#4C8DF6";

    static UIElement Icon(string data, Brush color, bool isFilled = false)
    {
        return new System.Windows.Shapes.Path
        {
            Data = Geometry.Parse(data), Stroke = color, StrokeThickness = 1.3, Fill = isFilled ? color : null, Width = 14, Height = 14, VerticalAlignment = VerticalAlignment.Center,
            StrokeStartLineCap = PenLineCap.Round, StrokeEndLineCap = PenLineCap.Round, StrokeLineJoin = PenLineJoin.Round
        };
    }
    public static UIElement Road(Brush color) { return Icon("M0,0 M14,14 M4.6,1 L1,13 M9.4,1 L13,13 M7,1.5 L7,3.5 M7,6 L7,8.2 M7,10.6 L7,13", color); }
    public static UIElement Frames(Brush color) { return Icon("M0,0 M14,14 M1,2 H6 V8 H1 Z M8,2 H13 V6 H8 Z M8,8.5 H13 V13 H8 Z M1,10.5 H6 V13 H1 Z", color); }
    public static UIElement Baton(Brush color) { return Icon("M0,0 M14,14 M1,3 H7 M1,7 H5 M1,11 H7 M7,7 H13 M10,4 L13,7 L10,10", color); }

    static UIElement Arrow(bool isOpen, Theme theme)
    {
        return new System.Windows.Shapes.Path { Data = Geometry.Parse(isOpen ? "M0,3.5 L3.5,0 L7,3.5" : "M0,0 L3.5,3.5 L7,0"), Stroke = theme.Dim, StrokeThickness = 1.2, VerticalAlignment = VerticalAlignment.Center };
    }
    static Brush Clear { get { return Draw.Of("#808080", 0.01); } }

    public static UIElement LogisticsPill(int shared, Theme theme, bool isLit, bool isOpen, bool isCompact = false)
    {
        var row = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
        var icon = new Grid();
        icon.Children.Add(Road(theme.Text));
        if (shared > 0) icon.Children.Add(new System.Windows.Shapes.Ellipse { Width = 6, Height = 6, Fill = Draw.Of(Red), HorizontalAlignment = HorizontalAlignment.Right, VerticalAlignment = VerticalAlignment.Top, Margin = new Thickness(0, 2, -4, 0) });
        row.Children.Add(icon);
        var text = Draw.Text(isCompact ? "" : "Logistics", theme.Text, 12);
        text.Margin = new Thickness(7, 0, 6, 0);
        row.Children.Add(text);
        row.Children.Add(Draw.Dots(theme));
        row.Children.Add(Arrow(isOpen, theme));
        return new Border { Height = 26, Padding = new Thickness(9, 0, 8, 0), CornerRadius = new CornerRadius(7), BorderBrush = theme.Line, BorderThickness = new Thickness(1), Background = isLit ? theme.Raised : Clear, Child = row };
    }

    /// <summary>The part of a two-part button that acts at once.</summary>
    public static UIElement MainPart(UIElement icon, string words, Theme theme, bool isLit)
    {
        var row = new StackPanel { Orientation = Orientation.Horizontal, VerticalAlignment = VerticalAlignment.Center };
        row.Children.Add(icon);
        if (words != "")
        {
            var text = Draw.Text(words, theme.Text, 12);
            text.Margin = new Thickness(7, 0, 0, 0);
            row.Children.Add(text);
        }
        return new Border { Height = 26, Padding = new Thickness(9, 0, 7, 0), CornerRadius = new CornerRadius(7, 0, 0, 7), BorderBrush = theme.Line, BorderThickness = new Thickness(1, 1, 0, 1), Background = isLit ? theme.Raised : Clear, Child = row };
    }
    public static UIElement ArrowPart(Theme theme, bool isLit, bool isOpen)
    {
        var row = new StackPanel { Orientation = Orientation.Horizontal };
        row.Children.Add(Draw.Dots(theme));
        row.Children.Add(Arrow(isOpen, theme));
        return new Border { Height = 26, Padding = new Thickness(0, 0, 8, 0), CornerRadius = new CornerRadius(0, 7, 7, 0), BorderBrush = theme.Line, BorderThickness = new Thickness(0, 1, 1, 1), Background = isLit || isOpen ? theme.Raised : Clear, Child = row };
    }

    static Border Frame(UIElement child, double width, Theme theme)
    {
        return new Border
        {
            Width = width, Background = theme.Back, BorderBrush = theme.Line, BorderThickness = new Thickness(1),
            CornerRadius = new CornerRadius(10), Padding = new Thickness(14, 12, 14, 13), Child = child
        };
    }

    static T Gap<T>(T e, double top) where T : FrameworkElement { e.Margin = new Thickness(0, top, 0, 0); return e; }

    static Border Clickable(UIElement child, Theme theme, string tip, Action onClick)
    {
        var b = new Border { Child = child, Padding = new Thickness(7, 3, 7, 3), Margin = new Thickness(-7, 0, -7, 0), CornerRadius = new CornerRadius(6), Background = Brushes.Transparent, Cursor = Cursors.Hand, ToolTip = tip == null ? null : new TextBlock { Text = tip, TextWrapping = TextWrapping.Wrap, MaxWidth = 420 } };
        b.MouseEnter += delegate { b.Background = theme.Raised; };
        b.MouseLeave += delegate { b.Background = Brushes.Transparent; };
        b.MouseLeftButtonUp += delegate { onClick(); };
        return b;
    }

    internal static ScrollViewer Scroll(UIElement child, double most)
    {
        var view = new ScrollViewer { Content = child, MaxHeight = most, VerticalScrollBarVisibility = ScrollBarVisibility.Auto, Padding = new Thickness(7, 0, 7, 0), Margin = new Thickness(-7, 0, -7, 0), Focusable = false };
        view.Resources.Add(typeof(System.Windows.Controls.Primitives.ScrollBar), SlimBar);
        return view;
    }

    /// <summary>A thin gray scroll bar in place of Windows' white one.</summary>
    internal static readonly Style SlimBar = (Style)System.Windows.Markup.XamlReader.Parse(@"<Style xmlns='http://schemas.microsoft.com/winfx/2006/xaml/presentation' xmlns:x='http://schemas.microsoft.com/winfx/2006/xaml' TargetType='ScrollBar'>
<Setter Property='Width' Value='9'/><Setter Property='MinWidth' Value='9'/><Setter Property='Template'><Setter.Value><ControlTemplate TargetType='ScrollBar'><Border Background='Transparent'>
<Track x:Name='PART_Track' IsDirectionReversed='True'><Track.Thumb><Thumb><Thumb.Template><ControlTemplate TargetType='Thumb'><Border Background='#808080' Opacity='0.6' CornerRadius='3' Margin='2,0,1,0'/></ControlTemplate></Thumb.Template></Thumb></Track.Thumb></Track>
</Border></ControlTemplate></Setter.Value></Setter></Style>");

    static void Reveal(string path)
    {
        // Shown in its folder, never opened: a file a chat made may be a program.
        if (File.Exists(path)) try { Process.Start("explorer.exe", "/select,\"" + path + "\""); } catch (System.ComponentModel.Win32Exception) { }
    }

    static UIElement FileRow(FileUse file, Theme theme)
    {
        var row = new DockPanel();
        var when = Draw.Text((file.IsMade ? "made " : "changed ") + Draw.Span(DateTime.UtcNow - file.At) + " ago", theme.Dim, 11);
        when.Margin = new Thickness(10, 0, 0, 0);
        DockPanel.SetDock(when, Dock.Right);
        row.Children.Add(when);
        var dot = new System.Windows.Shapes.Ellipse { Width = 7, Height = 7, Fill = Draw.Of(file.Chats[0].Color), VerticalAlignment = VerticalAlignment.Center };
        DockPanel.SetDock(dot, Dock.Left);
        row.Children.Add(dot);
        var name = Draw.Text(Path.GetFileName(file.Path), theme.Text, 12);
        name.Margin = new Thickness(9, 0, 0, 0);
        name.Inlines.Add(new System.Windows.Documents.Run("  in " + Path.GetFileName(Path.GetDirectoryName(file.Path) ?? "")) { Foreground = theme.Dim, FontSize = 11 });
        row.Children.Add(name);
        return Clickable(row, theme, file.Path + "\n" + string.Join(", ", file.Chats.Select(c => c.Title)) + "\nClick to show it in its folder", delegate { Reveal(file.Path); });
    }

    static UIElement SharedRow(FileUse file, Theme theme)
    {
        var grid = new Grid();
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1, GridUnitType.Star) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(26) });
        grid.ColumnDefinitions.Add(new ColumnDefinition { Width = new GridLength(1.1, GridUnitType.Star) });
        var chats = new StackPanel { VerticalAlignment = VerticalAlignment.Center };
        foreach (Chat c in file.Chats.Take(4)) { var t = Draw.Text(c.Title, Draw.Of(c.Color), 12); t.Height = 18; chats.Children.Add(t); }
        grid.Children.Add(chats);
        int n = Math.Min(4, file.Chats.Count);
        double end = 9 + 18 * (n - 1), mid = 9 * n;
        var lines = new StringBuilder("M10,9 V" + end.ToString(System.Globalization.CultureInfo.InvariantCulture) + " M10," + mid + " H22");
        for (int i = 0; i < n; i++) lines.Append(" M4," + (9 + 18 * i) + " H10");
        var link = new System.Windows.Shapes.Path { Data = Geometry.Parse(lines.ToString()), Stroke = Draw.Of(Red), StrokeThickness = 1.6, VerticalAlignment = VerticalAlignment.Center, Height = 18 * n };
        Grid.SetColumn(link, 1);
        grid.Children.Add(link);
        var name = Draw.Text(Path.GetFileName(file.Path), theme.Text, 12, true);
        var pill = new Border { Child = name, Background = Draw.Of(Red, 0.22), CornerRadius = new CornerRadius(5), Padding = new Thickness(8, 3, 8, 4), HorizontalAlignment = HorizontalAlignment.Left, VerticalAlignment = VerticalAlignment.Center };
        Grid.SetColumn(pill, 2);
        grid.Children.Add(pill);
        return Clickable(grid, theme, file.Path + "\nLast changed " + Draw.Span(DateTime.UtcNow - file.At) + " ago. Click to show it in its folder", delegate { Reveal(file.Path); });
    }

    /// <summary>Some rows, and a line under them that adds more in place, so the list does not jump.</summary>
    static UIElement Growing(List<FileUse> files, int first, int step, double most, double mostGrown, Theme theme, Func<FileUse, Theme, UIElement> draw)
    {
        var list = new StackPanel();
        foreach (FileUse f in files.Take(first)) list.Children.Add(draw(f, theme));
        if (files.Count <= first) return new Border { Child = Scroll(list, most) };
        var view = Scroll(list, most);
        var all = new StackPanel();
        all.Children.Add(view);
        TextBlock words = Draw.Text("Show more (" + (files.Count - first) + ")", Draw.Of(Blue), 12);
        words.HorizontalAlignment = HorizontalAlignment.Center;
        all.Children.Add(Gap(new Border { Child = Clickable(words, theme, null, delegate
        {
            int now = list.Children.Count;
            if (now >= files.Count)
            {
                while (list.Children.Count > first) list.Children.RemoveAt(first);
                view.MaxHeight = most;
            }
            else
            {
                foreach (FileUse f in files.Skip(now).Take(step)) list.Children.Add(draw(f, theme));
                view.MaxHeight = mostGrown;
            }
            now = files.Count - list.Children.Count;
            words.Text = now == 0 ? "Show less" : "Show more (" + now + ")";
        }) }, 3));
        return all;
    }

    public static UIElement Logistics(List<FileUse> files, Theme theme)
    {
        var all = new StackPanel();
        var shared = files.Where(f => f.Chats.Count > 1).ToList();
        all.Children.Add(Draw.Text("Same file, two chats", theme.Text, 12, true));
        if (shared.Count == 0) all.Children.Add(Gap(Draw.Text("No file was changed by more than one chat in the last 24h", theme.Dim, 11), 3));
        else
        {
            all.Children.Add(Gap(new Border { Child = Growing(shared, 4, 8, 260, 300, theme, SharedRow) }, 4));
        }
        all.Children.Add(new Border { Height = 1, Background = theme.Line, Margin = new Thickness(0, 10, 0, 9) });
        all.Children.Add(Draw.Text("All files made or changed, last 24h" + (files.Count == 0 ? "" : " (" + files.Count + ")"), theme.Text, 12, true));
        if (files.Count == 0) all.Children.Add(Gap(Draw.Text("None yet", theme.Dim, 11), 3));
        else
        {
            all.Children.Add(Gap(new Border { Child = Growing(files, 8, 20, 250, 460, theme, FileRow) }, 4));
        }
        var note = Draw.Text("This PC only. Files made by a command can be missing.", theme.Dim, 11);
        all.Children.Add(Gap(note, 8));
        return Frame(all, 420, theme);
    }

    static UIElement Pick(string label, string[] options, string now, Theme theme, Action<string> onPick) { return Pick(label, options, o => o == now, theme, onPick); }

    static UIElement Pick(string label, IEnumerable<string> options, Func<string, bool> isPicked, Theme theme, Action<string> onPick, Func<string, string> tip = null)
    {
        var all = new StackPanel();
        all.Children.Add(Draw.Text(label, theme.Dim, 11));
        var row = new WrapPanel { Margin = new Thickness(0, 4, 0, -6) };
        foreach (string each in options)
        {
            string option = each;
            bool isOn = isPicked(option);
            var chip = new Border
            {
                Child = Draw.Text(option, isOn ? Brushes.White : theme.Text, 12), Background = isOn ? Draw.Of("#2F6BD8") : theme.Raised, CornerRadius = new CornerRadius(12),
                Padding = new Thickness(11, 3, 11, 4), Margin = new Thickness(0, 0, 6, 6), Cursor = Cursors.Hand
            };
            if (tip != null)
            {
                string words = tip(option);
                chip.ToolTip = new ToolTip
                {
                    Content = Draw.Text(char.ToUpperInvariant(words[0]) + words.Substring(1), theme.Text, 12), Background = theme.Back, BorderBrush = theme.Line, Padding = new Thickness(9, 5, 9, 6)
                };
                ToolTipService.SetInitialShowDelay(chip, 200);
                ToolTipService.SetShowDuration(chip, 20000);
            }
            chip.MouseLeftButtonUp += delegate { onPick(option); };
            row.Children.Add(chip);
        }
        all.Children.Add(row);
        return Gap(all, 11);
    }

    /// <summary>The usual numbers, and a box for any other.</summary>
    static UIElement CountPick(Choices c, Theme theme, Action done)
    {
        var all = (StackPanel)Pick("How many ideas", Choices.Counts, c.Count, theme, v => { c.Count = v; done(); });
        var row = (WrapPanel)all.Children[1];
        var chips = row.Children.Cast<Border>().ToList();
        bool isOwn = !Choices.Counts.Contains(c.Count);
        var hint = Draw.Text("Custom", theme.Dim, 12);
        hint.IsHitTestVisible = false;
        hint.HorizontalAlignment = HorizontalAlignment.Center;
        var box = new TextBox
        {
            Text = isOwn ? c.Count : "", MaxLength = 3, Width = 58, TextAlignment = TextAlignment.Center, Background = Brushes.Transparent, BorderThickness = new Thickness(0), Padding = new Thickness(0),
            FontSize = 12, FontFamily = new FontFamily("Segoe UI Variable Text, Segoe UI"), VerticalAlignment = VerticalAlignment.Center, ToolTip = "Your own number, up to " + Choices.MostIdeas
        };
        var both = new Grid();
        both.Children.Add(hint);
        both.Children.Add(box);
        var frame = new Border { Child = both, CornerRadius = new CornerRadius(12), Padding = new Thickness(4, 3, 4, 4), Margin = new Thickness(0, 0, 6, 6), Cursor = Cursors.IBeam };
        frame.MouseLeftButtonUp += delegate { box.Focus(); };
        // Colored in place: drawing the menu again would take the cursor out of the box.
        Action color = delegate
        {
            bool isOn = box.Text != "";
            hint.Visibility = isOn || box.IsKeyboardFocused ? Visibility.Hidden : Visibility.Visible;
            frame.Background = isOn ? Draw.Of("#2F6BD8") : theme.Raised;
            box.Foreground = box.CaretBrush = isOn ? Brushes.White : theme.Text;
            for (int i = 0; i < chips.Count; i++)
            {
                bool isPicked = !isOn && Choices.Counts[i] == c.Count;
                chips[i].Background = isPicked ? Draw.Of("#2F6BD8") : theme.Raised;
                ((TextBlock)chips[i].Child).Foreground = isPicked ? Brushes.White : theme.Text;
            }
        };
        box.PreviewTextInput += (s, e) => { e.Handled = !e.Text.All(x => x >= '0' && x <= '9'); };
        box.TextChanged += delegate
        {
            if (box.Text != "" && !c.SetCount(box.Text)) { box.Text = ""; return; } // Pasted words, or a zero.
            if (box.Text == "" && !Choices.Counts.Contains(c.Count)) c.Count = "50";
            color();
        };
        box.GotKeyboardFocus += delegate { color(); };
        box.LostKeyboardFocus += delegate { if (box.Text != "") box.Text = c.Count; color(); c.Save(); };
        color();
        row.Children.Add(frame);
        return all;
    }

    static UIElement Box(string label, string text, Theme theme, Action<string> onText, Action onLeave)
    {
        var all = new StackPanel();
        all.Children.Add(Draw.Text(label, theme.Dim, 11));
        var box = new TextBox
        {
            Text = text, MaxLength = 1500, AcceptsReturn = true, TextWrapping = TextWrapping.Wrap, Height = 58, VerticalScrollBarVisibility = ScrollBarVisibility.Auto,
            Background = theme.Raised, Foreground = theme.Text, CaretBrush = theme.Text, BorderBrush = theme.Line, BorderThickness = new Thickness(1), Padding = new Thickness(6, 4, 6, 4),
            FontSize = 12, FontFamily = new FontFamily("Segoe UI Variable Text, Segoe UI"), Margin = new Thickness(0, 4, 0, 0)
        };
        box.Resources.Add(typeof(System.Windows.Controls.Primitives.ScrollBar), SlimBar);
        box.TextChanged += delegate { onText(box.Text); };
        box.LostKeyboardFocus += delegate { onLeave(); };
        all.Children.Add(box);
        return Gap(all, 11);
    }

    static UIElement Go(string words, Action onClick)
    {
        var text = Draw.Text(words, Brushes.White, 13, true);
        text.HorizontalAlignment = HorizontalAlignment.Center;
        var b = new Border { Child = text, Background = Draw.Of("#2F6BD8"), CornerRadius = new CornerRadius(8), Padding = new Thickness(0, 7, 0, 8), Cursor = Cursors.Hand };
        b.MouseEnter += delegate { b.Background = Draw.Of("#3B78E7"); };
        b.MouseLeave += delegate { b.Background = Draw.Of("#2F6BD8"); };
        b.MouseLeftButtonUp += delegate { onClick(); };
        return Gap(b, 13);
    }

    static UIElement Tab(string words, bool isOn, Theme theme, Action onClick)
    {
        var text = Draw.Text(words, isOn ? theme.Text : theme.Dim, 12, isOn);
        var b = new Border { Child = text, Padding = new Thickness(0, 0, 0, 5), Margin = new Thickness(0, 0, 18, 0), BorderThickness = new Thickness(0, 0, 0, 2), BorderBrush = isOn ? Draw.Of(Blue) : Brushes.Transparent, Background = Brushes.Transparent, Cursor = Cursors.Hand };
        b.MouseLeftButtonUp += delegate { onClick(); };
        return b;
    }

    static void OpenPage(string page, string folder)
    {
        try
        {
            if (Regex.IsMatch(page, "^https://claude\\.ai/[A-Za-z0-9/_-]+$")) { Process.Start(new ProcessStartInfo(page) { UseShellExecute = true }); return; }
            if (page.StartsWith("\\\\") || page.StartsWith("//") || page.Contains("://")) return;
            Reveal(Path.GetFullPath(Path.Combine(folder ?? "", page.Replace('/', '\\'))));
        }
        catch (ArgumentException) { }
        catch (NotSupportedException) { }
        catch (System.ComponentModel.Win32Exception) { }
    }

    static UIElement PastList(List<Idea> past, string folder, Theme theme)
    {
        if (past.Count == 0) return Gap(Draw.Text("Ideas show here after a walk with \"Remember\" ticked", theme.Dim, 11), 11);
        var list = new StackPanel();
        foreach (var walk in past.GroupBy(i => i.Walk).Reverse())
        {
            string page = walk.First().Page;
            var head = new DockPanel();
            if (page != "")
            {
                var open = Draw.Text(page.StartsWith("http") ? "open gallery" : "show file", Draw.Of(Blue), 11);
                DockPanel.SetDock(open, Dock.Right);
                head.Children.Add(open);
            }
            head.Children.Add(Draw.Text(walk.Key + " (" + walk.Count() + ")", theme.Text, 12, true));
            list.Children.Add(page == "" ? (UIElement)head : Clickable(head, theme, null, delegate { OpenPage(page, folder); }));
            foreach (Idea idea in walk)
            {
                var name = Draw.Text((idea.Number > 0 ? idea.Number + "  " : "") + idea.Name, theme.Dim, 12);
                name.ToolTip = new TextBlock { Text = idea.What, TextWrapping = TextWrapping.Wrap, MaxWidth = 300 };
                name.Margin = new Thickness(0, 1, 0, 2);
                list.Children.Add(name);
            }
            list.Children.Add(new Border { Height = 9 });
        }
        return Gap(new Border { Child = Scroll(list, 330) }, 9);
    }

    public static UIElement Walk(MenuState state, Chat chat, bool canSend, List<Idea> past, Theme theme)
    {
        Choices c = state.Choices;
        var all = new StackPanel();
        var tabs = new StackPanel { Orientation = Orientation.Horizontal };
        tabs.Children.Add(Tab("New walk", !state.IsOnPast, theme, delegate { state.IsOnPast = false; state.Changed(); }));
        tabs.Children.Add(Tab("Past ideas" + (past.Count == 0 ? "" : " (" + past.Count + ")"), state.IsOnPast, theme, delegate { state.IsOnPast = true; state.Changed(); }));
        all.Children.Add(tabs);
        if (state.IsOnPast) { all.Children.Add(PastList(past, chat == null ? null : chat.Folder, theme)); return Frame(all, 360, theme); }

        Action done = delegate { c.Save(); state.Changed(); };
        all.Children.Add(CountPick(c, theme, done));
        all.Children.Add(Pick("Level", Choices.Levels, c.Level, theme, v => { c.Level = v; done(); }));
        all.Children.Add(Gap(Draw.Text(c.Level == "Deep" ? "4 helpers brainstorm. Uses the most of your limit." : c.Level == "Quick" ? "Short ideas, uses the least of your limit." : "Looks at your project first.", theme.Dim, 11), 4));
        all.Children.Add(Pick("Style, pick as many as you like", Choices.Styles.Keys, c.Picked.Contains, theme, v =>
        {
            if (!c.Picked.Remove(v)) c.Picked.Add(v);
            done();
        }, v => Choices.Styles[v]));
        if (c.Picked.Count == 0) all.Children.Add(Gap(Draw.Text("Nothing picked, so Claude surprises you", theme.Dim, 11), 4));
        all.Children.Add(Box("Add to the prompt", c.WalkExtra, theme, v => c.WalkExtra = v, c.Save));
        var remember = new CheckBox { IsChecked = c.IsRemembering, Foreground = theme.Text, Content = Draw.Text("Remember ideas, so they don't come back", theme.Text, 12), VerticalContentAlignment = VerticalAlignment.Center };
        remember.Click += delegate { c.IsRemembering = remember.IsChecked == true; c.Save(); };
        all.Children.Add(Gap(remember, 11));
        all.Children.Add(Go("Start GalleryWalk", state.Walk));
        var where = Draw.Text(chat != null && canSend ? "Sends to: " + chat.Title : "Opens a new chat, then press Enter there", theme.Dim, 11);
        where.HorizontalAlignment = HorizontalAlignment.Center;
        all.Children.Add(Gap(where, 6));
        return Frame(all, 360, theme);
    }

    public static UIElement New(MenuState state, Chat chat, Theme theme)
    {
        Choices c = state.Choices;
        Action done = delegate { c.Save(); state.Changed(); };
        var all = new StackPanel();
        all.Children.Add(Draw.Text(chat == null ? "Open a Code chat first" : "Continue: " + chat.Title, theme.Text, 12, true));
        all.Children.Add(Pick("HANDOFF.md, what we did and what is next", Choices.Sizes, c.Detail, theme, v => { c.Detail = v; done(); }));
        all.Children.Add(Gap(Draw.Text(c.Detail == "Short" ? "Your last 3 requests and the files" : c.Detail == "Long" ? "Your last 60 requests, and where to find the rest" : "Your last 10 requests, the answers and the files", theme.Dim, 11), 4));
        string folder = chat == null || string.IsNullOrEmpty(chat.Folder) ? null : chat.Folder;
        if (folder != null && Ask.Has(folder, "AGENTS.md"))
            all.Children.Add(Gap(Draw.Text("AGENTS.md is already there, and stays as it is" + (Ask.Has(folder, "CLAUDE.md") ? "" : ". Adds CLAUDE.md"), theme.Dim, 11), 11));
        else
        {
            all.Children.Add(Pick("AGENTS.md, what the project is", Choices.Sizes, c.Agents, theme, v => { c.Agents = v; done(); }));
            all.Children.Add(Gap(Draw.Text(c.Agents == "Short" ? "The basics and main folders. Best for your limit" : c.Agents == "Long" ? "Every folder and file that matters. Uses the most" : "Also what each main folder is for", theme.Dim, 11), 4));
        }
        all.Children.Add(Pick("How much Claude should do", Choices.Actions, c.Action, theme, v => { c.Action = v; done(); }));
        all.Children.Add(Gap(Draw.Text(c.Action == "Just catch up" ? "Tells you where things are, then waits" : c.Action == "Keep going" ? "Works through everything that is left" : "Does one step, then shows you", theme.Dim, 11), 4));
        all.Children.Add(Box("What to focus on", c.NewExtra, theme, v => c.NewExtra = v, c.Save));
        all.Children.Add(Go("Continue with New", state.New));
        var how = Draw.Text("OK the folder in Claude, then press Enter", theme.Dim, 11);
        how.HorizontalAlignment = HorizontalAlignment.Center;
        all.Children.Add(Gap(how, 6));
        return Frame(all, 360, theme);
    }
}
