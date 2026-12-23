using System; using System.Collections.Generic; using System.Linq;
static class ET
{
    static int bad; static void Is(bool ok, string n) { Console.WriteLine((ok ? "ok   " : "FAIL ") + n); if (!ok) bad++; }
    static string At(Look l, int w) { return string.Join(",", l.TakenAt(w).Select(s => s.L + "-" + s.R)); }
    static int Main()
    {
        var l = new Look { Wide = 1000, Taken = new List<Span> { new Span(60, 120), new Span(800, 840) } };
        Is(At(l, 1000) == "60-120,800-840", "same width: as they were"); Is(At(l, 700) == "60-120,500-540", "smaller: right ones go along, left ones stay"); Is(At(l, 1900) == "60-120,1700-1740", "larger");
        Is(At(new Look(), 900) == "" && At(new Look { Taken = l.Taken }, 900) == "60-120,800-840", "width not known: nothing moves");
        Is(new Look { Wide = 5 }.Key != new Look { Wide = 6 }.Key, "another width is told, also with the same icons");
        return bad;
    }
}
