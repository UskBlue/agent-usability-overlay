using System;
using System.IO;
using System.Linq;

static class T
{
    static int bad;
    static void Is(bool ok, string n) { Console.WriteLine((ok ? "ok   " : "FAIL ") + n); if (!ok) bad++; }

    static int Main(string[] a)
    {
        string dir = a[0];
        var c = new Choices(Path.Combine(dir, "none.json"));
        Is(c.Count == "50" && c.IsRemembering, "defaults");
        string p = Path.Combine(dir, "c.json");
        var d = new Choices(p) { Count = "75", WalkExtra = "x\"y", IsRemembering = false };
        d.Save();
        var e = new Choices(p);
        Is(e.Count == "75" && e.WalkExtra == "x\"y" && !e.IsRemembering, "choices kept");
        var hides = new Choices(p); hides.Hidden.Add("Logistics"); hides.Save();
        Is(new Choices(p).Hidden.SequenceEqual(new[] { "Logistics" }) && !new Choices(p).Shows("Logistics") && new Choices(p).Shows("Sync"), "hidden overlay buttons kept");
        File.WriteAllText(p, "{\"hidden\":[\"nonsense\",5,\"Usage\"]}"); Is(new Choices(p).Hidden.SequenceEqual(new[] { "Usage" }) && d.Hidden.Count == 0, "all shown at first, and unknown ones skipped");
        c.Count = "75"; c.Level = "Deep"; c.WalkExtra = "only \"tiny\" ones"; c.IsRemembering = false;
        string walk = Ask.Walk(c);
        Is(walk.StartsWith("GalleryWalk: ") && walk.Contains("at least 75") && walk.Contains("4 helper") && walk.Contains("tiny") && !walk.Contains("ideas.jsonl"), "walk words, not remembering");
        Is(Choices.Styles.Count >= 8 && walk.Contains("- Visual: ") && walk.Contains("- Function: ") && !walk.Contains("- Motion: "), "styles in the prompt, " + Choices.Styles.Count + " to pick from");
        var one = new Choices(p); one.Picked = new System.Collections.Generic.List<string> { "Optimization" }; one.Save();
        Is(new Choices(p).Picked.SequenceEqual(new[] { "Optimization" }) && Ask.Walk(new Choices(p)).Contains("every idea is about this:\n  - Optimization: "), "one style, kept");
        File.WriteAllText(p, "{\"style\":\"Fun\"}");
        Is(new Choices(p).Picked.Count == 2, "older style choice still opens");
        var own = new Choices(p);
        Is(own.SetCount("33") && own.Count == "33" && own.SetCount("999") && own.Count == "200" && !own.SetCount("0") && !own.SetCount("-5") && !own.SetCount("ab") && !own.SetCount("") && own.Count == "200", "own number, up to 200");
        own.SetCount("33"); own.Save();
        Is(new Choices(p).Count == "33" && Ask.Walk(new Choices(p)).Contains("at least 33 unique"), "own number kept and sent");
        c.Picked = Choices.Styles.Keys.ToList();
        c.IsRemembering = true; c.WalkExtra = new string('x', 1500);
        Is(Ask.Walk(c).Contains("ideas.jsonl") && Ask.Walk(c).Length < 6000, "walk remembers, longest " + Ask.Walk(c).Length);
        Is(Ask.Words("<wake a=\"1\"><message trigger=\"true\" from=\"human\" id=\"1\">it&#34;s <b> ok</message></wake>") == "it\"s <b> ok", "words out of a thread message");
        Is(Ask.Words("<date-picker> does not open, fix it") != "" && Ask.Words("Caveat: it is slow") != "" && Ask.Words("make a <wake up> page") != "" && Ask.Words("<command-name>/clear</command-name>") == "", "own words that look like the app's stay");
        Is(Ask.Whole("a\uD83D b\uD83D\uDE00\uDE00") == "a b\uD83D\uDE00", "half an emoji goes, a whole one stays");
        Is(Ask.Words("<task-notification> x</task-notification>") == "" && Ask.Words("fix it<system-reminder>no</system-reminder>") == "fix it" && Ask.Words("<3 this") == "<3 this", "app text left out");
        foreach (string detail in Choices.Sizes)
        {
            c.Detail = detail;
            var w = System.Diagnostics.Stopwatch.StartNew();
            string n = Ask.Note(a[1], "Test", c, new FileUse[0], "");
            int asks = System.Text.RegularExpressions.Regex.Matches(n, "\\*\\*I asked:").Count;
            Is(asks >= (detail == "Short" ? 3 : 10) && !n.Contains("<wake") && n.Length < 200000, detail + ": " + asks + " requests, " + n.Length + " characters, " + w.ElapsedMilliseconds + " ms");
            File.WriteAllText(Path.Combine(dir, "note-" + detail + ".md"), n);
        }
        string proj = Path.Combine(dir, "proj"), agents = Path.Combine(proj, "AGENTS.md"), claude = Path.Combine(proj, "CLAUDE.md"), hand = Path.Combine(proj, "HANDOFF.md");
        if (Directory.Exists(proj)) Directory.Delete(proj, true);
        Directory.CreateDirectory(proj);
        string none = Ask.Setup(proj, "Medium");
        Is(none.Contains("Make AGENTS.md") && none.Contains("structure") && none.Contains("Make CLAUDE.md") && none.Contains("`@AGENTS.md`"), "no files: both explained");
        var sizes = Choices.Sizes.Select(z => Ask.Setup(proj, z)).ToList();
        Is(sizes[0].Contains("under 40") && sizes[1].Contains("under 100") && sizes[2].Contains("under 200") && sizes.All(z => z.Contains("`@AGENTS.md`") && z.Contains("easy to break")), "AGENTS.md in three sizes");
        var kept = new Choices(p) { Agents = "Long", Detail = "Short" };
        kept.Save();
        Is(new Choices(p).Agents == "Long" && new Choices(p).Detail == "Short", "sizes kept, each by itself");
        File.WriteAllText(p, "{\"detail\":\"Full\"}");
        Is(new Choices(p).Detail == "Medium" && new Choices(p).Agents == "Short", "older choices still open");
        string full = Ask.Note(a[1], "Test", c, new FileUse[0], none);
        Is(full.IndexOf("Do this first") > 0 && full.IndexOf("Do this first") < full.IndexOf("How it started"), "setup comes first in the handoff");
        File.WriteAllText(claude, "mine");
        Is(Ask.Setup(proj, "Medium").Contains("Make AGENTS.md") && Ask.Setup(proj, "Medium").Contains("CLAUDE.md is already there"), "only CLAUDE.md");
        File.Delete(claude); File.WriteAllText(agents, "mine");
        Is(Ask.Setup(proj, "Medium").Contains("AGENTS.md is already there") && Ask.Setup(proj, "Medium").Contains("Make CLAUDE.md"), "only AGENTS.md");
        File.WriteAllText(claude, "@AGENTS.md");
        Is(Ask.Setup(proj, "Medium") == "", "both files: nothing said");
        Is(Ask.Continue("T", true, c).Contains("set up AGENTS.md") && !Ask.Continue("T", false, c).Contains("AGENTS"), "prompt says it only when needed");
        File.WriteAllText(hand, "older");
        Ask.Save(proj, "newer");
        Is(File.ReadAllText(hand) == "newer" && Directory.GetFiles(Path.Combine(proj, Ask.Notes)).Select(File.ReadAllText).SequenceEqual(new[] { "older" }), "older handoff kept");
        string link = "claude://code/new?q=" + Uri.EscapeDataString(Ask.Continue(new string('\u00e5', 200), true, c)) + "&folder=" + Uri.EscapeDataString("C:\\Users\\someone\\Documents\\A project folder");
        Is(link.Length < 2000, "longest link " + link.Length);
        string home = Path.Combine(dir, "home"), store = Path.Combine(home, ".claude", "plugins", "store"), req = Path.Combine(home, ".claude", "usage-button", "request.json");
        Directory.CreateDirectory(store);
        var k = new Courier(home);
        k.Send("chat", "GalleryWalk: hi");
        Is(!k.IsTaken(), "not taken yet");
        File.WriteAllText(Path.Combine(store, "usage-button-feed_test-1.json"), File.ReadAllText(req));
        Is(k.IsTaken(), "taken");
        k.Send("chat", "GalleryWalk: again");
        k.Cancel();
        Is(!File.Exists(req), "cancelled");
        var past = Ask.Past(a[2]);
        Is(past.Count == 87 && past.Last().Number == 87, "past ideas " + past.Count);
        return bad;
    }
}
