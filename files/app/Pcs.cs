// "My PCs": the person's own way to connect their PCs, by name or address and a shared code.
// It works on a home network or any VPN. Tailscale has its own way, without a code (class Link).
using System;
using System.Collections.Generic;
using System.Globalization;
using System.IO;
using System.Linq;
using System.Net;
using System.Net.NetworkInformation;
using System.Net.Sockets;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using System.Web.Script.Serialization;
using System.Windows;
using System.Windows.Controls;

/// <summary>
/// Swaps lists (chat names and token counts) with PCs that have the same code. It listens only once
/// there is a code. The code itself is never sent: both sides prove that they have it, and what they
/// send is encrypted with it. Whoever does not have it is sent random bytes and nothing else.
/// </summary>
class Pcs
{
    public class Pc { public string Address, Name = ""; public DateTime At; }

    public const int Port = 47824;
    const int Most = 1024 * 1024, CodeLength = 20;
    const string Letters = "ABCDEFGHJKMNPQRSTUVWXYZ23456789"; // Without the ones that look alike.
    static readonly DateTime Epoch = new DateTime(1970, 1, 1, 0, 0, 0, DateTimeKind.Utc);

    readonly string file, name;
    readonly IPAddress on;
    readonly int port, askPort;
    readonly List<Pc> pcs = new List<Pc>();
    readonly Dictionary<string, Dictionary<string, object>> lists = new Dictionary<string, Dictionary<string, object>>(StringComparer.OrdinalIgnoreCase);
    TcpListener listener;
    int busy;
    /// <summary>Open connections by address, so one device can't take all the places.</summary>
    readonly Dictionary<string, int> callers = new Dictionary<string, int>();
    volatile string code = "";
    /// <summary>This PC's list as last read; empty until there is one.</summary>
    public volatile string Answer = "";

    public Pcs(string file) : this(file, Environment.MachineName, IPAddress.Any, Port, Port) { }
    public Pcs(string file, string name, IPAddress on, int port, int askPort)
    {
        this.file = file; this.name = name; this.on = on; this.port = port; this.askPort = askPort;
        object map = Settings.Read(file);
        code = CleanCode(Reader.Str(map, "code")) ?? "";
        foreach (object row in Reader.Items(map, "pcs"))
            if (CleanAddress(Reader.Str(row, "address")) != null) pcs.Add(new Pc { Address = CleanAddress(Reader.Str(row, "address")), Name = Reader.Str(row, "name") });
    }

    void Save()
    {
        lock (pcs)
            Settings.Write(file, new Dictionary<string, object> { { "code", code }, { "pcs", pcs.Select(p => new Dictionary<string, object> { { "address", p.Address }, { "name", p.Name } }).ToList() } });
    }

    public string Name { get { return name; } }
    public List<Pc> All { get { lock (pcs) return pcs.ToList(); } }

    /// <summary>In groups of five, or empty when there is none. Another code cuts off every PC that has the old one.</summary>
    public string Code
    {
        get { return code == "" ? "" : string.Join("-", Enumerable.Range(0, CodeLength / 5).Select(i => code.Substring(i * 5, 5))); }
        set
        {
            string next = CleanCode(value) ?? "";
            if (next == code) return;
            code = next;
            lock (lists) lists.Clear();
            Save();
        }
    }

    public static string NewCode()
    {
        var s = new StringBuilder();
        var one = new byte[1];
        using (var random = new RNGCryptoServiceProvider())
            while (s.Length < CodeLength)
            {
                random.GetBytes(one);
                if (one[0] < 256 / Letters.Length * Letters.Length) s.Append(Letters[one[0] % Letters.Length]);
            }
        return s.ToString();
    }

    /// <summary>Only codes as made here are taken: a short one of the person's own could be guessed.</summary>
    public static string CleanCode(string typed)
    {
        string c = Regex.Replace(typed ?? "", "[\\s-]", "").ToUpperInvariant();
        return c.Length == CodeLength && c.All(l => Letters.IndexOf(l) >= 0) ? c : null;
    }

    public static string CleanAddress(string typed)
    {
        string a = Regex.Replace((typed ?? "").Trim(), "^(https?:)?[/\\\\]+|/+$", "", RegexOptions.IgnoreCase);
        return Regex.IsMatch(a, "^[A-Za-z0-9]([A-Za-z0-9._-]{0,251}[A-Za-z0-9])?$") ? a : null;
    }

    public void Start() { new Thread(Run) { IsBackground = true }.Start(); }

    void Run()
    {
        while (true)
        {
            try { Turn(); } catch (Exception) { } // Tried again.
            Thread.Sleep(5000);
        }
    }

    public void Turn()
    {
        if (code == "") { Stop(); return; }
        if (listener == null)
        {
            var next = new TcpListener(on, port) { ExclusiveAddressUse = true };
            try
            {
                next.Start(8);
                listener = next;
                new Thread(() => Serve(next)) { IsBackground = true }.Start();
            }
            catch (SocketException) { next.Stop(); } // Something else has the port: this PC can still ask. Tried again.
        }
        // All at once: one that is off takes seconds, and must not hold up the others.
        var asks = All.Select(pc => new Thread(() => { try { Ask(pc); } catch (Exception) { } }) { IsBackground = true }).ToList(); // Off or asleep: its last list stays.
        foreach (Thread t in asks) t.Start();
        foreach (Thread t in asks) t.Join();
    }

    public void Stop() { TcpListener last = Interlocked.Exchange(ref listener, null); if (last != null) last.Stop(); }

    void Serve(TcpListener from)
    {
        while (true)
        {
            TcpClient client;
            try { client = from.AcceptTcpClient(); }
            catch (Exception) { if (Interlocked.CompareExchange(ref listener, null, from) == from) from.Stop(); return; } // Stopped. If it broke, the next turn listens again.
            string who;
            try { who = ((IPEndPoint)client.Client.RemoteEndPoint).Address.ToString(); }
            catch (Exception) { client.Close(); continue; } // Gone already.
            bool isIn;
            lock (callers)
            {
                int n;
                callers.TryGetValue(who, out n);
                isIn = n < 3 && busy < 8;
                if (isIn) { callers[who] = n + 1; busy++; }
            }
            if (!isIn) { client.Close(); continue; }
            ThreadPool.QueueUserWorkItem(delegate
            {
                try { using (client) using (Limit(client)) Reply(client.GetStream()); }
                catch (Exception) { }
                finally { lock (callers) { busy--; if (--callers[who] == 0) callers.Remove(who); } }
            });
        }
    }

    /// <summary>Nobody holds a line open for longer than this.</summary>
    static Timer Limit(TcpClient client) { return new Timer(delegate { client.Close(); }, null, 8000, Timeout.Infinite); }

    // One exchange: the listening side sends 32 random bytes. The asking side sends 32 of its own and its list.
    // The listening side answers with its list. Both lists are bound to both sets of random bytes, so an
    // exchange that somebody recorded is worth nothing later.
    void Reply(Stream s)
    {
        string with = code;
        if (with == "") return;
        byte[] mine = Random(32);
        s.Write(mine, 0, 32);
        byte[] both = mine.Concat(Take(s, 32)).ToArray();
        string theirs = Open(with, "ask", both, TakeFrame(s));
        if (theirs == null || code != with) return;
        try { Keep(theirs, null, with); } catch (Trouble) { } // It is this PC itself, which finds that out from the answer.
        Send(s, Seal(with, "answer", both, Mine()));
    }

    void Ask(Pc pc)
    {
        string with = code;
        using (var client = new TcpClient(AddressFamily.InterNetwork))
        {
            bool isThere;
            try
            {
                IAsyncResult wait = client.BeginConnect(pc.Address, askPort, null, null);
                isThere = wait.AsyncWaitHandle.WaitOne(3000);
                if (isThere) client.EndConnect(wait);
            }
            catch (Exception) { isThere = false; } // Off, or nothing that can be connected to, such as 0.0.0.0.
            if (!isThere) throw new Trouble("Couldn't reach it");
            using (Limit(client))
            {
                Stream s = client.GetStream();
                byte[] mine = Random(32), both = Take(s, 32).Concat(mine).ToArray();
                s.Write(mine, 0, 32);
                Send(s, Seal(with, "ask", both, Mine()));
                string theirs;
                try { theirs = Open(with, "answer", both, TakeFrame(s)); }
                catch (IOException) { theirs = null; }
                if (theirs == null) throw new Trouble("It has another code");
                Keep(theirs, pc, with);
            }
        }
    }

    string Mine() { return new JavaScriptSerializer { MaxJsonLength = Most }.Serialize(new Dictionary<string, object> { { "pc", name }, { "list", Answer } }); }

    void Keep(string theirs, Pc pc, string with)
    {
        var json = new JavaScriptSerializer { MaxJsonLength = Most };
        object row = json.DeserializeObject(theirs);
        string from = Regex.Replace(Reader.Str(row, "pc"), "\\p{C}+", "").Trim();
        if (from.Length > 40) from = from.Substring(0, 40);
        if (from == "") return;
        if (string.Equals(from, name, StringComparison.OrdinalIgnoreCase)) throw new Trouble("That is this PC");
        string text = Reader.Str(row, "list");
        var list = Clean(text == "" ? null : json.DeserializeObject(text));
        double now = (DateTime.UtcNow - Epoch).TotalMilliseconds; // This PC's own clock.
        list["pc"] = from;
        list["at"] = now;
        bool isNew;
        lock (pcs)
        {
            if (pc != null && !pcs.Contains(pc)) throw new Trouble("It was removed"); // While it was being asked.
            lock (lists)
            {
                if (code != with) throw new Trouble("It has another code");
                foreach (string old in lists.Where(l => now - Reader.Num(l.Value, "at") >= 86400000.0).Select(l => l.Key).ToList()) lists.Remove(old);
                if (pc == null && lists.Count >= 20 && !lists.ContainsKey(from)) return; // One PC could make up names without end.
                lists[from] = list;
            }
            if (pc == null) return;
            isNew = pc.Name != from;
            if (isNew && !pcs.Any(p => p != pc && p.Name == pc.Name)) lock (lists) lists.Remove(pc.Name); // Its list under the old name.
            pc.Name = from; pc.At = DateTime.UtcNow;
        }
        if (isNew) Save();
    }

    /// <summary>
    /// A list with only what lists are made of, and only numbers and dates that can be. The rest of the app counts and
    /// draws with them, and keeps the limits, so one bad number from another PC could stop it, also after a restart.
    /// </summary>
    static Dictionary<string, object> Clean(object list)
    {
        DateTime now = DateTime.UtcNow, d;
        double nowMs = (now - Epoch).TotalMilliseconds, limitsAt = Reader.Num(list, "limitsAt");
        bool isKnown = limitsAt > 0 && limitsAt < nowMs + 600000; // Later than now would win over every true reading.
        return new Dictionary<string, object> {
            { "pc", Reader.Str(list, "pc") }, { "at", Reader.Num(list, "at") },
            { "chats", Reader.Items(list, "chats").Take(300).Select(c => (object)new Dictionary<string, object> {
                { "id", Cut(Reader.Str(c, "id"), 100) }, { "title", Cut(Reader.Str(c, "title"), 300) }, { "project", Reader.Get(c, "project") is string ? Cut(Reader.Str(c, "project"), 300) : null }, { "status", Reader.Str(c, "status") },
                { "tokens", Within(Reader.Num(c, "tokens"), 1e12) }, { "windowTokens", Within(Reader.Num(c, "windowTokens"), 1e12) }, { "windowCost", Within(Reader.Num(c, "windowCost"), 1e14) }, { "totalTokens", Within(Reader.Num(c, "totalTokens"), 1e12) },
                { "lastAt", Within(Reader.Num(c, "lastAt"), nowMs) } }).ToList() },
            { "counts", Cut(Reader.Str(list, "counts"), 10) }, { "limitsAt", isKnown ? limitsAt : 0 },
            { "limits", Reader.Items(list, "limits").Take(isKnown ? 10 : 0).Select(l => (object)new Dictionary<string, object> {
                { "kind", Cut(Reader.Str(l, "kind"), 40) }, { "percentUsed", Within(Reader.Num(l, "percentUsed"), 1000) },
                { "resetsAt", DateTime.TryParse(Reader.Str(l, "resetsAt"), CultureInfo.InvariantCulture, DateTimeStyles.AdjustToUniversal | DateTimeStyles.AssumeUniversal, out d) && Math.Abs((d - now).TotalDays) < 400 ? Reader.Str(l, "resetsAt") : null } }).ToList() } };
    }
    static string Cut(string s, int most) { return s.Length > most ? s.Substring(0, most) : s; }
    static double Within(double n, double most) { return n > 0 ? Math.Min(n, most) : 0; } // Also 0 for "not a number".

    /// <summary>Adds a PC and tries it at once. It is kept if it can't be reached, and tried again by itself.</summary>
    public string Add(string typed)
    {
        string address = CleanAddress(typed);
        if (address == null) throw new Trouble("Type the other PC's name or address, such as MY-PC or 192.168.1.20");
        if (code == "") throw new Trouble("Make a code first, or paste the one from your other PC");
        Pc pc;
        lock (pcs)
        {
            pc = pcs.FirstOrDefault(p => string.Equals(p.Address, address, StringComparison.OrdinalIgnoreCase));
            if (pc == null)
            {
                if (pcs.Count >= 10) throw new Trouble("Ten PCs is the most");
                pcs.Add(pc = new Pc { Address = address });
            }
        }
        Save();
        try { Ask(pc); }
        catch (Trouble t)
        {
            if (t.Message == "That is this PC") { Remove(pc); throw; }
            if (t.Message == "It was removed") throw;
            throw new Trouble(t.Message == "It has another code" ? "I reached it, but its code is different. Put the same code on both." : "Couldn't reach it yet. Is it on, does it have the same code, and did you press Allow when Windows asked there? I keep trying.");
        }
        catch (IOException) { throw new Trouble("The connection was cut off. I keep trying."); }
        catch (Exception) { throw new Trouble("It didn't answer as it should. Are both PCs on the newest version? I keep trying."); }
        return "Connected to " + pc.Name + ". Both PCs now show each other's chats.";
    }

    public void Remove(Pc pc)
    {
        lock (pcs) pcs.Remove(pc);
        lock (lists) lists.Remove(pc.Name);
        Save();
    }

    /// <summary>The last list from each PC. One that is off keeps its last list for a day.</summary>
    public List<object> Others(double nowMs)
    {
        lock (lists) return lists.Values.Where(l => nowMs - Reader.Num(l, "at") < 86400000.0).Cast<object>().ToList();
    }

    /// <summary>
    /// A PC that is connected in two ways counts once, with its newest list. Those from Tailscale are cleaned here too.
    /// Lists from PCs that no longer answer go last: a chat that is in two lists is taken from the first.
    /// </summary>
    public static List<object> Merge(IEnumerable<object> all)
    {
        double now = (DateTime.UtcNow - Epoch).TotalMilliseconds;
        return all.GroupBy(l => Reader.Str(l, "pc"), StringComparer.OrdinalIgnoreCase).Select(g =>
        {
            var list = Clean(g.OrderByDescending(l => Reader.Num(l, "at")).First());
            list["pc"] = g.Key; // The two ways can write it differently, and it must not change back and forth.
            return list;
        }).OrderBy(l => now - Reader.Num(l, "at") >= 60000).Cast<object>().ToList();
    }

    static byte[] Random(int n) { var b = new byte[n]; using (var r = new RNGCryptoServiceProvider()) r.GetBytes(b); return b; }

    static byte[] Take(Stream s, int n)
    {
        var b = new byte[n];
        for (int at = 0, got; at < n; at += got)
            if ((got = s.Read(b, at, n - at)) <= 0) throw new IOException("Cut off");
        return b;
    }
    static byte[] TakeFrame(Stream s)
    {
        int n = IPAddress.NetworkToHostOrder(BitConverter.ToInt32(Take(s, 4), 0));
        if (n < 64 || n > Most) throw new IOException("Not a list");
        return Take(s, n);
    }
    static void Send(Stream s, byte[] frame)
    {
        byte[] all = BitConverter.GetBytes(IPAddress.HostToNetworkOrder(frame.Length)).Concat(frame).ToArray();
        s.Write(all, 0, all.Length);
    }

    static byte[] Key(string code, string use) { using (var h = new HMACSHA256(Encoding.ASCII.GetBytes(code))) return h.ComputeHash(Encoding.ASCII.GetBytes("claude-usability-overlay " + use)); }
    static byte[] Sign(string code, string use, byte[] both, byte[] body) { using (var h = new HMACSHA256(Key(code, "sign " + use))) return h.ComputeHash(both.Concat(body).ToArray()); }

    /// <summary>AES, then a signature over all of it.</summary>
    static byte[] Seal(string code, string use, byte[] both, string text)
    {
        using (var aes = new AesCryptoServiceProvider { KeySize = 256, Key = Key(code, "encrypt " + use) }) // CBC with padding, and its own random start each time.
        using (ICryptoTransform t = aes.CreateEncryptor())
        {
            byte[] plain = Encoding.UTF8.GetBytes(text), body = aes.IV.Concat(t.TransformFinalBlock(plain, 0, plain.Length)).ToArray();
            return body.Concat(Sign(code, use, both, body)).ToArray();
        }
    }

    /// <summary>Null when it was not made with this code, for this exchange.</summary>
    static string Open(string code, string use, byte[] both, byte[] frame)
    {
        byte[] body = frame.Take(frame.Length - 32).ToArray(), sign = Sign(code, use, both, body);
        int off = 0;
        for (int i = 0; i < 32; i++) off |= sign[i] ^ frame[body.Length + i];
        if (off != 0) return null;
        using (var aes = new AesCryptoServiceProvider { KeySize = 256, Key = Key(code, "encrypt " + use), IV = body.Take(16).ToArray() })
        using (ICryptoTransform t = aes.CreateDecryptor())
            return Encoding.UTF8.GetString(t.TransformFinalBlock(body, 16, body.Length - 16));
    }

    /// <summary>This PC's addresses on the networks it is on, to type in on the other one.</summary>
    public static string Here()
    {
        try
        {
            return string.Join(" or ", NetworkInterface.GetAllNetworkInterfaces()
                .Where(n => n.OperationalStatus == OperationalStatus.Up && n.GetIPProperties().GatewayAddresses.Any(g => g.Address.AddressFamily == AddressFamily.InterNetwork && !g.Address.Equals(IPAddress.Any)))
                .SelectMany(n => n.GetIPProperties().UnicastAddresses).Where(a => a.Address.AddressFamily == AddressFamily.InterNetwork).Select(a => a.Address.ToString()).Distinct().Take(2));
        }
        catch (NetworkInformationException) { return ""; }
    }
}

static partial class Menus
{
    public static UIElement MyPcs(MenuState state, Pcs pcs, Link tailscale, string here, Theme theme)
    {
        var all = new StackPanel();
        all.Children.Add(SyncTabs(state, theme));
        all.Children.Add(Gap(Wrapped("See the chats and tokens from all your PCs in one list. They share chat and project names, tokens, status and limits, never what is in a chat, and only with each other.", theme.Dim), 10));

        bool isOn = tailscale != null && tailscale.IsOn;
        List<string> found = isOn ? tailscale.Found : new List<string>();
        all.Children.Add(Gap(Row(Draw.Text("Find them with Tailscale", theme.Text, 12), Switch(isOn, theme, delegate
        {
            if (tailscale != null) try { tailscale.IsOn = !isOn; } catch (IOException) { } catch (UnauthorizedAccessException) { }
            state.Changed();
        })), 11));
        all.Children.Add(Wrapped(!isOn ? "For PCs on your own Tailscale. Nothing to fill in." : found.Count == 0 ? "On, for PCs signed in to the same Tailscale account. None found yet." : "Found: " + string.Join(", ", found), theme.Dim));

        all.Children.Add(Gap(new Border { Height = 1, Background = theme.Line }, 11));
        all.Children.Add(Gap(Draw.Text("Or connect them yourself", theme.Text, 12), 9));
        all.Children.Add(Wrapped("On the same home network, or your own VPN.", theme.Dim));

        string code = pcs.Code, address = "";
        Action keep = delegate { if (code.Trim() == "" || Pcs.CleanCode(code) != null) pcs.Code = code; };
        all.Children.Add(LineBox("1. Code, the same one on all your PCs", code, 40, theme, v => code = v, keep));
        var under = new StackPanel { Orientation = Orientation.Horizontal, HorizontalAlignment = HorizontalAlignment.Right };
        if (code != "") under.Children.Add(Small("Copy", Draw.Of(Blue), delegate { try { Clipboard.SetText(pcs.Code); state.PcWords = "Copied. Paste it here on the other PC, under Sync, My PCs."; } catch (System.Runtime.InteropServices.ExternalException) { state.PcWords = "Couldn't copy it. Try again"; } state.Changed(); }));
        under.Children.Add(Small(code == "" ? "Make a code" : state.Asked == "code" ? "Sure? The old one stops working" : "New code", state.Asked == "code" ? Draw.Of(Red) : Draw.Of(Blue), delegate
        {
            if (pcs.Code != "" && state.Asked != "code") state.Asked = "code"; else { state.Asked = null; pcs.Code = Pcs.NewCode(); state.PcWords = "Windows may ask about your network. Press Allow for private networks."; }
            state.Changed();
        }));
        all.Children.Add(under);
        all.Children.Add(LineBox("2. The other PC's name or address, on one of them only", "", 253, theme, v => address = v, delegate { }));
        all.Children.Add(Go("Connect", delegate
        {
            if (code.Trim() != "" && Pcs.CleanCode(code) == null) { state.PcWords = "That code isn't complete. Copy it from your other PC."; state.Changed(); return; }
            keep();
            state.AddPc(address);
        }));
        if (state.PcWords != "") all.Children.Add(Gap(Wrapped(state.PcWords, theme.Text), 8));
        foreach (Pcs.Pc p in pcs.All)
        {
            Pcs.Pc pc = p;
            bool isNear = (DateTime.UtcNow - pc.At).TotalMinutes < 2;
            all.Children.Add(Gap(Row(Draw.Text((pc.Name == "" ? pc.Address : pc.Name) + (isNear ? ", connected" : ", not reached now"), isNear ? theme.Text : theme.Dim, 12), Small("remove", theme.Dim, delegate { pcs.Remove(pc); state.PcWords = "Removed. To cut that PC off for good, make a new code."; state.Changed(); })), 7));
        }
        all.Children.Add(Gap(Wrapped("This PC is " + pcs.Name + (here == "" ? "" : ", " + here), theme.Dim), 9));
        return Frame(all, 340, theme);
    }
}
