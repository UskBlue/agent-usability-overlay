using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Text;

static class H
{
    static int bad;
    static void Is(bool ok, string n) { Console.WriteLine((ok ? "ok   " : "FAIL ") + n); if (!ok) bad++; }
    static string Try(Action a) { try { a(); return ""; } catch (Exception e) { return e.GetType().Name; } }
    static string Q(string s) { return new System.Web.Script.Serialization.JavaScriptSerializer().Serialize(s); }
    static string U(string s) { return "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":" + Q(s) + "}}"; }
    static string A(string s) { return "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"text\",\"text\":" + Q(s) + "}]}}"; }
    [STAThread]
    static int Main(string[] a)
    {
        string dir = a[0];
        if (Directory.Exists(dir)) Directory.Delete(dir, true);
        Directory.CreateDirectory(dir);
        string cf = Path.Combine(dir, "c.json"), tr = Path.Combine(dir, "t.jsonl");
        string half = "x" + '\ud83d';
        var c = new Choices(cf);
        c.Own.Add(new OwnButton { Name = "Mine", Icon = "", Text = "do it" }); c.Save();
        c.WalkExtra = half;
        string err = Try(c.Save);
        Is(err == "" && new Choices(cf).Own.Count == 1, "half an emoji in a text box keeps the saved choices [" + err + "], own buttons left " + new Choices(cf).Own.Count);
        c.WalkExtra = "";
        // Titles cut in the middle of an emoji.
        string title = new string('a', 79) + "\U0001F600 end";
        string words = Ask.Continue(title, true, c);
        err = Try(() => Uri.EscapeDataString(words));
        Is(err == "", "title cut inside an emoji goes in the link [" + err + "]");
        var n = Try(() => { });
        File.WriteAllLines(tr, new[] { U(new string('b', 799) + "\U0001F600 more"), A("built it, port 8080") });
        string proj = Path.Combine(dir, "proj"); Directory.CreateDirectory(proj);
        File.WriteAllText(Path.Combine(proj, "HANDOFF.md"), "older");
        string note = Ask.Note(tr, "T", c, new FileUse[0], "");
        err = Try(() => Ask.Save(proj, note));
        Is(err == "" && File.ReadAllText(Path.Combine(proj, "HANDOFF.md")).Length > 100, "request cut inside an emoji is written [" + err + "], HANDOFF.md has " + new FileInfo(Path.Combine(proj, "HANDOFF.md")).Length + " bytes");
        foreach (string size in Choices.Sizes) { c.Detail = size; Is(Ask.Note(tr, "T", c, new FileUse[0], "").Contains("port 8080"), size + ": a chat with one request keeps its answer"); }
        c.Detail = "Medium";
        // Broken and odd lines.
        var lines = new List<string> { "", "{", "null", "[]", "{\"type\":\"user\",\"message\":null}", "{\"type\":\"user\",\"message\":{\"content\":[null,5,{\"type\":\"text\"}]}}", "{\"type\":\"user\",\"n\":1e999,\"message\":{\"content\":\"x\"}}",
            U("first"), A("one"), "{\"type\":\"user\",\"message\":{\"content\":[{\"type\":\"tool_result\",\"content\":\"SECRET=abc\"}]},\"toolUseResult\":{\"stdout\":\"SECRET=abc\"}}",
            "{\"type\":\"assistant\",\"message\":{\"content\":[{\"type\":\"tool_use\",\"name\":\"Bash\",\"input\":{\"command\":\"SECRET=abc\"}}]}}",
            U("<project_claude_message session=\"s\" thread_id=\"t\">from another Claude</project_claude_message>"), U("<ide_opened_file>a.cs</ide_opened_file>"), U("<local-command-stdout>out</local-command-stdout>"),
            U("<relay from=\"x\">relayed</relay>"), U("<div class=\"a\">why is this red?</div>"), A("two"), U("cut of"), "{\"type\":\"user\",\"message\":{\"content\":\"half" };
        File.WriteAllLines(tr, lines);
        note = "";
        err = Try(() => note = Ask.Note(tr, "T", c, new FileUse[0], ""));
        Is(err == "" && note.Contains("first") && note.Contains("cut of"), "broken lines are passed over [" + err + "]");
        Is(!note.Contains("SECRET"), "no tool input or output");
        Is(!note.Contains("another Claude") && !note.Contains("a.cs") && !note.Contains("relayed") && !note.Contains("**I asked:** out"), "app text is not put down as the person's");
        Is(note.Contains("why is this red?"), "a request that begins with HTML stays");
        // Large.
        using (var w = new StreamWriter(tr)) { for (int i = 0; i < 300; i++) { w.WriteLine(U("ask " + i)); w.WriteLine(A(new string('z', 200000))); } }
        c.Detail = "Long";
        var clock = System.Diagnostics.Stopwatch.StartNew();
        note = Ask.Note(tr, "T", c, new FileUse[0], "");
        Is(note.Length < 200000, "60 MB chat: " + note.Length + " characters, " + clock.ElapsedMilliseconds + " ms");
        Is(Try(() => Ask.Note(Path.Combine(dir, "gone.jsonl"), "T", c, new FileUse[0], "")) == "FileNotFoundException" , "chat file gone: an error StartNew catches");
        // Read-only and gone.
        File.WriteAllText(Path.Combine(proj, "HANDOFF.md"), "mine"); File.SetAttributes(Path.Combine(proj, "HANDOFF.md"), FileAttributes.ReadOnly);
        Is(Try(() => Ask.Save(proj, "n")) == "UnauthorizedAccessException" && File.ReadAllText(Path.Combine(proj, "HANDOFF.md")) == "mine", "read-only HANDOFF.md is left");
        File.SetAttributes(Path.Combine(proj, "HANDOFF.md"), FileAttributes.Normal);
        foreach (string f in Directory.GetFiles(Path.Combine(proj, "continue-notes"))) File.SetAttributes(f, FileAttributes.Normal);
        Is(Try(() => Ask.Save(Path.Combine(dir, "gone"), "n")) == "DirectoryNotFoundException" && !Directory.Exists(Path.Combine(dir, "gone")), "a folder that is gone is not made");
        // Ideas.
        Directory.CreateDirectory(Path.Combine(proj, "gallery-walk"));
        File.WriteAllLines(Path.Combine(proj, "gallery-walk", "ideas.jsonl"), new[] { "", "{", "null", "5", "[1]", "{\"name\":5}", "{\"name\":\"a\",\"n\":\"7\"}", "{\"name\":\"b\",\"n\":1e40}", "{\"name\":\"c\",\"n\":1e999}", "{\"name\":\"d\",\"n\":3,\"page\":null}", "{\"name\":\"e\"", "{\"name\":\"" + new string('q', 3000000) + "\"}", "{\"walk\":\"w\",\"name\":\"last\",\"n\":4}" });
        List<Idea> past = null;
        err = Try(() => past = Ask.Past(proj));
        Is(err == "" && past.Count == 4 && past.Last().Name == "last", "broken ideas are passed over [" + err + "] " + (past == null ? "" : string.Join(",", past.Select(i => i.Name + i.Number))));
        Is(Try(() => Ask.Past("C:\\a|b")) == "" && Try(() => Ask.Past(null)) == "" && Try(() => Ask.Past(Path.Combine(dir, "gone"))) == "", "odd folders give no ideas [" + Try(() => Ask.Past("C:\\a|b")) + "]");
        // Courier.
        string home = Path.Combine(dir, "home"), store = Path.Combine(home, ".claude", "plugins", "store"), req = Path.Combine(home, ".claude", "usage-button", "request.json");
        Directory.CreateDirectory(store);
        var k = new Courier(home);
        string odd = "say \"hi\" 100% \\n\r\nnew \U0001F600 <b>&amp; \u2028";
        k.Send("chat", odd, "own");
        var row = new System.Web.Script.Serialization.JavaScriptSerializer().DeserializeObject(File.ReadAllText(req));
        Is(Reader.Str(row, "text") == odd && Reader.Str(row, "chat") == "chat", "quotes, percent, lines and emoji arrive as typed");
        string sent = Reader.Str(row, "number");
        File.WriteAllText(Path.Combine(store, "activity-dropdown_a.json"), "{}");
        File.WriteAllText(Path.Combine(store, "usage-button-feed_b.json"), "{\"taken\":\"" + sent + "\"}");
        using (new FileStream(Path.Combine(store, "activity-dropdown_a.json"), FileMode.Open, FileAccess.ReadWrite, FileShare.None))
            Is(k.IsTaken(), "taken is seen though another store is locked");
        using (new FileStream(Path.Combine(store, "usage-button-feed_b.json"), FileMode.Open, FileAccess.Write, FileShare.ReadWrite))
            Is(k.IsTaken(), "taken is seen while the store is written");
        var acl = new FileInfo(Path.Combine(store, "activity-dropdown_a.json"));
        var sec = acl.GetAccessControl(); var rule = new System.Security.AccessControl.FileSystemAccessRule(System.Security.Principal.WindowsIdentity.GetCurrent().User, System.Security.AccessControl.FileSystemRights.ReadData, System.Security.AccessControl.AccessControlType.Deny);
        sec.AddAccessRule(rule); acl.SetAccessControl(sec);
        bool isSeen = false;
        err = Try(() => isSeen = k.IsTaken());
        Is(err == "" && isSeen, "a store that may not be read is passed over [" + err + "]");
        sec.RemoveAccessRule(rule); acl.SetAccessControl(sec);
        // Longest link.
        c.Action = "Just catch up"; int most = 0;
        foreach (string x in Choices.Actions) { c.Action = x; most = Math.Max(most, ("claude://code/new?q=" + Uri.EscapeDataString(Ask.Continue(new string('\u4e00', 200), true, c)) + "&folder=" + Uri.EscapeDataString("C:\\Users\\someone\\Documents\\" + new string('\u4e00', 30))).Length); }
        Console.WriteLine("     longest link, Chinese title and folder: " + most);
        Console.WriteLine(bad == 0 ? "all ok" : bad + " failed");
        return bad;
    }
}
