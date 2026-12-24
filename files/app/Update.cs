// Gets the newest version of these buttons from their own GitHub project, when the person presses Sync.
using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Net;
using System.Text.RegularExpressions;

static class Update
{
    /// <summary>Raised by one with each version put on GitHub. Only a higher number replaces what is installed.</summary>
    public const int Version = 21;
    public const string Home = "https://github.com/UskBlue/claude-usability-overlay";
    const string Exe = "ClaudeUsage.exe", OldExe = "ClaudeUsage.old.exe", FreshExe = "ClaudeUsage.new.exe";
    const int MostText = 200 * 1024;

    /// <summary>True for the link of the buttons themselves, which never lands in a chat's folder.</summary>
    public static bool IsHome(string url)
    {
        string[] mine = Sync.Parse(Home), other = Sync.Parse(url);
        return other != null && string.Equals(string.Join("/", mine), string.Join("/", other), StringComparison.OrdinalIgnoreCase);
    }

    /// <summary>True for any branch of the overlay's own project.</summary>
    public static bool IsOurs(string url)
    {
        string[] mine = Sync.Parse(Home), other = Sync.Parse(url);
        return other != null && string.Equals(mine[0] + "/" + mine[1], other[0] + "/" + other[1], StringComparison.OrdinalIgnoreCase);
    }

    /// <summary>The version in the text of an Update.cs; 0 when there is none.</summary>
    static int Number(string source)
    {
        Match m = Regex.Match(source, "const int Version = (\\d{1,6});");
        return m.Success ? int.Parse(m.Groups[1].Value) : 0;
    }

    /// <summary>Whether GitHub has answered since the start.</summary>
    public static volatile bool HasAnswer;

    /// <summary>True when the text read has a higher version than this one. Never throws: no answer means nothing newer.</summary>
    public static bool IsNewer(Func<string> read)
    {
        try
        {
            string source = read();
            HasAnswer = true;
            return source != null && source.Length <= MostText && Number(source) > Version;
        }
        catch (Exception) { return false; }
    }

    /// <summary>The Update.cs that is on GitHub now, without the rest of the project.</summary>
    public static string ReadPublished()
    {
        ServicePointManager.SecurityProtocol |= SecurityProtocolType.Tls12;
        string[] repo = Sync.Parse(Home);
        var ask = (HttpWebRequest)WebRequest.Create("https://raw.githubusercontent.com/" + repo[0] + "/" + repo[1] + "/HEAD/files/app/Update.cs");
        ask.UserAgent = "sync-button";
        ask.Timeout = 15000;
        ask.ReadWriteTimeout = 15000;
        ask.Headers["Cache-Control"] = "no-cache";
        try
        {
            using (WebResponse answer = ask.GetResponse())
            using (Stream s = answer.GetResponseStream())
            {
                var text = new byte[MostText];
                int got = 0;
                for (int n; got < text.Length && (n = s.Read(text, got, text.Length - got)) > 0;) got += n;
                return System.Text.Encoding.UTF8.GetString(text, 0, got);
            }
        }
        catch (WebException) { throw new Trouble("Couldn't reach GitHub"); }
        catch (IOException) { throw new Trouble("The download was cut off"); }
    }

    /// <summary>Builds and puts in place a newer version. False when this one is the newest.</summary>
    public static bool Run(string appFolder, Func<string[], byte[]> download)
    {
        var files = new Dictionary<string, byte[]>(StringComparer.OrdinalIgnoreCase);
        try
        {
            using (var zip = new ZipArchive(new MemoryStream(download(Sync.Parse(Home))), ZipArchiveMode.Read))
                foreach (ZipArchiveEntry e in zip.Entries)
                {
                    int cut = e.FullName.IndexOf("/files/", StringComparison.Ordinal);
                    if (cut > 0 && cut == e.FullName.IndexOf('/') && !e.FullName.EndsWith("/")) files[e.FullName.Substring(cut + 7)] = SavePoint.Bytes(e);
                }
        }
        catch (InvalidDataException) { throw new Trouble("The download was broken. Nothing was changed"); }
        byte[] source;
        if (Number(files.TryGetValue("app/Update.cs", out source) ? System.Text.Encoding.UTF8.GetString(source) : "") <= Version) return false;

        string work = Path.Combine(Path.GetTempPath(), "claude-overlay-" + Guid.NewGuid().ToString("N"));
        try
        {
            foreach (var pair in files)
            {
                string to = SavePoint.Inside(work + "\\", pair.Key);
                if (to == null) throw new Trouble("The download was broken. Nothing was changed");
                Directory.CreateDirectory(Path.GetDirectoryName(to));
                File.WriteAllBytes(to, pair.Value);
            }
            string built = Path.Combine(work, "app");
            Build(built);
            if (!File.Exists(Path.Combine(built, Exe))) throw new Trouble("The new version didn't build. Nothing was changed");
            // Where Install put the mod too, it moves along with the buttons.
            string mod = Path.Combine(Path.GetDirectoryName(appFolder.TrimEnd('\\')), "mod");
            if (Directory.Exists(Path.Combine(mod, "usage-button-feed"))) Copy(Path.Combine(work, "mod"), mod);
            Replace(built, appFolder); // Last: if anything before it fails, the next try does it all again.
            return true;
        }
        catch (IOException) { throw new Trouble("Some files were in use. Try again"); }
        catch (UnauthorizedAccessException) { throw new Trouble("Windows didn't let me replace the overlay"); }
        finally { Clear(work); }
    }

    /// <summary>The virus scanner may still look at the new program for a moment.</summary>
    static void Clear(string work)
    {
        for (int turn = 0; turn < 10 && Directory.Exists(work); turn++)
        {
            try { Directory.Delete(work, true); return; } catch (IOException) { } catch (UnauthorizedAccessException) { }
            System.Threading.Thread.Sleep(200);
        }
    }

    static void Build(string folder)
    {
        var how = new ProcessStartInfo(Path.Combine(Environment.SystemDirectory, "WindowsPowerShell\\v1.0\\powershell.exe"), "-NoProfile -ExecutionPolicy Bypass -File \"" + Path.Combine(folder, "build.ps1") + "\"") { UseShellExecute = false, CreateNoWindow = true };
        using (Process p = Process.Start(how))
            if (!p.WaitForExit(60000)) { p.Kill(); throw new Trouble("The new version took too long to build. Nothing was changed"); }
    }

    /// <summary>A running program can be renamed but not overwritten, so the old one steps aside until the new one starts.</summary>
    static void Replace(string from, string to)
    {
        string exe = Path.Combine(to, Exe), old = Path.Combine(to, OldExe), fresh = Path.Combine(to, FreshExe);
        foreach (string f in Directory.GetFiles(from).Where(f => Path.GetFileName(f) != Exe)) File.Copy(f, Path.Combine(to, Path.GetFileName(f)), true);
        // On the disk in full first, so a power cut or a full disk can't leave half a program under the real name.
        byte[] all = File.ReadAllBytes(Path.Combine(from, Exe));
        using (var f = new FileStream(fresh, FileMode.Create)) { f.Write(all, 0, all.Length); f.Flush(true); }
        bool isOldOn = false; // The old one still runs under its other name when the last new one could not start.
        try { File.Delete(old); } catch (IOException) { isOldOn = true; } catch (UnauthorizedAccessException) { isOldOn = true; }
        if (isOldOn) File.Delete(exe); else if (File.Exists(exe)) File.Move(exe, old);
        try { File.Move(fresh, exe); }
        catch (Exception) { if (File.Exists(old) && !File.Exists(exe)) File.Move(old, exe); throw; }
    }

    /// <summary>Puts the old program back when the new one can't start. False when that did not work either.</summary>
    public static bool PutBack(string appFolder)
    {
        string exe = Path.Combine(appFolder, Exe), old = Path.Combine(appFolder, OldExe);
        try
        {
            if (!File.Exists(old)) return false;
            File.Delete(exe);
            File.Move(old, exe);
            return true;
        }
        catch (IOException) { return false; }
        catch (UnauthorizedAccessException) { return false; }
    }

    static void Copy(string from, string to)
    {
        foreach (string f in Directory.GetFiles(from, "*", SearchOption.AllDirectories))
        {
            string at = Path.Combine(to, f.Substring(from.Length + 1));
            Directory.CreateDirectory(Path.GetDirectoryName(at));
            File.Copy(f, at, true);
        }
    }

    /// <summary>Through the shell, as a program started directly inherits this one's open ports, and My PCs could then never listen again.</summary>
    public static void StartNew(string appFolder) { Process.Start(new ProcessStartInfo(Path.Combine(appFolder, Exe), "--after " + Process.GetCurrentProcess().Id) { UseShellExecute = true, WorkingDirectory = appFolder }); }

    /// <summary>The new version waits here for the old one to end, then clears it away.</summary>
    public static void After(string id, string appFolder)
    {
        int n;
        if (int.TryParse(id, out n))
            try { using (Process old = Process.GetProcessById(n)) old.WaitForExit(15000); }
            catch (ArgumentException) { } // Ended already.
            catch (InvalidOperationException) { }
            catch (System.ComponentModel.Win32Exception) { }
        try { File.Delete(Path.Combine(appFolder, OldExe)); } catch (IOException) { } catch (UnauthorizedAccessException) { }
    }
}
