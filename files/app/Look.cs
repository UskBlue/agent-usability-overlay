// Looks at the top strip of the Claude window through Windows' accessibility feature, the one
// screen readers use: where the app's own icons are, and which chat is on screen. It reads the
// names of panes and the places of icons there, not the messages, and keeps nothing.
using System;
using System.Collections.Generic;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading;

/// <summary>A piece of the title bar, in pixels from the window's left edge.</summary>
struct Span
{
    public int L, R;
    public Span(int l, int r) { L = l; R = r; }

    /// <summary>The place for Sync, whose left end is at the least "from": as far from the app's Code button, and from the sidebar's line, as it is from the top of the window.</summary>
    public static int? FitSync(IEnumerable<Span> taken, int from, int to, int width, int top) { return Fit(taken, from, to, width, from, top); }

    /// <summary>The place for something this wide that is nearest to where it wants to be and covers nothing; null if there is none.</summary>
    public static int? Fit(IEnumerable<Span> taken, int from, int to, int width, int want, int gap)
    {
        var all = taken.ToList();
        var places = new List<int> { Math.Max(from, Math.Min(want, to - width)), from, to - width };
        foreach (Span s in all) { places.Add(s.L - gap - width); places.Add(s.R + gap); }
        var free = places.Where(x => x >= from && x + width <= to && all.All(s => x + width + gap <= s.L || x >= s.R + gap)).ToList();
        return free.Count == 0 ? (int?)null : free.OrderBy(x => Math.Abs(x - want)).First();
    }
}

// Windows' own way to read a screen (UIAutomationClient.h), as far as it is used here. The one in .NET leaves some KB
// behind in Windows at every question, which nothing gives back: 25 MB in a night. The order is that of Windows; the
// ones that are not used only hold their place.
[ComImport, Guid("ff48dba4-60ef-4201-aa87-54103eef594e")] class ScreenReader { }
[ComImport, Guid("30cbe57d-d9d0-452a-ab13-7ac5ac4825ee"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IScreenReader
{
    void _1(); void _2(); void _3();
    IElement ElementFromHandle(IntPtr h);
    void _5(); void _6(); void _7(); void _8(); void _9(); void _10(); void _11(); void _12(); void _13(); void _14(); void _15(); void _16(); void _17();
    IAsk CreateCacheRequest();
    [return: MarshalAs(UnmanagedType.IUnknown)] object CreateTrueCondition();
}
[ComImport, Guid("b32a92b5-bc25-4078-9c08-d7ee95c48e03"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IAsk { void AddProperty(int id); }
[ComImport, Guid("14314595-b4bc-4055-95f2-58f2e42c9855"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IElements { int Length(); IElement GetElement(int i); }
[ComImport, Guid("d22108aa-8ac5-49a5-837b-37bbb3d7591e"), InterfaceType(ComInterfaceType.InterfaceIsIUnknown)]
interface IElement
{
    void _1(); void _2(); void _3(); void _4(); void _5();
    IElements FindAllBuildCache(int scope, [MarshalAs(UnmanagedType.IUnknown)] object condition, IAsk ask);
    void _7();
    object GetCurrentPropertyValue(int id);
    void _9();
    object GetCachedPropertyValue(int id);
}

/// <summary>One thing on the screen, as it was when asked for.</summary>
class Piece
{
    const int BoundingRectangle = 30001, Kind = 30003, NameId = 30005, Value = 30045, VerticallyScrollable = 30058, Children = 2;
    public const int Button = 50000, CheckBox = 50002, ComboBox = 50003, Edit = 50004, Hyperlink = 50005, Image = 50006, MenuItem = 50011, RadioButton = 50013,
        TabItem = 50019, Text = 50020, ToolBar = 50021, Group = 50026, Document = 50030, SplitButton = 50031;

    /// <summary>What Windows answers about something that is no longer there.</summary>
    public const int IsGone = unchecked((int)0x80040201);

    // Made by the thread that looks, the only one that uses them.
    static IScreenReader reader;
    static IAsk all, places;
    static object any;

    IElement of;
    public System.Windows.Rect Place = System.Windows.Rect.Empty;
    public int Type;
    public string Name = "";
    public bool IsScrolling;

    static void Start()
    {
        if (reader != null) return;
        var first = (IScreenReader)new ScreenReader();
        any = first.CreateTrueCondition();
        places = first.CreateCacheRequest();
        all = first.CreateCacheRequest();
        foreach (int id in new[] { BoundingRectangle, Kind }) { places.AddProperty(id); all.AddProperty(id); }
        foreach (int id in new[] { NameId, VerticallyScrollable }) all.AddProperty(id);
        reader = first;
    }

    public static Piece Of(IntPtr window)
    {
        Start();
        var piece = new Piece { of = reader.ElementFromHandle(window) };
        piece.Name = piece.of.GetCurrentPropertyValue(NameId) as string ?? "";
        return piece;
    }

    /// <summary>What is directly in it. With only places, their names and whether they scroll are left out. Each is to be let go of.</summary>
    public List<Piece> Kids(bool isOnlyPlaces)
    {
        var kids = new List<Piece>();
        IElements found = of.FindAllBuildCache(Children, any, isOnlyPlaces ? places : all);
        if (found == null) return kids;
        try
        {
            for (int i = 0, n = found.Length(); i < n; i++)
            {
                var kid = new Piece { of = found.GetElement(i) };
                kids.Add(kid);
                var r = kid.of.GetCachedPropertyValue(BoundingRectangle) as double[];
                if (r != null && r.Length == 4 && r[2] >= 0 && r[3] >= 0) kid.Place = new System.Windows.Rect(r[0], r[1], r[2], r[3]);
                object kind = kid.of.GetCachedPropertyValue(Kind);
                kid.Type = kind is int ? (int)kind : 0;
                if (isOnlyPlaces) continue;
                kid.Name = kid.of.GetCachedPropertyValue(NameId) as string ?? "";
                kid.IsScrolling = true.Equals(kid.of.GetCachedPropertyValue(VerticallyScrollable));
            }
        }
        catch (Exception) { foreach (Piece kid in kids) kid.LetGo(); throw; }
        finally { Marshal.ReleaseComObject(found); }
        return kids;
    }

    public string Address() { return of.GetCurrentPropertyValue(Value) as string ?? ""; }

    /// <summary>Gives its memory back to Windows, and Claude's, at once.</summary>
    public void LetGo() { if (of != null) Marshal.ReleaseComObject(of); of = null; }
}

class Look
{
    /// <summary>False while the app does not tell what is on screen.</summary>
    public bool IsRead;
    public List<Span> Taken = new List<Span>();
    /// <summary>The line at the right edge of the app's sidebar, which runs up through the title bar; null while there is no sidebar.</summary>
    public Span? Line;
    /// <summary>How wide the window was then.</summary>
    public int Wide;
    /// <summary>What the window and its panes are called, the window first.</summary>
    public List<string> Names = new List<string>();
    public string Key { get { return IsRead + "|" + Wide + "|" + string.Join(",", Taken.Select(s => s.L + "-" + s.R)) + "|" + string.Join("|", Names); } }

    /// <summary>Where the icons are once the window has another width: those in the right half go along with its right edge.</summary>
    public List<Span> TakenAt(int wide)
    {
        return Taken.Select(s => Wide == 0 || s.L + s.R < Wide ? s : new Span(s.L + wide - Wide, s.R + wide - Wide)).ToList();
    }

    /// <summary>What holds the title bar's icons, and how these lay in it: enough to tell cheaply that nothing changed.</summary>
    struct Holder { public Piece Of; public string Key; }
    readonly List<Holder> holders = new List<Holder>();

    const double BarHeight = 44, NamesHeight = 90, Caption = 3 * 46;
    static readonly int[] Solid =
    {
        Piece.Button, Piece.SplitButton, Piece.Hyperlink, Piece.Edit, Piece.ComboBox, Piece.TabItem,
        Piece.CheckBox, Piece.RadioButton, Piece.MenuItem, Piece.Text, Piece.Image
    };

    static string Clean(string name)
    {
        name = string.Join(" ", (name ?? "").Split((char[])null, StringSplitOptions.RemoveEmptyEntries));
        foreach (string tail in new[] { " \u2014 Claude", " - Claude Code", " - Claude", " controls" })
            if (name.EndsWith(tail, StringComparison.Ordinal)) return name.Substring(0, name.Length - tail.Length);
        return name;
    }

    void Name(string name) { name = Clean(name); if (name != "" && !Names.Contains(name)) Names.Add(name); }

    public static Look At(IntPtr claude, Win.Rect frame, double scale)
    {
        var look = new Look { Wide = frame.R - frame.L };
        Piece window = Piece.Of(claude);
        look.Name(window.Name);
        int left = 400; // Never a long walk, whatever the app shows.
        try { look.Walk(window, frame, scale, false, ref left); }
        catch (Exception) { look.LetGo(); throw; }
        finally { if (!look.holders.Any(h => h.Of == window)) window.LetGo(); }
        look.Taken = look.Taken.OrderBy(s => s.L).ThenBy(s => s.R).ToList();
        return look;
    }

    /// <summary>Whether the icons still lie as they did. False if that can't be told: only a whole look does then.</summary>
    public bool IsStill(Win.Rect frame, double scale)
    {
        if (holders.Count == 0 || Taken.Count == 0) return false;
        try
        {
            foreach (Holder h in holders)
            {
                List<Piece> kids = h.Of.Kids(true);
                string key = Lay(kids, frame, scale);
                foreach (Piece kid in kids) kid.LetGo();
                if (key != h.Key) return false;
            }
            return true;
        }
        catch (Exception) { return false; } // Gone, or Claude is busy.
    }

    /// <summary>For when another look took its place. It can't be asked whether the icons are still there after this.</summary>
    public void LetGo() { foreach (Holder h in holders) h.Of.LetGo(); holders.Clear(); }

    /// <summary>Whether something lies in the title bar like an icon or a few of them, and not under Windows' own buttons.</summary>
    static bool IsInBar(System.Windows.Rect r, Win.Rect frame, double scale)
    {
        return IsSized(r) && (r.Top + r.Bottom) / 2 < frame.T + BarHeight * scale && r.Height <= (BarHeight + 4) * scale && r.Width < (frame.R - frame.L) / 2.0
            && r.Left < frame.R - (Caption + 2) * scale && r.Right > frame.L;
    }

    static bool IsSized(System.Windows.Rect r) { return !r.IsEmpty && r.Width > 3 && r.Height > 3; }

    /// <summary>How everything in a holder lies that reaches into the title bar.</summary>
    static string Lay(List<Piece> kids, Win.Rect frame, double scale)
    {
        var key = new System.Text.StringBuilder();
        int unsized = 0;
        foreach (Piece kid in kids)
        {
            var r = kid.Place;
            if (!IsSized(r)) { unsized++; continue; }
            if (r.Top < frame.T + BarHeight * scale && r.Bottom > frame.T)
                key.Append(kid.Type).Append(':').Append((int)r.Left - frame.L).Append(',').Append((int)r.Top - frame.T).Append(',').Append((int)r.Width).Append(',').Append((int)r.Height).Append(' ');
        }
        return key.Append(unsized).ToString();
    }

    /// <summary>Claude's own page is as wide as the window, and any other site is not Claude's.</summary>
    static bool IsApp(Piece page, System.Windows.Rect r, Win.Rect frame, double scale)
    {
        if (!r.IsEmpty && r.Width > 3 && r.Width < frame.R - frame.L - 60 * scale) return false;
        Uri at;
        string address;
        try { address = page.Address(); }
        catch (COMException e) { if (e.ErrorCode != Piece.IsGone) throw; return false; }
        return !Uri.TryCreate(address, UriKind.Absolute, out at) || !at.Scheme.StartsWith("http", StringComparison.Ordinal) || at.Host == "claude.ai" || at.Host.EndsWith(".claude.ai", StringComparison.Ordinal);
    }

    void Walk(Piece parent, Win.Rect frame, double scale, bool isIcon, ref int left)
    {
        if (left-- <= 0) return;
        List<Piece> kids;
        try { kids = parent.Kids(false); }
        catch (COMException e) { if (e.ErrorCode != Piece.IsGone) throw; return; } // Gone since it was found.
        // A box as small as an icon changes its own size or place if something in it does: what holds the box is enough.
        if (!isIcon && kids.Any(kid => IsInBar(kid.Place, frame, scale))) holders.Add(new Holder { Of = parent, Key = Lay(kids, frame, scale) });
        try
        {
            foreach (Piece kid in kids)
            {
                var r = kid.Place;
                int type = kid.Type;
                // A holder without a size of its own can still hold things that have one.
                bool isSized = IsSized(r), isInBar = IsInBar(r, frame, scale);
                if (isSized && (r.Top >= frame.T + NamesHeight * scale || r.Bottom <= frame.T)) continue;
                bool isSolid = Solid.Contains(type);
                if (isInBar && isSolid) Taken.Add(new Span((int)r.Left - frame.L, (int)Math.Ceiling(r.Right) - frame.L));
                if (isSolid) continue;
                // The sidebar: from the top left corner down, and not as wide as the window.
                if (isSized && type == Piece.Group && Math.Abs(r.Left - frame.L) <= 2 * scale && Math.Abs(r.Top - frame.T) <= 2 * scale
                    && r.Height > (frame.B - frame.T) / 2.0 && r.Width < (frame.R - frame.L) * 0.7)
                    Line = new Span((int)Math.Floor(r.Right - scale) - frame.L, (int)Math.Ceiling(r.Right) - frame.L);
                // The built-in browser keeps its pages in the same window, at the top left also while it is closed.
                if (type == Piece.Document && !IsApp(kid, r, frame, scale)) continue;
                if (type == Piece.Document && kid.Name != "") IsRead = true;
                if (isSized && (type == Piece.Document || type == Piece.Group || type == Piece.ToolBar)) Name(kid.Name);
                // Messages scroll by underneath, also behind the title bar: their words and buttons are no part of it.
                if (type != Piece.Document && kid.IsScrolling) continue;
                if (kid.Name == "Chat messages" || isSized && r.Top < frame.T - 12 * scale) continue;
                Walk(kid, frame, scale, isIcon || isInBar, ref left);
            }
        }
        finally { foreach (Piece kid in kids) if (!holders.Any(h => h.Of == kid)) kid.LetGo(); }
    }
}

/// <summary>
/// Checks once a second while Claude is in front and the PC is in use, else every 4 seconds, whether the icons still lie as they did.
/// A whole look costs Claude and the PC some ten times as much, so that is only for when they do not, when told that something changed
/// (a click, another name, another size), and now and then.
/// </summary>
class Watch
{
    readonly AutoResetEvent soon = new AutoResetEvent(false);
    readonly Action<Look> onChange;
    volatile object target;
    /// <summary>For the tests: how many whole looks there were.</summary>
    internal static int Looks;

    public Watch(Action<Look> onChange)
    {
        this.onChange = onChange;
        new Thread(Run) { IsBackground = true, Name = "Look" }.Start();
    }

    /// <summary>The window to look at; zero while it cannot be seen.</summary>
    public IntPtr Target { set { bool isNew = target == null || (IntPtr)target != value; target = value; if (isNew) Soon(); } }
    public void Soon() { soon.Set(); }

    static bool Same(Win.Rect a, Win.Rect b) { return a.L == b.L && a.T == b.T && a.R == b.R && a.B == b.B; }

    void Run()
    {
        Win.RealPixels();
        string last = null;
        Look seen = null;
        int seenAt = 0, due = 0; // How many whole looks are still to come, whatever the check says.
        var lastFrame = new Win.Rect();
        var icons = new Dictionary<int, List<Span>>(); // By window width, as they were last seen.
        while (true)
        {
            IntPtr h = target == null ? IntPtr.Zero : (IntPtr)target;
            Win.Rect frame;
            if (h != IntPtr.Zero && Win.DwmGetWindowAttribute(h, 9, out frame, 16) == 0)
            {
                // While it is dragged or resized, a look would only slow Claude down: once it stays put.
                if (!Same(frame, lastFrame)) { lastFrame = frame; due = 2; Thread.Sleep(50); continue; }
                double scale = Win.GetDpiForWindow(h) / 96.0;
                if (due == 0 && seen != null && unchecked(Environment.TickCount - seenAt) < (IsUsed(h) ? 5000 : 12000) && seen.IsStill(frame, scale)) { Rest(h, ref due); continue; }
                Look look;
                Looks++;
                try { look = Look.At(h, frame, scale); }
                catch (Exception) { look = new Look { Wide = frame.R - frame.L }; } // Closed or busy: looked at again soon.
                // Moved or resized meanwhile: the places do not belong together. Looked at again once it stays put.
                Win.Rect now;
                if (Win.DwmGetWindowAttribute(h, 9, out now, 16) == 0 && !Same(now, frame)) { look.LetGo(); continue; }
                if (seen != null) seen.LetGo();
                seen = look;
                seenAt = Environment.TickCount;
                if (due > 0) due--;
                // With a file or picture open on top, the app stops telling of its icons, though they are still there.
                List<Span> before;
                if (look.Taken.Count > 0) { if (look.Line != null) look.Taken.Add(look.Line.Value); if (icons.Count > 50) icons.Clear(); icons[frame.R - frame.L] = look.Taken; }
                else if (icons.TryGetValue(frame.R - frame.L, out before)) look.Taken = before;
                string key = h + look.Key;
                if (key != last) { last = key; onChange(look); }
            }
            Rest(h, ref due);
        }
    }

    static bool IsUsed(IntPtr h) { return h != IntPtr.Zero && Win.GetForegroundWindow() == h && Win.IsInUse(10000); }

    /// <summary>Icons seldom move while nobody touches anything.</summary>
    void Rest(IntPtr h, ref int due)
    {
        for (int i = 0; i < 4; i++)
        {
            if (soon.WaitOne(1000))
            {
                // Several changes often come together, and Claude needs a moment to draw them. The second look is for what comes later.
                Thread.Sleep(100);
                soon.Reset();
                due = 2;
                return;
            }
            if (due > 0 || IsUsed(h)) return;
        }
    }
}
