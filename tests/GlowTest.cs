using System;
using System.Collections.Generic;
using System.Linq;
using System.Windows;
using System.Windows.Controls;
using System.Windows.Media;
using System.Windows.Media.Imaging;
using System.Windows.Shapes;
using System.Windows.Threading;

/// <summary>The light behind the usage ring: there while a chat is at work, faint, and never moving.</summary>
static class GlowT
{
    static int bad;
    static void Is(bool ok, string n) { Console.WriteLine((ok ? "ok   " : "FAIL ") + n); if (!ok) bad++; }
    static void Wait(int ms) { var f = new DispatcherFrame(); var t = new DispatcherTimer { Interval = TimeSpan.FromMilliseconds(ms) }; t.Tick += delegate { t.Stop(); f.Continue = false; }; t.Start(); Dispatcher.PushFrame(f); }
    static IEnumerable<DependencyObject> All(DependencyObject o) { yield return o; foreach (object c in LogicalTreeHelper.GetChildren(o)) if (c is DependencyObject) foreach (var x in All((DependencyObject)c)) yield return x; }
    static bool Moves(DependencyObject o) { return All(o).OfType<UIElement>().Any(e => e.HasAnimatedProperties); }
    static List<Ellipse> Lights(DependencyObject o) { return All(o).OfType<Ellipse>().Where(e => e.Fill is RadialGradientBrush).ToList(); }

    static Border Pill(bool isBusy, string pc = null)
    {
        var shot = new Snapshot();
        shot.Chats.Add(new Chat { Id = "a", Title = "Made up", Color = "#4C8DF6", Percent = 22, IsOpen = true, LastAt = DateTime.UtcNow });
        shot.Chats.Add(new Chat { Id = "b", Title = "Made up too", Color = "#3FAF6C", Percent = 9, IsBusy = isBusy, Pc = pc, LastAt = DateTime.UtcNow });
        return Draw.Pill(shot, Theme.Current(), false, false);
    }

    static byte[] Shot(FrameworkElement e)
    {
        var image = new RenderTargetBitmap((int)Math.Ceiling(e.ActualWidth), (int)Math.Ceiling(e.ActualHeight), 96, 96, PixelFormats.Pbgra32);
        image.Render(e);
        var all = new byte[image.PixelWidth * image.PixelHeight * 4];
        image.CopyPixels(all, image.PixelWidth * 4, 0);
        return all;
    }

    [STAThread]
    static int Main()
    {
        // Far off the screen, but shown: the light used to start moving only once it could be seen.
        var win = new Window { Left = -30000, Top = -30000, Width = 200, Height = 60, WindowStyle = WindowStyle.None, ShowInTaskbar = false, ShowActivated = false };
        Border busy = Pill(true);
        win.Content = busy;
        win.Show();
        Wait(300);
        Is(busy.IsVisible && Lights(busy).Count == 1, "a chat at work: one light behind the ring");
        Is(!Moves(busy), "nothing in the button moves by itself");
        Ellipse light = Lights(busy).FirstOrDefault();
        double before = light == null ? -1 : light.Opacity;
        byte[] first = Shot(busy);
        bool isSame = true;
        for (int i = 0; i < 5; i++) { Wait(300); isSame &= light != null && light.Opacity == before && Shot(busy).SequenceEqual(first); }
        Is(isSame, "it looks the same all along");
        Is(before > 0.1 && before < 0.6, "it is faint: " + before);
        Is(light != null && light.Fill.IsFrozen, "its color can't change either");

        Border idle = Pill(false);
        win.Content = idle;
        Wait(100);
        Is(Lights(idle).Count == 0 && !Moves(idle), "no chat at work: no light");
        Is(!Shot(idle).SequenceEqual(first), "and that can be seen");
        Is(Lights(Pill(true, "OtherPC")).Count == 0, "a chat at work on another PC: no light, as before");
        win.Close();
        return bad;
    }
}
