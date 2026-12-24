using System;using System.Collections.Generic;using System.IO;using System.Linq;using System.Reflection;using System.Security.AccessControl;using System.Web.Script.Serialization;
static class NT{
 static int bad;static string b=AppDomain.CurrentDomain.BaseDirectory,home,proj,store;
 static void Is(bool ok,string n){Console.WriteLine((ok?"ok   ":"FAIL ")+n);if(!ok)bad++;}
 static void Set(object o,string f,object v){o.GetType().GetField(f,BindingFlags.Instance|BindingFlags.NonPublic).SetValue(o,v);}
 static Reader New(){var r=new Reader();Set(r,"home",home);Set(r,"local",Path.Combine(home,"local"));return r;}
 static string T(double min){return DateTime.UtcNow.AddMinutes(min).ToString("yyyy-MM-ddTHH:mm:ss.fffZ");}
 static double Ms(double min){return Math.Round((DateTime.UtcNow.AddMinutes(min)-new DateTime(1970,1,1)).TotalMilliseconds);}
 static string R(string id,double min,int n){return "{\"type\":\"assistant\",\"message\":{\"id\":\""+id+"\",\"content\":[],\"usage\":{\"input_tokens\":1,\"cache_read_input_tokens\":"+(n-2)+",\"output_tokens\":1}},\"uuid\":\"u\",\"timestamp\":\""+T(min)+"\"}\n";}
 static string U(double min,string extra,string text="hi"){return "{\"type\":\"user\",\"message\":{\"role\":\"user\",\"content\":\""+text+"\"}"+extra+",\"uuid\":\"u\",\"timestamp\":\""+T(min)+"\"}\n";}
 static void Clear(){foreach(string f in new[]{"limits.json","history.json"})File.Delete(b+f);if(Directory.Exists(home))Directory.Delete(home,true);Directory.CreateDirectory(proj);Directory.CreateDirectory(store);}
 static string F(string id){return Path.Combine(proj,id+".jsonl");}
 static string Lim(double at,double pct,double reset){return "{\"limitsAt\":"+Ms(at)+",\"limits\":[{\"kind\":\"five_hour\",\"percentUsed\":"+pct+",\"resetsAt\":\""+T(reset)+"\"}]}";}
 static void Live(string id,string status,double at,double limAt,double pct,double reset){string l=Lim(limAt,pct,reset);File.WriteAllText(Path.Combine(store,"usage-button-feed_x.json"),"{\"session:"+id+"\":{\"id\":\""+id+"\",\"status\":\""+status+"\",\"at\":"+Ms(at)+","+l.Substring(1)+"}");}
 static Snapshot Try(Reader r){try{return r.Read();}catch(Exception e){Console.WriteLine("     threw "+e.GetType().Name);return null;}}
 static long Tok(Snapshot s,string id){var c=s==null?null:s.Chats.FirstOrDefault(x=>x.Id==id);return c==null?-1:c.TotalTokens;}
 static int Main(){
  home=Path.Combine(b,"home");proj=Path.Combine(home,".claude","projects","p");store=Path.Combine(home,".claude","plugins","store");
  Clear();var r=New();
  string half=R("m2",-1,200);
  File.WriteAllText(F("a"),R("m1",-3,50)+R("m1",-2,100)+half.Substring(0,60));Is(Tok(Try(r),"a")==100,"repeat counted once with its last usage, half line left");
  File.AppendAllText(F("a"),half.Substring(60));Is(Tok(Try(r),"a")==300,"half line counted once finished");
  File.WriteAllText(F("a"),R("m1",-2,100));Is(Tok(Try(r),"a")==100,"truncated");
  File.WriteAllText(F("a"),"{\"type\":\"custom-title\",\"customTitle\":\"abc\"}\n"+R("n1",-2,70)+R("n2",-1,30));Is(Tok(Try(r),"a")==100,"rewritten longer, gives "+Tok(Try(r),"a"));
  File.Delete(F("a"));var s=Try(r);Is(s!=null&&s.Chats.Count==0,"deleted");
  // locks
  File.WriteAllText(F("a"),R("m1",-2,100));File.WriteAllText(F("b"),R("k1",-2,40));r=New();Try(r);
  using(new FileStream(F("a"),FileMode.Open,FileAccess.ReadWrite,FileShare.None)){s=Try(r);Is(Tok(s,"a")==100&&Tok(s,"b")==40,"locked for a moment: count stays, gives "+Tok(s,"a"));}
  Directory.CreateDirectory(Path.Combine(proj,"a","subagents"));string g=Path.Combine(proj,"a","subagents","agent-1.jsonl"),g2=Path.Combine(proj,"a","subagents","agent-2.jsonl");
  File.WriteAllText(g,R("s1",-1,10));File.WriteAllText(g2,R("s2",-1,5));Is(Tok(Try(r),"a")==115,"helpers counted");
  using(new FileStream(g,FileMode.Open,FileAccess.ReadWrite,FileShare.None))Is(Tok(Try(r),"a")==115,"one helper locked: all still counted, gives "+Tok(Try(r),"a"));
  var me=System.Security.Principal.WindowsIdentity.GetCurrent().User;var sec=File.GetAccessControl(F("b"));var rule=new FileSystemAccessRule(me,FileSystemRights.ReadData,AccessControlType.Deny);
  sec.AddAccessRule(rule);File.SetAccessControl(F("b"),sec);
  s=Try(New());Is(s!=null&&Tok(s,"a")==115,"one file it may not read: the rest still shows");
  sec.RemoveAccessRule(rule);File.SetAccessControl(F("b"),sec);
  File.SetLastWriteTimeUtc(F("a"),DateTime.UtcNow.AddHours(-25));Is(Tok(Try(r),"a")==115,"helper at work, main file a day old");
  File.SetLastWriteTimeUtc(F("a"),DateTime.UtcNow);File.WriteAllText(g,R("s1",-1,10)+R("m1",-2,100));Is(Tok(Try(New()),"a")==115,"a reply repeated by a helper counts once in the total, gives "+Tok(Try(New()),"a"));
  File.WriteAllText(F("b"),"{\"type\":\"ai-title\",\"aiTitle\":\"by Claude\"}\n"+R("k1",-2,40));Is(Try(New()).Chats.First(c=>c.Id=="b").Title=="by Claude","a chat without a record has the name Claude gave it");
  File.WriteAllText(F("b"),"{\"type\":\"custom-title\",\"customTitle\":\"mine\"}\n{\"type\":\"ai-title\",\"aiTitle\":\"by Claude\"}\n"+R("k1",-2,40));Is(Try(New()).Chats.First(c=>c.Id=="b").Title=="mine","the person's own name wins");
  // a chat its writer holds open: Windows may tell an old size, but the reply still counts within five reads
  Clear();File.WriteAllText(F("a"),R("m1",-2,100));r=New();Try(r);using(var w=new FileStream(F("a"),FileMode.Append,FileAccess.Write,FileShare.ReadWrite)){var more=System.Text.Encoding.UTF8.GetBytes(R("m2",-1,30));w.Write(more,0,more.Length);w.Flush();long got=0;int reads=0;while(got!=130&&reads<5){got=Tok(Try(r),"a");reads++;}Is(got==130,"held open by its writer: counted after "+reads+" reads");}
  File.AppendAllText(F("a"),R("m3",-1,7));Is(Tok(Try(r),"a")==137,"written and closed: counted at once");
  // copies
  Clear();File.WriteAllText(F("a"),R("m1",-9,100));File.WriteAllText(F("b"),R("m1",-9,100)+R("m2",-1,7));s=Try(New());Is(s.Chats.Sum(c=>c.WindowTokens)==107,"copied chat: replies counted once in all, gives "+s.Chats.Sum(c=>c.WindowTokens));
  // limits
  Clear();File.WriteAllText(b+"limits.json",Lim(60*24*30,90,60));Live("x","idle",0,-1,20,60);s=Try(New());Is(s!=null&&s.Five!=null&&s.Five.Percent==20,"kept reading from the future (clock was wrong) gives way, gives "+(s==null||s.Five==null?"none":""+s.Five.Percent));
  Clear();File.WriteAllText(b+"limits.json","{\"limitsAt\":1e300,\"limits\":[]}");Live("x","idle",0,-1,20,60);s=Try(New());Is(s!=null&&s.Five!=null&&s.Five.Percent==20,"broken limits.json");
  foreach(string t in new[]{"","\0\0\0","[]","null","{"}){Clear();File.WriteAllText(b+"limits.json",t);File.WriteAllText(b+"history.json",t);Live("x","idle",0,-1,20,60);s=Try(New());if(s==null||s.Five==null)Is(false,"limits.json holding "+t.Length+" odd characters");}
  Clear();Live("x","idle",0,-1,100,60);File.WriteAllText(b+"history.json","{\"readings\":[{\"at\":"+Ms(-31)+",\"percent\":100,\"resets\":"+Math.Round(Ms(60)/60000)+"}]}");s=Try(New());Is(s.FullAt!=DateTime.MaxValue,"at 100% for half an hour: not \"you'll make it to the reset\"");
  Clear();Live("x","idle",0,-1,60,60);File.WriteAllText(b+"history.json","{\"readings\":[{\"at\":"+Ms(-31)+",\"percent\":30,\"resets\":"+Math.Round(Ms(60)/60000)+"},{\"at\":"+Ms(90000)+",\"percent\":5,\"resets\":1}]}");s=Try(New());double left=s.FullAt==null?0:(s.FullAt.Value-DateTime.UtcNow).TotalMinutes;
  Is(left>38&&left<40&&!File.ReadAllText(b+"history.json").Contains("\"resets\":1}"),"forecast 39 min, future reading dropped, gives "+(int)left);
  // states
  Clear();Live("x","busy",600,-1,20,60);s=Try(New());Is(!s.IsBusy,"heartbeat from the future: not busy for hours");
  Clear();Live("x","waiting",0,-1,20,60);s=Try(New());Is(s.Waiting==1,"waiting before the first reply");
  // window and last request
  // the summary in between took 99 tokens read again, and 15000 for asking and writing
  Clear();File.WriteAllText(F("x"),R("o",-400,1000)+R("p",-250,500)+U(-9,"")+R("q",-8,100)+U(-7,",\"isCompactSummary\":true")+R("r",-6,100)+U(-5,"","<task-notification>x</task-notification>")+R("s",-4,300));
  Live("x","idle",0,-1,20,60);s=Try(New());var c0=s.Chats[0];Is(c0.TotalTokens==17099&&c0.Tokens==17099&&c0.WindowTokens==15599,"columns: "+c0.WindowTokens+" "+c0.Tokens+" "+c0.TotalTokens);
  Is(c0.Doing.Count==1&&c0.Doing[0].StartsWith("Last request: 16k,"),"last request over a compaction and a helper's end: "+string.Join("/",c0.Doing));
  Clear();File.WriteAllText(F("x"),R("o",-100,1000)+R("p",-1,500));Live("x","idle",0,-20,80,-10);s=Try(New());c0=s.Chats[0];Is(c0.WindowTokens==500&&c0.Percent==null&&s.FullAt==null,"reset passed, no new reading: window starts at the reset");
  // what tokens cost, as Anthropic lists it: sent, saved for 5 minutes and for an hour, read again, written
  Func<string,double> million=m=>Price.Of(m).Cost(0,0,0,0,1e6)/1e6;
  Is(Math.Abs(Price.Of("claude-opus-5-6").Cost(24,0,99368,1178780,8936)-1209516)<1,"a chat of Claude Opus 5.6 costs what Claude itself says: "+Price.Of("claude-opus-5-6").Cost(24,0,99368,1178780,8936));
  Is(Price.Of("claude-opus-5-6").Cost(0,1000,0,0,0)==5000&&Price.Of("claude-haiku-5-5").Cost(1000,0,0,0,0)==100&&Math.Abs(Price.Of("claude-haiku-5-5").Cost(0,0,0,200000,0)-10000)<1e-6,"saved for 5 minutes, and a small model that costs more when long");
  Is(million("claude-opus-4-1-20250805")==75&&million("claude-opus-4-20250514")==75&&million("claude-opus-4-5-20251101")==25&&million("claude-opus-5")==25&&million("claude-opus-7")==20&&million("claude-sonnet-4-6")==15&&million("claude-sonnet-5-6")==10&&million("claude-haiku-4-5-20251001")==5&&million("claude-fable-5-2")==40&&million("claude-fable-5")==50&&million("")==20&&million("else")==20,"each model has its price, a newer or unknown one the nearest");
  Func<string,int,int,int,string> C=(id,saved,again,wrote)=>"{\"type\":\"assistant\",\"message\":{\"id\":\""+id+"\",\"model\":\"claude-opus-5-6\",\"content\":[],\"usage\":{\"input_tokens\":0,\"cache_creation_input_tokens\":"+saved+",\"cache_creation\":{\"ephemeral_1h_input_tokens\":"+saved+"},\"cache_read_input_tokens\":"+again+",\"output_tokens\":"+wrote+"}},\"timestamp\":\""+T(-2)+"\"}\n";
  Clear();File.WriteAllText(F("a"),C("m1",0,1000000,0));File.WriteAllText(F("b"),C("m2",0,0,40000));Live("x","idle",0,-1,50,60);s=Try(New());Is(s.Chats.Single(c=>c.Id=="b").Percent==40&&s.Chats.Single(c=>c.Id=="a").Percent==10&&s.Chats[0].Id=="b"&&s.Projects()[0].Percent==50,"the % goes by cost, not by tokens: "+string.Join(" ",s.Chats.Select(c=>c.Id+" "+c.Percent)));
  Clear();File.WriteAllText(F("a"),C("m1",0,300000,100).Replace(T(-2).Substring(0,16),T(-9).Substring(0,16))+R("m2",-3,500)+U(-6,",\"isCompactSummary\":true")+U(-6,",\"isCompactSummary\":true").Replace("\"type\":\"user\"","\"type\":\"else\""));s=Try(New());Is(Tok(s,"a")==300100+500+315000,"a summary counts as reading the chat once more, as long as it was when it was made, gives "+Tok(s,"a"));
  File.WriteAllText(F("a"),U(-6,",\"isCompactSummary\":true")+R("m2",-3,500));Is(Tok(Try(New()),"a")==500,"a summary with nothing before it adds nothing");
  // the app's own names of chats, wherever it is installed
  Clear();File.WriteAllText(F("x"),R("o",-5,100));foreach(string p in new[]{"Claude_new","Other_app"}){string d=Path.Combine(home,"local","Packages",p,"LocalCache","Roaming","Claude","claude-code-sessions","1","2");Directory.CreateDirectory(d);File.WriteAllText(Path.Combine(d,"local_1.json"),"{\"cliSessionId\":\"x\",\"sessionId\":\"local_1\",\"title\":\"From "+p+"\",\"lastFocusedAt\":1}");}
  s=Try(New());Is(s.Chats.Count==1&&s.Chats[0].Title=="From Claude_new","a chat's name from the app's own folder, gives "+s.Chats[0].Title);
  // how often it reads
  Is(Bar.IsDue(true,false,4)&&!Bar.IsDue(false,false,4)&&!Bar.IsDue(false,false,29)&&Bar.IsDue(false,false,30)&&Bar.IsDue(false,true,4)&&Bar.IsDue(false,false,-9),"reads each time while shown or shared, else each half minute, also after the clock was set back");
  var alone=new Reader{Pcs=new Pcs(b+"pcs.json","A",System.Net.IPAddress.Loopback,0,0)};bool was=alone.IsShared;alone.Pcs.Code=Pcs.NewCode();Is(!new Reader().IsShared&&!was&&alone.IsShared,"shared only once there is a code for other PCs");
  // odd rows
  Clear();File.WriteAllText(F("x"),"\n\r\n{}\n[]\nnull\n{\"type\":\"assistant\",\"message\":\"usage\",\"usage\":{}}\n{\"type\":\"assistant\",\"message\":{\"usage\":{\"input_tokens\":\"x\"}},\"timestamp\":5}\n{\"type\":\"assistant\",\"message\":{\"id\":null,\"usage\":{\"input_tokens\":null,\"output_tokens\":9}},\"uuid\":\"z\",\"timestamp\":\""+T(-1)+"\"}\r\n");Is(Tok(Try(New()),"x")==9,"odd rows");
  if(Directory.Exists(home))Directory.Delete(home,true);
  Console.WriteLine(bad+" failed");return bad;}
}
