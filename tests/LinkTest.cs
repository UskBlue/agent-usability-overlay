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

// Class Link, on 127.0.0.1 only.
static class LT
{
    static int bad;
    static void Is(bool ok, string n) { Console.WriteLine((ok ? "ok   " : "FAIL ") + n); if (!ok) bad++; }
    static string Fails(Action act) { try { act(); return ""; } catch (TargetInvocationException e) { return e.InnerException.GetType().Name; } catch (Exception e) { return e.GetType().Name; } }
    static readonly IPAddress lo = IPAddress.Loopback;
    static int Free() { var l = new TcpListener(lo, 0); l.Start(); int p = ((IPEndPoint)l.LocalEndpoint).Port; l.Stop(); return p; }
    static double Now { get { return (DateTime.UtcNow - new DateTime(1970, 1, 1)).TotalMilliseconds; } }
    static FieldInfo F(string n) { return typeof(Link).GetField(n, BindingFlags.NonPublic | BindingFlags.Instance); }
    static void Call(Link l, string name, params object[] with) { typeof(Link).GetMethod(name, BindingFlags.NonPublic | BindingFlags.Instance).Invoke(l, with); }
    static Link.Net Net(bool self, params string[] peers) { var n = new Link.Net { Self = self ? lo : null }; foreach (string p in peers) n.Peers.Add(new Link.Peer { Name = p, Address = lo }); return n; }
    static string Get(int port, int wait = 3000)
    {
        try { using (var c = new TcpClient("127.0.0.1", port)) { c.ReceiveTimeout = wait; return new StreamReader(c.GetStream()).ReadToEnd(); } }
        catch (Exception e) { return e.GetType().Name; }
    }
    static bool Until(Func<bool> done, double seconds) { var w = Stopwatch.StartNew(); while (w.Elapsed.TotalSeconds < seconds) { if (done()) return true; Thread.Sleep(50); } return done(); }
    static string Dev(string name, string user, string os, string ip, string more = "") { return "{\"HostName\":\"" + name + "\",\"UserID\":" + user + ",\"OS\":\"" + os + "\",\"TailscaleIPs\":[" + (ip == "" ? "" : "\"fd7a::1\",\"" + ip + "\"") + "]" + more + "}"; }
    static string Status(params string[] peers) { return "{\"BackendState\":\"Running\",\"Self\":" + Dev("ME", "11", "windows", "100.64.0.1") + ",\"Peer\":{" + string.Join(",", peers.Select((p, i) => "\"k" + i + "\":" + p)) + "}}"; }
    /// <summary>A pretend PC that does this with whoever connects.</summary>
    static TcpListener Fake(int port, Action<TcpClient> act)
    {
        var l = new TcpListener(lo, port); l.Start(20);
        new Thread(() => { while (true) { TcpClient c; try { c = l.AcceptTcpClient(); } catch (Exception) { return; } new Thread(() => { try { using (c) act(c); } catch (Exception) { } }) { IsBackground = true }.Start(); } }) { IsBackground = true }.Start();
        return l;
    }

    [STAThread]
    static int Main(string[] a)
    {
        string off = Path.Combine(a[0], "link-off");
        if (File.Exists(off)) { File.SetAttributes(off, FileAttributes.Normal); File.Delete(off); }

        // Who is let in.
        var net = Link.Parse(Status(Dev("MINE", "11", "windows", "100.64.0.2"), Dev("PHONE", "11", "iOS", "100.64.0.3"), Dev("OTHER", "12", "windows", "100.64.0.4"),
            Dev("TAGGED", "11", "windows", "100.64.0.5", ",\"Tags\":[\"tag:x\"]"), Dev("SHARED", "99", "windows", "100.64.0.6", ",\"ShareeNode\":true"),
            Dev("ROUTER", "12", "windows", "100.64.0.7", ",\"ExitNodeOption\":true,\"PrimaryRoutes\":[\"192.168.1.0/24\"],\"AllowedIPs\":[\"100.64.0.7/32\",\"192.168.1.0/24\",\"0.0.0.0/0\"]"),
            Dev("MYROUTER", "11", "windows", "100.64.0.8", ",\"AllowedIPs\":[\"100.64.0.8/32\",\"192.168.1.0/24\",\"0.0.0.0/0\"]"), Dev("NOIP", "11", "windows", ""), "null", "5"));
        Is(string.Join(" ", net.Peers.Select(p => p.Name + p.Address)) == "MINE100.64.0.2 MYROUTER100.64.0.8", "only the same person's own Windows PCs, by their own address");
        foreach (string s in new[] { "", "null", "[]", "5", "{}", "{\"BackendState\":\"Stopped\"}", "{\"BackendState\":\"Running\",\"Self\":null}", "{\"BackendState\":\"Running\",\"Self\":{\"UserID\":0},\"Peer\":{\"a\":{\"UserID\":0,\"OS\":\"windows\",\"TailscaleIPs\":[\"100.64.0.2\"]}}}" })
            Is(Link.Parse(s) == null, "no Tailscale in: " + (s.Length > 45 ? s.Substring(0, 45) : s));
        Is(Link.Parse("{\"BackendState\":\"Running\",\"Self\":{\"UserID\":1,\"TailscaleIPs\":5},\"Peer\":[1]}").Peers.Count == 0, "other JSON: nobody");

        var twins = Link.Parse(Status(Dev("LAPTOP", "11", "windows", "100.64.0.2"), Dev("Laptop", "11", "windows", "100.64.0.3"), Dev("", "11", "windows", "100.64.0.4"))).Peers;
        Is(twins.Select(p => p.Name.ToLower()).Distinct().Count() == 3 && twins.All(p => p.Name != ""), "two PCs with one name, and one without a name, are told apart: " + string.Join(" / ", twins.Select(p => p.Name)));

        // Serving.
        int port = Free();
        var home = new Link(() => null, port, off) { Answer = "{\"x\":1}" };
        F("net").SetValue(home, Net(true)); Call(home, "Listen");
        Is(Get(port) == "" || Get(port).EndsWith("Exception"), "a stranger gets nothing");
        F("net").SetValue(home, Net(true, "P"));
        Is(Get(port) == "{\"x\":1}", "an own PC gets the list");
        home.IsOn = false;
        Is(Get(port) != "{\"x\":1}", "switched off: nothing at once");
        home.IsOn = true;

        // One that takes the list very slowly must not keep the others waiting.
        home.Answer = new string('x', 30000000);
        using (var slow = new TcpClient { ReceiveBufferSize = 4096 })
        {
            slow.Connect(lo, port); bool isOver = false;
            new Thread(() => { var b = new byte[200000]; try { while (!isOver && slow.GetStream().Read(b, 0, b.Length) > 0) Thread.Sleep(200); } catch (Exception) { } }) { IsBackground = true }.Start();
            Thread.Sleep(500); home.Answer = "{}";
            var w = Stopwatch.StartNew(); string got = Get(port, 25000); isOver = true;
            Is(got == "{}" && w.Elapsed.TotalSeconds < 10, "a slow reader does not block the rest: " + w.Elapsed.TotalSeconds.ToString("0.0") + " s, " + got.Length);
        }
        // Reset while waiting in line.
        home.Answer = new string('x', 30000000);
        using (var stuck = new TcpClient { ReceiveBufferSize = 4096 })
        {
            stuck.Connect(lo, port); Thread.Sleep(300); home.Answer = "{}";
            for (int i = 0; i < 4; i++) { var c = new TcpClient(); c.Connect(lo, port); c.LingerState = new LingerOption(true, 0); c.Close(); }
            Thread.Sleep(4500);
        }
        Is(Get(port) == "{}", "connections that were reset in line do not end the listener");

        ((TcpListener)F("listener").GetValue(home)).Server.Close(); Thread.Sleep(300);
        Fails(() => Call(home, "Listen"));
        Is(Get(port) == "{}", "a listener that broke is started again");
        Call(home, "StopListening");

        // Asking.
        int p2 = Free();
        var asks = new Link(() => null, p2, off);
        var peer = new Link.Peer { Name = "EVIL", Address = lo };
        byte[] say = null;
        var fake = Fake(p2, c => c.GetStream().Write(say, 0, say.Length));
        var now = Now.ToString("0");
        foreach (string s in new[] { "", "null", "[]", "{", "not json", "5", "{\"chats\":5,\"limits\":\"x\"}", "{\"chats\":[null,5,[],{}],\"limits\":[null,7]}", "{\"chats\":{\"a\":{\"id\":\"1\"}}}",
            "{\"pc\":\"FAKE\",\"at\":1e300,\"limitsAt\":" + now + ",\"limits\":[{\"kind\":\"five_hour\",\"percentUsed\":1e308,\"resetsAt\":\"9999-12-31T23:59:59Z\"}],\"chats\":[{\"id\":\"q\",\"title\":\"t\",\"lastAt\":" + now + ",\"tokens\":1e308,\"windowTokens\":-1e308}]}",
            string.Concat(Enumerable.Repeat("[", 50000)), "{\"chats\":[" + string.Join(",", Enumerable.Repeat("{\"id\":null,\"title\":5,\"lastAt\":\"x\"}", 2000)) + "]}", new string(' ', 3000000), "{\"chats\":[{\"id\":\"old\",\"title\":\"From an old version\",\"lastAt\":" + now + ",\"tokens\":5}]}" })
        {
            say = Encoding.UTF8.GetBytes(s);
            Fails(() => Call(asks, "Ask", peer));
            string how = Fails(() => { var shot = new Reader { Link = asks }.Read(); shot.Show(null, null); Draw.Panel(shot, Theme.Current(), new PanelState()).Measure(new Size(9999, 99999)); if (shot.Pcs.ContainsKey("FAKE")) throw new Exception(); });
            Is(how == "", "does no harm: " + (s.Length > 60 ? s.Substring(0, 60) : s) + how);
        }
        var seen = new Reader { Link = asks }.Read();
        Is(seen.OldPcs.Contains("EVIL") && seen.Chats.Any(c => c.Pc == "EVIL"), "an old version is shown, and said to count too low");
        asks.IsOn = false; Call(asks, "Ask", peer);
        Is(asks.Others(Now).Count == 0, "switched off: lists are gone and none comes in");
        asks.IsOn = true; fake.Stop();

        // One that sends a byte now and then, for ever.
        int p3 = Free();
        var drip = Fake(p3, c => { while (true) { c.GetStream().WriteByte(32); Thread.Sleep(500); } });
        var held = new Link(() => null, p3, off);
        var asking = new Thread(() => Fails(() => Call(held, "Ask", peer))) { IsBackground = true }; asking.Start();
        Is(asking.Join(12000), "a PC that never finishes is given up"); drip.Stop();

        // Tailscale stops making sense while running: nobody is known any more.
        int p4 = Free(), n = 0;
        var odd = new Link(() => { if (n++ == 0) return Net(true, "P"); throw new InvalidOperationException(); }, p4, off) { Answer = "{\"list\":1}" };
        odd.Start();
        Is(Until(() => odd.Found.Count == 1 && Get(p4) == "{\"list\":1}", 3), "running: answers");
        odd.IsOn = false; Thread.Sleep(6000); odd.IsOn = true;
        Is(Until(() => n >= 2, 12) && Until(() => odd.Found.Count == 0, 2), "Tailscale's answer makes no sense: nobody is let in, found " + odd.Found.Count);
        odd.IsOn = false;

        // A switch that can't be changed.
        File.SetAttributes(off, FileAttributes.ReadOnly);
        var state = new MenuState();
        string press = Fails(() => ((UIElement)All(Menus.MyPcs(state, new Pcs("", "ME", lo, 0, 0), odd, "", Theme.Current())).OfType<System.Windows.Controls.TextBlock>().First(t => t.Text == "Off").Parent).RaiseEvent(new System.Windows.Input.MouseButtonEventArgs(System.Windows.Input.Mouse.PrimaryDevice, 0, System.Windows.Input.MouseButton.Left) { RoutedEvent = UIElement.MouseLeftButtonUpEvent }));
        Is(press == "" && !odd.IsOn, "a switch file that can't be deleted: " + press);
        File.SetAttributes(off, FileAttributes.Normal); File.Delete(off);

        // Both ways at once.
        Func<string, double, string, object> l1 = (pc, at, title) => new Dictionary<string, object> { { "pc", pc }, { "at", at }, { "chats", new object[] { new Dictionary<string, object> { { "id", "1" }, { "title", title } } } } };
        double t0 = Now;
        string one = Reader.Str(Pcs.Merge(new[] { l1("Laptop", t0, "a"), l1("LAPTOP", t0 - 9, "b") })[0], "pc"), two = Reader.Str(Pcs.Merge(new[] { l1("Laptop", t0 - 9, "a"), l1("LAPTOP", t0, "b") })[0], "pc");
        Is(one == two, "a PC connected in two ways keeps one name: " + one + " " + two);
        var order = Pcs.Merge(new[] { l1("LONG-NAME-OF-THIS-PC", t0 - 3600000, "stale"), l1("LONG-NAME-OF-TH", t0, "new") });
        Is(Reader.Str(order[0], "pc") == "LONG-NAME-OF-TH", "an hour-old list does not go before a new one of the same chats");

        // My PCs, kept safely.
        string file = Path.Combine(a[0], "keep.json"), code = Pcs.NewCode();
        if (File.Exists(file)) File.Delete(file);
        var keep = new Pcs(file, "ME", lo, 0, 0) { Code = code };
        using (new FileStream(file, FileMode.Open, FileAccess.Read, FileShare.Read)) keep.Code = Pcs.NewCode();
        Is(new Pcs(file, "ME", lo, 0, 0).Code != "", "pcs.json that is held by another program stays whole");
        keep.Code = Pcs.NewCode();
        Is(new Pcs(file, "ME", lo, 0, 0).Code == keep.Code && !File.Exists(file + ".new"), "and is written once it is free, with nothing half done beside it");

        // The real Tailscale is only looked at.
        var clock = Stopwatch.StartNew(); Link.Net real = null; string fail = Fails(() => real = Link.FromTailscale());
        Console.WriteLine("     real Tailscale: " + (fail != "" ? fail : real == null ? "off or not there" : "running, own address " + (real.Self != null) + ", PCs found " + real.Peers.Count) + ", " + clock.ElapsedMilliseconds + " ms");
        Console.WriteLine(bad == 0 ? "all ok" : bad + " failed");
        return bad;
    }
    static IEnumerable<DependencyObject> All(DependencyObject o) { yield return o; foreach (object c in LogicalTreeHelper.GetChildren(o)) if (c is DependencyObject) foreach (var x in All((DependencyObject)c)) yield return x; }
}
