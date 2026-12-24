using System;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Runtime.InteropServices;
using System.Text;
using System.Threading;

/// <summary>Updating in awkward places: odd folder names, locked files, a new version that can't start, and a pretend Claude Code.</summary>
static class LT
{
    [DllImport("kernel32.dll", CharSet = CharSet.Unicode)] static extern int GetShortPathName(string p, StringBuilder s, int n);
    [DllImport("kernel32.dll")] static extern IntPtr GetConsoleWindow();
    static int bad;
    static void Is(bool ok, string n) { Console.WriteLine((ok ? "ok   " : "FAIL ") + n); if (!ok) bad++; }
    static string Try(Action act) { try { act(); return ""; } catch (Exception t) { return t.GetType().Name + ": " + t.Message; } }
    static byte[] Zip(string files)
    {
        string now = "const int Version = " + Update.Version + ";", next = "const int Version = " + (Update.Version + 1) + ";";
        var m = new MemoryStream();
        using (var z = new ZipArchive(m, ZipArchiveMode.Create, true))
            foreach (string f in Directory.GetFiles(files, "*", SearchOption.AllDirectories))
                if (!f.EndsWith(".exe"))
                    using (var w = new StreamWriter(z.CreateEntry("x-main/files/" + f.Substring(files.Length + 1).Replace('\\', '/')).Open(), new UTF8Encoding(false))) w.Write(File.ReadAllText(f).Replace(now, next));
        return m.ToArray();
    }
    static string App(string play, string name)
    {
        string app = Path.Combine(play, name, "app");
        Directory.CreateDirectory(app);
        File.WriteAllText(Path.Combine(app, "ClaudeUsage.exe"), "old"); File.WriteAllText(Path.Combine(app, "Look.cs"), "old");
        return app;
    }

    /// <summary>A copy of this program that, like the overlay itself, opens no window for text: that one would come to the front and take the keyboard from whoever is typing.</summary>
    static void Quiet(string to)
    {
        byte[] all = File.ReadAllBytes(System.Reflection.Assembly.GetExecutingAssembly().Location);
        all[BitConverter.ToInt32(all, 0x3C) + 0x5C] = 2; // The kind of program in its header: 3 is one with a window for text, 2 is one without.
        File.WriteAllBytes(to, all);
    }

    /// <summary>Arguments: the "files" folder of the project, and an empty folder to play in.</summary>
    static int Main(string[] a)
    {
        if (a.Length == 0) { Thread.Sleep(20000); return 0; } // A stand-in for a running program.
        if (a[0] == "--after") { File.WriteAllText(System.Reflection.Assembly.GetExecutingAssembly().Location + ".txt", GetConsoleWindow() == IntPtr.Zero ? "none" : "a window"); Thread.Sleep(6000); return 0; } // A stand-in for the new version.
        string next = Path.Combine(a[1], "next one"); Directory.CreateDirectory(next);
        Quiet(Path.Combine(next, "ClaudeUsage.exe"));
        var ear = new System.Net.Sockets.TcpListener(System.Net.IPAddress.Loopback, 0) { ExclusiveAddressUse = true }; ear.Start();
        int port = ((System.Net.IPEndPoint)ear.LocalEndpoint).Port;
        Update.StartNew(next); Thread.Sleep(1500); ear.Stop();
        Process[] on = Process.GetProcessesByName("ClaudeUsage").Where(p => { try { return p.MainModule.FileName.StartsWith(next, StringComparison.OrdinalIgnoreCase); } catch (Exception) { return false; } }).ToArray();
        string held = Try(() => { var again = new System.Net.Sockets.TcpListener(System.Net.IPAddress.Loopback, port) { ExclusiveAddressUse = true }; again.Start(); again.Stop(); });
        Is(on.Length == 1 && held == "", "a new version does not hold the old one's open port " + held);
        string wrote = Path.Combine(next, "ClaudeUsage.exe.txt"), window = File.Exists(wrote) ? File.ReadAllText(wrote) : "did not start";
        Is(window == "none", "the test itself opens no window that takes the keyboard: " + window);
        byte[] zip = Zip(a[0]);
        string app = App(a[1], "O'Brien & \u0416\u65E5 (x) 100%"), exe = Path.Combine(app, "ClaudeUsage.exe"), old = Path.Combine(app, "ClaudeUsage.old.exe");
        string temp = Path.Combine(a[1], "T'emp & \u0416\u65E5 (x) 100%"); Directory.CreateDirectory(temp);
        Environment.SetEnvironmentVariable("TEMP", temp); Environment.SetEnvironmentVariable("TMP", temp);
        string said = Try(() => Update.Run(app, r => zip));
        Is(said == "" && new FileInfo(exe).Length > 50000, "odd letters in the user name " + said);

        var s = new StringBuilder(500); GetShortPathName(temp, s, 500);
        Console.WriteLine("     short form exists here: " + s.ToString().Contains("~"));
        Environment.SetEnvironmentVariable("TEMP", s.ToString()); Environment.SetEnvironmentVariable("TMP", s.ToString());
        app = App(a[1], "short"); exe = Path.Combine(app, "ClaudeUsage.exe");
        said = Try(() => Update.Run(app, r => zip));
        Is(said == "" && new FileInfo(exe).Length > 50000, "short form of the temp folder " + said);
        Environment.SetEnvironmentVariable("TEMP", temp); Environment.SetEnvironmentVariable("TMP", temp);

        app = App(a[1], "locked"); exe = Path.Combine(app, "ClaudeUsage.exe"); old = Path.Combine(app, "ClaudeUsage.old.exe");
        using (new FileStream(Path.Combine(app, "Look.cs"), FileMode.Open, FileAccess.Read, FileShare.Read)) said = Try(() => Update.Run(app, r => zip));
        Is(said.Contains("in use") && File.ReadAllText(exe) == "old" && !File.Exists(old), "a locked file: says so and the program is the old one still");
        said = Try(() => Update.Run(app, r => zip));
        Is(said == "" && new FileInfo(exe).Length > 50000, "and the next try works " + said);

        // The last update could not start its new version: the old one still runs under its other name.
        app = App(a[1], "again"); exe = Path.Combine(app, "ClaudeUsage.exe"); old = Path.Combine(app, "ClaudeUsage.old.exe");
        File.Copy(System.Reflection.Assembly.GetExecutingAssembly().Location, old);
        using (Process p = Process.Start(new ProcessStartInfo(old) { UseShellExecute = false, CreateNoWindow = true }))
        {
            Thread.Sleep(700);
            said = Try(() => Update.Run(app, r => zip));
            Is(said == "" && new FileInfo(exe).Length > 50000, "a second try while the old one still runs " + said);
            Is(!File.Exists(Path.Combine(app, "ClaudeUsage.new.exe")), "nothing left beside it");
            File.WriteAllText(exe, "blocked");
            Is(Try(() => Update.StartNew(app)).StartsWith("Win32Exception") && Update.PutBack(app) && File.ReadAllBytes(exe).Length == new FileInfo(System.Reflection.Assembly.GetExecutingAssembly().Location).Length && !File.Exists(old) && !Update.PutBack(app), "a new one that can't start: the running old one is put back");
            p.Kill(); p.WaitForExit();
        }
        Is(!Update.HasAnswer && !Update.IsNewer(() => { throw new Trouble("offline"); }) && !Update.HasAnswer && !Update.IsNewer(() => "") && Update.HasAnswer, "knows no answer from nothing new");
        Is(!Directory.GetDirectories(temp).Any(), "cleaned up");

        // Claude Code installed by itself has the same program name. Another name stands in for it here.
        foreach (string at in new[] { "home\\.local\\bin", "WinGet\\Packages\\Anthropic.ClaudeCode_x", "claude-code\\1.0", "AnthropicClaude\\app-1.0" })
        {
            string dir = Path.Combine(a[1], at); Directory.CreateDirectory(dir);
            string fake = Path.Combine(dir, "lt-pretend.exe"); File.Copy(System.Reflection.Assembly.GetExecutingAssembly().Location, fake);
            using (Process p = Process.Start(new ProcessStartInfo(fake) { UseShellExecute = false, CreateNoWindow = true }))
            {
                Thread.Sleep(300);
                Is(Win.IsOn("lt-pretend") == at.StartsWith("AnthropicClaude"), "counts as the Claude app only when it is: " + at);
                bool isStill = Win.IsOn("lt-pretend"); p.Kill(); p.WaitForExit();
                Is(isStill == at.StartsWith("AnthropicClaude") && !Win.IsOn("lt-pretend"), "asked again the same, and no longer once it ended: " + at);
            }
        }
        Console.WriteLine(bad == 0 ? "all ok" : bad + " failed");
        return bad;
    }
}
