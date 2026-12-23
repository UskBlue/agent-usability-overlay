using System;

static class CT
{
    static int bad;
    static void Is(bool ok, string n) { Console.WriteLine((ok ? "ok   " : "FAIL ") + n); if (!ok) bad++; }
    static string Text(int version) { return "static class Update\n{\n    public const int Version = " + version + ";\n}\n"; }

    static int Main()
    {
        Is(Update.IsNewer(() => Text(Update.Version + 1)), "higher: newer");
        Is(!Update.IsNewer(() => Text(Update.Version)), "same: not newer");
        Is(!Update.IsNewer(() => Text(Update.Version - 1)), "lower: not newer");
        Is(!Update.IsNewer(() => "static class Update { }") && !Update.IsNewer(() => "") && !Update.IsNewer(() => null), "missing number: not newer");
        Is(!Update.IsNewer(() => "const int Version = 99999999999999;") && !Update.IsNewer(() => "const int Version = -5;"), "odd number: not newer");
        Is(!Update.IsNewer(() => { throw new Trouble("offline"); }) && !Update.IsNewer(() => { throw new InvalidOperationException(); }) && !Update.IsNewer(null), "exception: not newer");
        Is(!Update.IsNewer(() => Text(Update.Version + 1) + new string('x', 5000000)), "huge text: not newer");

        string got = null, trouble = null, other = null;
        try { got = Update.ReadPublished(); }
        catch (Trouble t) { trouble = t.Message + (t.InnerException == null ? "" : " / " + t.InnerException.Message); }
        catch (Exception e) { other = e.ToString(); }
        Console.WriteLine("     real call: " + (got != null ? got.Length + " characters" : trouble ?? other));
        Is(other == null, "real GitHub: text or a Trouble, nothing else");
        Is(!Update.IsNewer(Update.ReadPublished), "real GitHub: nothing newer there");
        Console.WriteLine(bad == 0 ? "all ok" : bad + " failed");
        return bad;
    }
}
