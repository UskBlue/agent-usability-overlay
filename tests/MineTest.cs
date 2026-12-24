using System; using System.IO; using System.Linq; using System.Text; using System.Collections.Generic; using System.Windows; using System.Windows.Controls; using System.Windows.Media; using System.Windows.Media.Imaging; using System.Runtime.InteropServices; using System.Windows.Input;
static class MineT {
 static int bad; static void Is(bool ok,string n){Console.WriteLine((ok?"ok   ":"FAIL ")+n);if(!ok)bad++;}
 [DllImport("user32.dll")] static extern int ToUnicodeEx(uint vk,uint sc,byte[] st,StringBuilder b,int n,uint f,IntPtr l);
 [DllImport("user32.dll",CharSet=CharSet.Unicode)] static extern IntPtr LoadKeyboardLayout(string id,uint f);
 static Brush B(string h){return Draw.Of(h);}
 public static Theme Th(bool dark){return dark?new Theme{Back=B("#262626"),Raised=B("#333333"),Line=B("#3D3D3D"),Text=B("#ECECEC"),Dim=B("#A0A0A0")}:new Theme{Back=B("#FFFFFF"),Raised=B("#EFEFEC"),Line=B("#DDDDD8"),Text=B("#1F1F1E"),Dim=B("#6B6B68")};}
 static void Pic(UIElement e,string p,string back){var h=new Border{Child=e,Padding=new Thickness(12),Background=B(back)};h.Measure(new Size(double.PositiveInfinity,double.PositiveInfinity));h.Arrange(new Rect(h.DesiredSize));h.UpdateLayout();var i=new RenderTargetBitmap((int)h.ActualWidth,(int)h.ActualHeight,96,96,PixelFormats.Pbgra32);i.Render(h);var g=new PngBitmapEncoder();g.Frames.Add(BitmapFrame.Create(i));using(var f=File.Create(p))g.Save(f);Console.WriteLine(p+" "+(int)h.ActualWidth+"x"+(int)h.ActualHeight);}
 [STAThread] static int Main(string[] a){
  string dir=a[0]; Directory.CreateDirectory(dir); foreach(var f in Directory.GetFiles(dir,"*.json*"))File.Delete(f);
  string cf=Path.Combine(dir,"choices.json");
  Action fill=()=>{ foreach(var f in Directory.GetFiles(dir,"choices.json*"))File.Delete(f); var c=new Choices(cf);c.Own.Add(new OwnButton{Name="Explain",Icon="x",Text="t"});c.Save();c.Level="Deep";c.Save();};
  fill(); string whole=File.ReadAllText(cf);
  File.WriteAllText(cf,whole.Substring(0,60)); Is(new Choices(cf).Own.Count==1,"cut-off choices.json: buttons still there");
  fill(); File.WriteAllText(cf,""); var e1=new Choices(cf); Is(e1.Own.Count==1,"empty choices.json: buttons still there"); e1.Save(); Is(new Choices(cf).Own.Count==1,"and after the next change");
  fill(); using(new FileStream(cf,FileMode.Open,FileAccess.ReadWrite,FileShare.None)) { var l=new Choices(cf); Is(l.Own.Count==1,"locked at the start: buttons still there"); l.Save(); } Is(new Choices(cf).Own.Count==1,"and the file is whole after");
  fill(); var t=new System.Threading.Thread(()=>{using(new FileStream(cf,FileMode.Open,FileAccess.ReadWrite,FileShare.None))System.Threading.Thread.Sleep(250);}); t.Start(); System.Threading.Thread.Sleep(50); Is(new Choices(cf).Level=="Deep","locked for a moment: newest choices read"); t.Join();
  foreach(string junk in new[]{"null","[]","5","{\"own\":5,\"styles\":\"x\",\"keys\":[1],\"count\":7}","{\"own\":[1,null,{\"name\":3}],\"keys\":{\"Sync\":5}}"}){File.Delete(cf+".old");File.WriteAllText(cf,junk);try{var j=new Choices(cf);Is(j.Count=="50"&&j.Keys.Chosen.Count==9,"odd file "+junk);}catch(Exception x){Is(false,junk+" "+x.GetType().Name);}}
  string sf=Path.Combine(dir,"sync.json"),shop=Path.Combine(dir,"Shop");Directory.CreateDirectory(shop);
  var s=new Sync(sf);s.SetUrl(shop,"https://github.com/me/shop");s.SetUrl(dir,"https://github.com/me/two");File.WriteAllText(sf,"{\"C:");Is(new Sync(sf).UrlFor(shop)!="","cut-off sync.json: link still there");
  string pf=Path.Combine(dir,"pcs.json");var p=new Pcs(pf,"A",System.Net.IPAddress.Loopback,0,0);string code=Pcs.NewCode();p.Code=code;File.WriteAllText(pf,whole.Substring(0,9));
  Console.WriteLine("     cut-off pcs.json, first save only: code kept = "+(new Pcs(pf,"A",System.Net.IPAddress.Loopback,0,0).Code!=""));
  foreach(string folder in new[]{"ssh://pc/home/x","/home/x","\\\\wsl$\\x\\y","a|b"})try{new Sync("").UrlFor(folder);Console.WriteLine("     UrlFor fine: "+folder);}catch(Exception x){Console.WriteLine("     UrlFor "+folder+": "+x.GetType().Name);}
  // which first keys type a sign, by layout (test-only lookup, KLF_NOTELLSHELL)
  IntPtr sv=GetKeyboardLayout(0);
  Is(Keys.IsTyping(new uint[]{3,0x45},sv)&&Keys.IsTyping(new uint[]{3,0x32},sv)&&!Keys.IsTyping(new uint[]{3,0x47},sv)&&!Keys.IsTyping(new uint[]{6,0x45},sv),"Swedish: AltGr+E and 2 type signs, G does not, Ctrl+Shift+E does not");
  Is(Keys.Actions.All(k=>!Keys.IsTyping(Keys.Parse(new Keys(null).Chosen[k]),sv)),"Swedish: all first keys are free");
  var many=new Snapshot();for(int i=0;i<40;i++)many.Chats.Add(new Chat{Id=""+i,Title="Chat "+i,Color="#4C8DF6"});
  var st=new PanelState{Unfolded={"|?"}}; Func<ScrollViewer> draw=()=>{var u=Draw.Panel(many,Th(true),st);u.Measure(new Size(9999,9999));u.Arrange(new Rect(u.DesiredSize));u.UpdateLayout();return Find(u);};
  var v=draw();v.ScrollToVerticalOffset(120);v.UpdateLayout();v.Dispatcher.Invoke(System.Windows.Threading.DispatcherPriority.ApplicationIdle,(Action)delegate{});v=draw();v.Dispatcher.Invoke(System.Windows.Threading.DispatcherPriority.ApplicationIdle,(Action)delegate{});
  Is(v.VerticalOffset==120&&st.Scrolled==120,"usage list stays where it was scrolled: "+v.VerticalOffset);
  return Pics(a,dir);
 }
 [DllImport("user32.dll")] static extern IntPtr GetKeyboardLayout(uint t);
 static ScrollViewer Find(DependencyObject o){if(o is ScrollViewer)return (ScrollViewer)o;for(int i=0;i<VisualTreeHelper.GetChildrenCount(o);i++){var r=Find(VisualTreeHelper.GetChild(o,i));if(r!=null)return r;}return null;}
 static int Pics(string[] a,string dir){
  string W="WWWWWWWWWWWWWWWWWW", L=string.Concat(Enumerable.Repeat("A very long chat name that goes on ",6));
  foreach(bool dark in new[]{true,false}){ var th=Th(dark);
   var wrap=new WrapPanel{Width=1500}; Action<UIElement> add=u=>wrap.Children.Add(new Border{Child=u,Margin=new Thickness(0,0,14,14),VerticalAlignment=VerticalAlignment.Top});
   var chat=new Chat{Id="a",Title=L,Color="#3FAF6C",Folder="C:\\"+string.Concat(Enumerable.Repeat("Longfolder",8)),IsOpen=true,Percent=9};
   var c=new Choices(""); for(int i=0;i<12;i++)c.Own.Add(new OwnButton{Name=i%2==0?W:"Explain",Icon=Menus.Glyphs[i%10],Text=string.Concat(Enumerable.Repeat("Explain this ",100))});
   foreach(string k in Keys.Actions)c.Keys.Taken.Add(k); c.Keys.Typing.Add("Save point");
   add(Menus.Mine(new MenuState{Choices=c},chat,th)); add(Menus.Mine(new MenuState{Choices=c,IsOnKeys=true},chat,th));
   add(Menus.Mine(new MenuState{Choices=new Choices(""),IsOnKeys=true},chat,th));
   add(Menus.Mine(new MenuState{Choices=c,Editing=c.Own[0],Draft=c.Own[0]},chat,th)); add(Menus.Mine(new MenuState{Choices=new Choices("")},null,th));
   add(Menus.New(new MenuState{Choices=c},chat,th)); add(Menus.Walk(new MenuState{Choices=c},chat,true,new List<Idea>{new Idea{Walk="w",Name="n",What="x",Page="",Number=1}},th));
   add(Menus.SyncMenu(new MenuState{Choices=c,HasNew=true,SyncedFolder=chat.Folder,SyncWords=L,Synced=new Sync.Outcome{Kept={L,"b"},Unsafe={L}}},chat,new Sync(""),th));
   add(Menus.Saves(new MenuState(),chat,th));
   var c2=new Chat{Title="Nr 2",Color="#D1A12A"}; var c3=new Chat{Title="Nr 3",Color="#4C8DF6"};
   add(Menus.Logistics(new List<FileUse>{new FileUse{Path="C:\\x\\"+L+".txt",At=DateTime.UtcNow,Chats={chat,c2,c3}},new FileUse{Path="C:\\"+L+"\\a.txt",At=DateTime.UtcNow.AddHours(-23),Chats={chat}}},th));
   add(Menus.MyPcs(new MenuState{IsOnPcs=true,Choices=c,PcWords=L},new Pcs("",W+W,System.Net.IPAddress.Loopback,0,0),null,"192.168.111.200 or 192.168.222.200",th));
   var shot=new Snapshot{LimitsAt=DateTime.UtcNow}; shot.Limits.Add(new Limit{Kind="five_hour",Percent=62,ResetsAt=DateTime.UtcNow.AddHours(2)});shot.Limits.Add(new Limit{Kind="seven_day",Percent=92,ResetsAt=DateTime.UtcNow.AddDays(3)});
   foreach(string col in new[]{"#D1A12A","#4C8DF6","#3FAF6C","#E0609B"})shot.Chats.Add(new Chat{Id=col,AppId="x",Title=L,Color=col,Percent=100,Tokens=999400000,TotalTokens=99999000000,WindowTokens=1,Doing={L},IsWaiting=col=="#D1A12A"});
   add(Draw.Panel(shot,th,new PanelState{Unfolded={"|?"}}));
   Pic(wrap,Path.Combine(dir,dark?"dark.png":"light.png"),dark?"#1B1B1B":"#F0F0EC");
   var many=new Snapshot();for(int i=0;i<40;i++)many.Chats.Add(new Chat{Id=""+i,Title="Chat "+i,Color="#4C8DF6",Doing={"x"}});
   var pan=Draw.Panel(many,th,new PanelState{Unfolded={"|?"}});pan.Measure(new Size(9999,99999));Console.WriteLine("     usage panel with 40 chats, all shown: "+pan.DesiredSize.Height+" high");
  }
  Console.WriteLine(bad==0?"all ok":bad+" failed");return bad;}
}
