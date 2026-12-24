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
        // Chat and Code end at 279, the sidebar's line is the pixel at 287, and Sync is 91 wide with 9 pixels above it.
        Func<int, int, int?> sync = (line, top) => Span.FitSync(new[] { new Span(211, 245), new Span(245, 279) }.Concat(line == 0 ? new Span[0] : new[] { new Span(line, line + 1) }), 286, 1900, 91, top);
        Is(sync(287, 9) == 297, "Sync: as much room beside the sidebar's line as above it: " + sync(287, 9));
        Is(sync(0, 9) == 288 && sync(60, 9) == 288, "no sidebar, or a narrow one: as much room beside Code as above Sync");
        Is(sync(600, 9) == 288, "a wide sidebar: stays beside Code"); Is(sync(340, 9) == 350, "a sidebar that ends behind Sync: Sync goes past its line");
        return bad;
    }
}
