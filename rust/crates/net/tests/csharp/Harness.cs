using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Net;
using System.Net.Sockets;
using System.Reflection;
using System.Text;
using System.Threading;
using System.Web.Script.Serialization;

// The original classes, unchanged, worked by the lines tests/interop.rs sends. Every word is base64 of UTF-8, and so is each answer.
static class Harness
{
    const BindingFlags Hidden = BindingFlags.NonPublic | BindingFlags.Instance | BindingFlags.Static;
    static readonly JavaScriptSerializer json = new JavaScriptSerializer { MaxJsonLength = 1024 * 1024 };
    static double Now { get { return (DateTime.UtcNow - new DateTime(1970, 1, 1)).TotalMilliseconds; } }
    static object Call(Type t, object on, string name, params object[] with) { return t.GetMethod(name, Hidden).Invoke(on, with); }
    static string Hex(byte[] b) { return BitConverter.ToString(b).Replace("-", "").ToLowerInvariant(); }
    static byte[] Bytes(string hex) { return Enumerable.Range(0, hex.Length / 2).Select(i => Convert.ToByte(hex.Substring(i * 2, 2), 16)).ToArray(); }

    static Pcs pcs; static Link link; static Link.Peer peer;

    static string Do(string[] a)
    {
        switch (a[0])
        {
            case "pcs": pcs = new Pcs(a[1], a[2], IPAddress.Loopback, int.Parse(a[3]), int.Parse(a[4])); return "";
            case "code": pcs.Code = a[1]; return pcs.Code;
            case "answer": pcs.Answer = a[1]; return "";
            case "turn": pcs.Turn(); return "";
            case "stop": pcs.Stop(); return "";
            case "add": return pcs.Add(a[1]);
            case "all": return string.Join(",", pcs.All.Select(p => p.Address + "=" + p.Name));
            case "others": return json.Serialize(pcs.Others(Now));
            case "link":
                link = new Link(() => null, int.Parse(a[1]), a[2]); peer = new Link.Peer { Name = a[3], Address = IPAddress.Loopback };
                var net = new Link.Net { Self = IPAddress.Loopback }; net.Peers.Add(peer);
                typeof(Link).GetField("net", Hidden).SetValue(link, net); return "";
            case "linkListen": Call(typeof(Link), link, "Listen"); return "";
            case "linkStop": Call(typeof(Link), link, "StopListening"); return "";
            case "linkAnswer": link.Answer = a[1]; return "";
            case "linkAsk": Call(typeof(Link), link, "Ask", peer); return "";
            case "linkOthers": return json.Serialize(link.Others(Now));
            case "linkParse": var n = Link.Parse(a[1]); return n == null ? "null" : n.Self + "|" + string.Join("|", n.Peers.Select(p => p.Name + "=" + p.Address));
            case "merge": return json.Serialize(Pcs.Merge((IEnumerable<object>)json.DeserializeObject(a[1])));
            case "json": return json.Serialize(json.DeserializeObject(a[1]));
            case "seal": return Hex((byte[])Call(typeof(Pcs), null, "Seal", a[1], a[2], Bytes(a[3]), a[4]));
            case "open": return (string)Call(typeof(Pcs), null, "Open", a[1], a[2], Bytes(a[3]), Bytes(a[4])) ?? "null";
            case "cleanCode": return Pcs.CleanCode(a[1]) ?? "null";
            case "cleanAddress": return Pcs.CleanAddress(a[1]) ?? "null";
            case "repo": var r = Sync.Parse(a[1]); return r == null ? "null" : string.Join("|", r);
            case "number": return Call(typeof(Update), null, "Number", a[1]).ToString();
        }
        throw new Exception("what is " + a[0]);
    }

    static int Main(string[] args)
    {
        // Started as a new version of the overlay would be: tells how, and ends.
        if (args.Length > 0) { File.WriteAllText(Path.Combine(AppDomain.CurrentDomain.BaseDirectory, "started.txt"), string.Join(" ", args) + "|" + Environment.CurrentDirectory); return 0; }
        for (string line; (line = Console.In.ReadLine()) != null;)
        {
            string say;
            try { say = "ok " + Do(line.Split(' ').Select(w => Encoding.UTF8.GetString(Convert.FromBase64String(w))).ToArray()); }
            catch (Exception e) { while (e is TargetInvocationException) e = e.InnerException; say = (e is Trouble ? "trouble " + e.Message : "error " + e.GetType().Name + " " + e.Message); }
            Console.Out.WriteLine(Convert.ToBase64String(Encoding.UTF8.GetBytes(say)));
        }
        return 0;
    }
}
