// Looks at the top strip of the Claude window through Windows' accessibility feature, the one
// screen readers use: where the app's own icons are, and which chat is on screen. It reads the
// names of panes and the places of icons there, not the messages, and keeps nothing.
using System;
using System.Collections.Generic;
using System.Linq;
using System.Threading;
using System.Windows.Automation;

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
    struct Holder { public AutomationElement Of; public string Key; }
    readonly List<Holder> holders = new List<Holder>();

    const double BarHeight = 44, NamesHeight = 90, Caption = 3 * 46;
    static readonly ControlType[] Solid =
    {
        ControlType.Button, ControlType.SplitButton, ControlType.Hyperlink, ControlType.Edit, ControlType.ComboBox, ControlType.TabItem,
        ControlType.CheckBox, ControlType.RadioButton, ControlType.MenuItem, ControlType.Text, ControlType.Image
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
        var ask = new CacheRequest();
        ask.Add(AutomationElement.NameProperty);
        ask.Add(AutomationElement.BoundingRectangleProperty);
        ask.Add(AutomationElement.ControlTypeProperty);
        ask.Add(ScrollPattern.VerticallyScrollableProperty);
        AutomationElement window = AutomationElement.FromHandle(claude);
        look.Name(window.Current.Name);
        int left = 400; // Never a long walk, whatever the app shows.
        look.Walk(window, ask, frame, scale, false, ref left);
        look.Taken = look.Taken.OrderBy(s => s.L).ThenBy(s => s.R).ToList();
        return look;
    }

    /// <summary>Whether the icons still lie as they did. False if that can't be told: only a whole look does then.</summary>
    public bool IsStill(Win.Rect frame, double scale)
    {
        if (holders.Count == 0 || Taken.Count == 0) return false;
        var ask = new CacheRequest();
        ask.Add(AutomationElement.BoundingRectangleProperty);
        ask.Add(AutomationElement.ControlTypeProperty);
        try
        {
            using (ask.Activate())
                return holders.All(h => Lay(h.Of.FindAll(TreeScope.Children, Condition.TrueCondition), frame, scale) == h.Key);
        }
        catch (Exception) { return false; } // Gone, or Claude is busy.
    }

    /// <summary>Whether something lies in the title bar like an icon or a few of them, and not under Windows' own buttons.</summary>
    static bool IsInBar(System.Windows.Rect r, Win.Rect frame, double scale)
    {
        return IsSized(r) && (r.Top + r.Bottom) / 2 < frame.T + BarHeight * scale && r.Height <= (BarHeight + 4) * scale && r.Width < (frame.R - frame.L) / 2.0
            && r.Left < frame.R - (Caption + 2) * scale && r.Right > frame.L;
    }

    static bool IsSized(System.Windows.Rect r) { return !r.IsEmpty && r.Width > 3 && r.Height > 3; }

    /// <summary>How everything in a holder lies that reaches into the title bar.</summary>
    static string Lay(AutomationElementCollection kids, Win.Rect frame, double scale)
    {
        var key = new System.Text.StringBuilder();
        int unsized = 0;
        foreach (AutomationElement kid in kids)
        {
            var r = kid.Cached.BoundingRectangle;
            if (!IsSized(r)) { unsized++; continue; }
            if (r.Top < frame.T + BarHeight * scale && r.Bottom > frame.T)
                key.Append(kid.Cached.ControlType.Id).Append(':').Append((int)r.Left - frame.L).Append(',').Append((int)r.Top - frame.T).Append(',').Append((int)r.Width).Append(',').Append((int)r.Height).Append(' ');
        }
        return key.Append(unsized).ToString();
    }

    /// <summary>Claude's own page is as wide as the window, and any other site is not Claude's.</summary>
    static bool IsApp(AutomationElement page, System.Windows.Rect r, Win.Rect frame, double scale)
    {
        if (!r.IsEmpty && r.Width > 3 && r.Width < frame.R - frame.L - 60 * scale) return false;
        Uri at;
        string address;
        try { address = page.GetCurrentPropertyValue(ValuePattern.ValueProperty) as string ?? ""; }
        catch (ElementNotAvailableException) { return false; }
        return !Uri.TryCreate(address, UriKind.Absolute, out at) || !at.Scheme.StartsWith("http", StringComparison.Ordinal) || at.Host == "claude.ai" || at.Host.EndsWith(".claude.ai", StringComparison.Ordinal);
    }

    void Walk(AutomationElement parent, CacheRequest ask, Win.Rect frame, double scale, bool isIcon, ref int left)
    {
        if (left-- <= 0) return;
        AutomationElementCollection kids;
        try { using (ask.Activate()) kids = parent.FindAll(TreeScope.Children, Condition.TrueCondition); }
        catch (ElementNotAvailableException) { return; } // Gone since it was found.
        // A box as small as an icon changes its own size or place if something in it does: what holds the box is enough.
        if (!isIcon && kids.Cast<AutomationElement>().Any(kid => IsInBar(kid.Cached.BoundingRectangle, frame, scale))) holders.Add(new Holder { Of = parent, Key = Lay(kids, frame, scale) });
        foreach (AutomationElement kid in kids)
        {
            var k = kid.Cached;
            var r = k.BoundingRectangle;
            ControlType type = k.ControlType;
            // A holder without a size of its own can still hold things that have one.
            bool isSized = IsSized(r), isInBar = IsInBar(r, frame, scale);
            if (isSized && (r.Top >= frame.T + NamesHeight * scale || r.Bottom <= frame.T)) continue;
            bool isSolid = Solid.Contains(type);
            if (isInBar && isSolid) Taken.Add(new Span((int)r.Left - frame.L, (int)Math.Ceiling(r.Right) - frame.L));
            if (isSolid) continue;
            // The sidebar: from the top left corner down, and not as wide as the window.
            if (isSized && type == ControlType.Group && Math.Abs(r.Left - frame.L) <= 2 * scale && Math.Abs(r.Top - frame.T) <= 2 * scale
                && r.Height > (frame.B - frame.T) / 2.0 && r.Width < (frame.R - frame.L) * 0.7)
                Line = new Span((int)Math.Floor(r.Right - scale) - frame.L, (int)Math.Ceiling(r.Right) - frame.L);
            // The built-in browser keeps its pages in the same window, at the top left also while it is closed.
            if (type == ControlType.Document && !IsApp(kid, r, frame, scale)) continue;
            if (type == ControlType.Document && k.Name != "") IsRead = true;
            if (isSized && (type == ControlType.Document || type == ControlType.Group || type == ControlType.ToolBar)) Name(k.Name);
            // Messages scroll by underneath, also behind the title bar: their words and buttons are no part of it.
            if (type != ControlType.Document && true.Equals(kid.GetCachedPropertyValue(ScrollPattern.VerticallyScrollableProperty))) continue;
            if (k.Name == "Chat messages" || isSized && r.Top < frame.T - 12 * scale) continue;
            Walk(kid, ask, frame, scale, isIcon || isInBar, ref left);
        }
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
                if (Win.DwmGetWindowAttribute(h, 9, out now, 16) == 0 && !Same(now, frame)) continue;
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
