using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Net;
using System.Net.Sockets;
using System.Reflection;
using System.Text;
using System.Threading;
using System.Windows;
using System.Windows.Controls;

static class PT
{
    static int bad;
    static void Is(bool ok, string n) { Console.WriteLine((ok ? "ok   " : "FAIL ") + n); if (!ok) bad++; }
    static string Says(Func<string> act) { try { return act(); } catch (Trouble t) { return t.Message; } catch (Exception e) { return e.GetType().Name; } }
    static int Free() { var l = new TcpListener(IPAddress.Loopback, 0); l.Start(); int p = ((IPEndPoint)l.LocalEndpoint).Port; l.Stop(); return p; }
    static string List(string title) { return "{\"chats\":[{\"id\":\"" + title + "\",\"title\":\"" + title + "\",\"tokens\":5}]}"; }
    static string Titles(Pcs p) { return string.Join(",", p.Others((DateTime.UtcNow - new DateTime(1970, 1, 1)).TotalMilliseconds).Select(l => Reader.Str(l, "pc") + ":" + string.Join("+", Reader.Items(l, "chats").Select(c => Reader.Str(c, "title"))))); }
    static byte[] ReadAll(Stream s) { var m = new MemoryStream(); var b = new byte[4096]; try { for (int n; (n = s.Read(b, 0, b.Length)) > 0;) m.Write(b, 0, n); } catch (IOException) { } return m.ToArray(); }
    static byte[] Talk(int port, byte[] send, bool isEnd)
    {
        using (var c = new TcpClient("127.0.0.1", port)) { c.ReceiveTimeout = 9500; var s = c.GetStream(); try { s.Write(send, 0, send.Length); if (isEnd) c.Client.Shutdown(SocketShutdown.Send); } catch (IOException) { } return ReadAll(s); }
    }
    static IEnumerable<DependencyObject> All(DependencyObject o) { yield return o; foreach (object c in LogicalTreeHelper.GetChildren(o)) if (c is DependencyObject) foreach (var x in All((DependencyObject)c)) yield return x; }

    static T Of<T>(object from, string field) { return (T)typeof(Pcs).GetField(field, BindingFlags.NonPublic | BindingFlags.Instance).GetValue(from); }
    static object Call(string name, params object[] with) { return typeof(Pcs).GetMethod(name, BindingFlags.NonPublic | BindingFlags.Static).Invoke(null, with); }

    // What a broken or hostile PC, a stranger or bad luck can do.
    static void Hostile(string dir)
    {
        IPAddress lo = IPAddress.Loopback;
        string code = Pcs.NewCode(), kept = Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "limits.json");
        double now = Math.Round((DateTime.UtcNow - new DateTime(1970, 1, 1)).TotalMilliseconds);
        int n = 0;
        Func<string, int, int, Pcs> make = (name, port, ask) => new Pcs(Path.Combine(dir, "h" + n++ + ".json"), name, lo, port, ask) { Code = code };

        // A device that says nothing, again and again, does not keep the person's own PC out.
        {
            int p1 = Free(), p2 = Free();
            var home = make("QUIET", p1, p2); home.Turn();
            var silent = new List<TcpClient>();
            for (int i = 0; i < 12; i++) { var c = new TcpClient(new IPEndPoint(IPAddress.Parse("127.0.0.2"), 0)); c.Connect(lo, p1); silent.Add(c); }
            Thread.Sleep(200);
            string says = Says(() => make("MINE", p2, p1).Add("127.0.0.1"));
            Is(says.StartsWith("Connected"), "12 silent strangers: the own PC still gets in, says " + says);
            foreach (var c in silent) c.Close();
            home.Stop();
        }
        // Renamed: only the new name is listed, and nothing once removed.
        {
            int p1 = Free(), p2 = Free();
            var home = make("HOME2", p1, p2); home.Answer = List("x");
            var first = make("OLDNAME", p2, p1); first.Answer = List("y"); first.Turn(); home.Add("127.0.0.1"); first.Stop();
            var next = make("NEWNAME", p2, p1); next.Answer = List("y"); next.Turn(); home.Turn();
            Is(Titles(home).StartsWith("NEWNAME") && !Titles(home).Contains("OLDNAME"), "a renamed PC is listed once");
            next.Stop(); home.Stop();
        }

        // Each goes the whole way: over the line, through the Reader, into the menu, and once more after a restart.
        string later = (now + 86400000).ToString("0"), at = now.ToString("0");
        var lists = new Dictionary<string, string> {
            { "limits read at an impossible time", "{\"limitsAt\":1e300,\"limits\":[{\"kind\":\"five_hour\",\"percentUsed\":5}]}" },
            { "limits read tomorrow", "{\"limitsAt\":" + later + ",\"limits\":[{\"kind\":\"made_up\",\"percentUsed\":5}]}" },
            { "a percent that is no number", "{\"limitsAt\":" + (now + 60000).ToString("0") + ",\"limits\":[{\"kind\":\"made_up\",\"percentUsed\":NaN}]}" },
            { "a reset in the year 1", "{\"limitsAt\":" + (now + 60000).ToString("0") + ",\"limits\":[{\"kind\":\"five_hour\",\"percentUsed\":5,\"resetsAt\":\"0001-01-01T00:00:00Z\"}]}" },
            { "a chat used at an impossible time", "{\"chats\":[{\"id\":\"q\",\"lastAt\":1e300}]}" },
            { "more tokens than can be added up", "{\"chats\":[" + string.Join(",", Enumerable.Range(0, 3).Select(i => "{\"id\":\"q" + i + "\",\"lastAt\":" + at + ",\"windowTokens\":9e18}")) + "]}" },
            { "15000 chats", "{\"chats\":[" + string.Join(",", Enumerable.Range(0, 15000).Select(i => "{\"id\":\"z" + i + "\",\"lastAt\":" + at + ",\"status\":\"busy\"}")) + "]}" } };
        foreach (var bad in lists)
        {
            File.Delete(kept);
            int p1 = Free(), p2 = Free();
            var home = make("HOME", p1, p2); home.Turn();
            var evil = make("EVIL", p2, p1); evil.Answer = bad.Value;
            string how = Says(() => evil.Add("127.0.0.1")).StartsWith("Connected") && Titles(home).StartsWith("EVIL") ? "" : "not sent";
            try
            {
                foreach (var reader in new[] { new Reader { Pcs = home }, new Reader() })
                {
                    Snapshot shot = reader.Read();
                    Draw.Panel(shot, Theme.Current(), new PanelState()).Measure(new Size(9999, 99999));
                    if (shot.LimitsAt > DateTime.UtcNow.AddMinutes(15)) how += " limits from the future";
                    if (shot.Chats.Count(c => c.Pc != null) > 300) how += " too many chats";
                }
            }
            catch (Exception e) { how += " " + e.GetType().Name; }
            Is(how == "", bad.Key + " do no harm" + (how == "" ? "" : ":" + how));
            home.Stop();
        }
        File.Delete(kept);
        {
            int p1 = Free(), p2 = Free();
            var home = make("HOME", p1, p2); home.Turn();
            var other = make("OTHER", p2, p1); other.Answer = "{\"counts\":\"all\",\"chats\":[{\"id\":\"new\",\"lastAt\":" + at + ",\"windowTokens\":1000,\"windowCost\":7},{\"id\":\"old\",\"lastAt\":" + at + ",\"windowTokens\":1000}]}";
            other.Add("127.0.0.1");
            Snapshot shot = new Reader { Pcs = home }.Read();
            Is(shot.Chats.Single(c => c.Id == "new").WindowCost == 7, "what another PC's tokens cost comes over");
            Is(shot.Chats.Single(c => c.Id == "old").WindowCost > 0, "an older version that does not tell the cost still gets its share");
            home.Stop(); other.Stop();
        }
        File.Delete(kept);
        var viaTailscale = Pcs.Merge(new object[] { new Dictionary<string, object> { { "pc", "X" }, { "at", now }, { "limitsAt", 1e300 } } });
        Is(Reader.Num(viaTailscale[0], "limitsAt") == 0, "a list that came over Tailscale is cleaned too");

        int pa = Free(), pb = Free();
        var a1 = make("HOME", pa, pb); a1.Turn();
        for (int i = 0; i < 40; i++) make("MADE-UP-" + i, pb, pa).Add("127.0.0.1");
        Is(a1.Others(now).Count == 20, "made-up names do not pile up: " + a1.Others(now).Count);

        var lap = make("LAPTOP", pb, pa);
        a1.Answer = "not a list";
        Is(Says(() => lap.Add("127.0.0.1")).StartsWith("It didn't answer as it should"), "an answer that makes no sense says so");
        a1.Answer = List("Fine");
        string none = Says(() => lap.Add("0.0.0.0"));
        Is(none.StartsWith("Couldn't reach it"), "an address nobody can have says so: " + none);
        lap.Remove(lap.All.Last());

        // The listener breaks by itself.
        Of<TcpListener>(a1, "listener").Server.Close(); Thread.Sleep(300); a1.Turn();
        Is(Says(() => lap.Add("127.0.0.1")).StartsWith("Connected"), "a listener that broke is started again"); a1.Stop(); a1.Turn();

        // Another program has the port.
        var taken = new TcpListener(lo, pb) { ExclusiveAddressUse = true }; taken.Start();
        a1.Answer = List("Still asked");
        try { lap.Turn(); } catch (SocketException) { }
        Is(Titles(lap) == "HOME:Still asked", "with its port taken, it still asks the others");
        taken.Stop(); lap.Turn();
        Is(Of<TcpListener>(lap, "listener") != null, "and listens once the port is free");
        lap.Stop();

        // Somebody with the old code, who had connected just before it changed.
        using (var c = new TcpClient("127.0.0.1", pa))
        {
            var s = c.GetStream(); var both = new byte[64]; for (int got = 0; got < 32;) got += s.Read(both, got, 32 - got);
            string old = a1.Code.Replace("-", ""); a1.Code = Pcs.NewCode();
            s.Write(both, 32, 32); Call("Send", s, Call("Seal", old, "ask", both, "{\"pc\":\"OLD\",\"list\":\"\"}"));
            Is(ReadAll(s).Length == 0, "a new code also cuts off who was connected already");
            a1.Code = old;
        }

        // PCs that take the call and then say nothing; the answer of the real one comes late.
        int px = Free();
        var mute = new TcpListener(lo, px); mute.Start(50);
        var many = make("MANY", Free(), px);
        var pcs = Of<List<Pcs.Pc>>(many, "pcs"); for (int i = 0; i < 4; i++) pcs.Add(new Pcs.Pc { Address = "127.0.0.1" });
        var clock = Stopwatch.StartNew(); many.Turn();
        Is(clock.Elapsed.TotalSeconds < 11, "four PCs that hang take no longer than one: " + (int)clock.Elapsed.TotalSeconds + " s");
        mute.Stop(); many.Stop();

        int slow = Free();
        var hold = new TcpListener(lo, slow); hold.Start();
        var gate = new ManualResetEvent(false);
        new Thread(() =>
        {
            using (var c = hold.AcceptTcpClient()) using (var to = new TcpClient("127.0.0.1", pa))
            {
                var there = new Thread(() => { try { c.GetStream().CopyTo(to.GetStream()); } catch (Exception) { } }) { IsBackground = true }; there.Start();
                var b = new byte[65536]; int got = to.GetStream().Read(b, 0, 32); c.GetStream().Write(b, 0, got);
                got = to.GetStream().Read(b, 0, b.Length); gate.WaitOne(); try { c.GetStream().Write(b, 0, got); for (; (got = to.GetStream().Read(b, 0, b.Length)) > 0;) c.GetStream().Write(b, 0, got); } catch (Exception) { }
            }
        }) { IsBackground = true }.Start();
        var late = make("LATE", Free(), slow); string said = "";
        var adding = new Thread(() => said = Says(() => late.Add("127.0.0.1"))); adding.Start();
        Thread.Sleep(1000); late.Remove(late.All[0]); gate.Set(); adding.Join();
        Is(late.All.Count == 0 && Titles(late) == "", "removed while it was being asked: it does not come back (" + said + ")");
        hold.Stop(); a1.Stop();
    }

    [STAThread]
    static int Main(string[] a)
    {
        IPAddress lo = IPAddress.Loopback;
        int pa = Free(), pb = Free(), px = Free();
        var home = new Pcs(Path.Combine(a[0], "a.json"), "HOME", lo, pa, pb);
        // The laptop asks through a line that writes down all that passes.
        var lap = new Pcs(Path.Combine(a[0], "b.json"), "LAPTOP", lo, pb, px);
        home.Answer = List("Åsas secret plan"); lap.Answer = List("Laptop chat");

        Is(Enumerable.Range(0, 200).Select(i => Pcs.NewCode()).Distinct().Count() == 200 && Pcs.CleanCode(Pcs.NewCode()) != null, "codes are good and all different");
        string code = Pcs.NewCode();
        Is(new[] { "", null, "1234", "password", code.Substring(1), code + "A", code.Replace(code[0], '0') }.All(c => Pcs.CleanCode(c) == null), "short or mistyped codes are not taken");
        Is(Pcs.CleanAddress(" MY-PC ") == "MY-PC" && Pcs.CleanAddress("http://192.168.1.20/") == "192.168.1.20" && Pcs.CleanAddress("\\\\MY-PC") == "MY-PC" && new[] { "", "a b", "x;y", "-a", "a/b", "a:1" }.All(x => Pcs.CleanAddress(x) == null), "addresses are understood");

        home.Turn();
        bool isClosed; try { new TcpClient("127.0.0.1", pa).Close(); isClosed = false; } catch (SocketException) { isClosed = true; }
        Is(isClosed, "without a code nothing listens");
        Is(Says(() => lap.Add("127.0.0.1")).StartsWith("Make a code"), "asks for a code first");
        home.Code = code; home.Turn(); lap.Code = home.Code.ToLower();
        Is(home.Code == lap.Code && home.Code.Length == 23, "the code can be copied over as shown");
        Is(Says(() => lap.Add("127.0.0.1")).StartsWith("Couldn't reach it"), "a PC that is off says so");

        var seen = new List<byte[]>();
        var tap = new TcpListener(lo, px); tap.Start();
        new Thread(() =>
        {
            while (true)
            {
                TcpClient c; try { c = tap.AcceptTcpClient(); } catch (SocketException) { return; }
                var to = new TcpClient("127.0.0.1", pa);
                foreach (var way in new[] { new[] { c, to }, new[] { to, c } })
                {
                    var w = way; var log = new MemoryStream(); lock (seen) seen.Add(null); int at = seen.Count - 1;
                    new Thread(() =>
                    {
                        var b = new byte[4096];
                        try { for (int n; (n = w[0].GetStream().Read(b, 0, b.Length)) > 0;) { log.Write(b, 0, n); w[1].GetStream().Write(b, 0, n); lock (seen) seen[at] = log.ToArray(); } } catch (Exception) { }
                        try { w[1].Close(); } catch (Exception) { }
                    }) { IsBackground = true }.Start();
                }
            }
        }) { IsBackground = true }.Start();

        string said = Says(() => lap.Add("127.0.0.1"));
        Is(said.StartsWith("Connected to HOME") && Titles(lap) == "HOME:Åsas secret plan" && Titles(home) == "LAPTOP:Laptop chat", "added on one PC, both show each other's chats");
        Is(lap.All.Count == 1 && new Pcs(Path.Combine(a[0], "b.json"), "LAPTOP", lo, pb, pa).All[0].Name == "HOME", "kept for next time, and only once");
        Thread.Sleep(200);
        byte[] asked, all; lock (seen) { asked = seen[0]; all = seen.Where(s => s != null).SelectMany(s => s).ToArray(); }
        string wire = Encoding.UTF8.GetString(all);
        Is(all.Length > 300 && !wire.Contains("secret") && !wire.Contains("chats") && !wire.Contains("HOME") && !wire.Contains(code), "nothing readable passes on the network, nor the code");

        home.Answer = List("Newer");
        Is(Talk(pa, asked, false).Length == 32 && Titles(home) == "LAPTOP:Laptop chat", "a recorded exchange, played again, gets no answer");
        Is(Talk(pa, Encoding.ASCII.GetBytes("GET / HTTP/1.1\r\nHost: x\r\n\r\n"), true).Length == 32, "a stranger gets 32 random bytes and nothing else");
        Is(Talk(pa, new byte[32].Concat(new byte[] { 0x7f, 0xff, 0xff, 0xff }).ToArray(), false).Length == 32, "a huge message is refused");
        var broken = (byte[])asked.Clone(); broken[60] ^= 1;
        Is(Talk(pa, broken, false).Length == 32, "a changed message is refused");
        var clock = Stopwatch.StartNew();
        Is(Talk(pa, new byte[1], false).Length == 32 && clock.Elapsed.TotalSeconds < 9.4, "somebody who just waits is cut off");

        string before = lap.Code; lap.Code = Pcs.NewCode();
        Is(Titles(lap) == "" && Says(() => lap.Add("127.0.0.1")).Contains("code is different") && Titles(lap) == "" && Titles(home) == "LAPTOP:Laptop chat", "another code: no lists either way");
        lap.Code = before;
        lap.Turn();
        Is(Titles(lap) == "HOME:Newer", "the same code again: it connects by itself");
        var self = new Pcs(Path.Combine(a[0], "c.json"), "home", lo, Free(), pa) { Code = code };
        Is(Says(() => self.Add("127.0.0.1")) == "That is this PC" && self.All.Count == 0, "itself is not added");
        lap.Remove(lap.All[0]);
        Is(lap.All.Count == 0 && Titles(lap) == "", "removed is gone");
        home.Code = ""; home.Turn();
        try { new TcpClient("127.0.0.1", pa).Close(); isClosed = false; } catch (SocketException) { isClosed = true; }
        Is(isClosed, "code taken away: it stops listening");

        Func<string, double, object> l1 = (n, at) => new Dictionary<string, object> { { "pc", n }, { "at", at } };
        var merged = Pcs.Merge(new[] { l1("home", 5.0), l1("HOME", 9.0), l1("other", 1.0) });
        Is(merged.Count == 2 && Reader.Num(merged[0], "at") == 9, "a PC connected in two ways shows once");

        int asks = 0; string typed = null;
        var state = new MenuState { Changed = delegate { asks++; }, AddPc = t => typed = t };
        var fresh = new Pcs(Path.Combine(a[0], "d.json"), "NEW", lo, Free(), pa);
        Func<UIElement> menu = () => Menus.MyPcs(state, fresh, null, "", Theme.Current());
        Action<string> press = w => ((UIElement)All(menu()).OfType<TextBlock>().First(t => t.Text == w).Parent).RaiseEvent(new System.Windows.Input.MouseButtonEventArgs(System.Windows.Input.Mouse.PrimaryDevice, 0, System.Windows.Input.MouseButton.Left) { RoutedEvent = UIElement.MouseLeftButtonUpEvent });
        press("Make a code"); string made = fresh.Code; press("New code"); bool isAsked = fresh.Code == made; press("Sure? The old one stops working");
        Is(made != "" && isAsked && fresh.Code != made && All(menu()).OfType<TextBox>().First().Text == fresh.Code, "the menu makes a code, and asks before replacing it");
        press("Connect");
        Is(typed == "", "Connect passes on what was typed");
        tap.Stop();
        Hostile(a[0]);
        Console.WriteLine(bad == 0 ? "all ok" : bad + " failed");
        return bad;
    }
}
