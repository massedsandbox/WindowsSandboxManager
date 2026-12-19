using System;
using System.Collections.Generic;
using System.Linq;
using System.Management;
using System.Threading;
using System.IO;
using System.Diagnostics;
using System.Text;
using System.Globalization;
using System.Runtime.InteropServices;

namespace WindowsSandboxManager {
    internal static class Wmi {
        public const string HyperV = @"root\virtualization\v2";
        public const string Storage = @"root\Microsoft\Windows\Storage";
        public static ManagementScope Scope(string ns) {
            var s = new ManagementScope(@"\\.\\".TrimEnd('\\') + "\\" + ns, new ConnectionOptions { Impersonation = ImpersonationLevel.Impersonate, EnablePrivileges = true });
            s.Connect(); return s;
        }
        public static List<ManagementObject> Query(ManagementScope scope,string query) {
            var result = new List<ManagementObject>();
            using(var searcher = new ManagementObjectSearcher(scope,new ObjectQuery(query)))
            using(var collection=searcher.Get()) foreach(ManagementObject o in collection) result.Add(o);
            return result;
        }
        public static ManagementObject One(IEnumerable<ManagementObject> result,string what) {
            var a=result.ToList();
            if(a.Count!=1) throw new InvalidOperationException(L.T("Не удалось однозначно определить: ")+what+" ("+a.Count+").");
            return a[0];
        }
        public static ManagementObject Service(ManagementScope s,string cls) {return One(Query(s,"SELECT * FROM "+cls),cls);}
        public static ManagementObject New(ManagementScope s,string cls) {
            using(var c=new ManagementClass(s,new ManagementPath(cls),null)) return c.CreateInstance();
        }
        public static string Quote(string val) {return "'"+val.Replace("\\","\\\\").Replace("'","\\'")+"'";}
        public static string Text(ManagementBaseObject o,string name) {return Convert.ToString(o[name],CultureInfo.InvariantCulture)??"";}
        public static ulong U(ManagementBaseObject o,string name){return Convert.ToUInt64(o[name],CultureInfo.InvariantCulture);}
        public static bool B(ManagementBaseObject o,string name){return Convert.ToBoolean(o[name],CultureInfo.InvariantCulture);}
        public static bool Has(ManagementBaseObject o,string name){return o.Properties.Cast<PropertyData>().Any(p=>p.Name.Equals(name,StringComparison.OrdinalIgnoreCase));}
        public static void Optional(ManagementBaseObject o,string name,object value){if(Has(o,name))o[name]=value;}
        public static string Embedded(ManagementBaseObject o){return o.GetText(TextFormat.WmiDtd20);}
        public static List<ManagementObject> Related(ManagementObject o,string cls) {
            var list=new List<ManagementObject>(); using(var c=o.GetRelated(cls)) foreach(ManagementObject m in c)list.Add(m);return list;
        }
        public static ManagementBaseObject Invoke(ManagementObject o,string method,params object[] pairs) {
            ManagementBaseObject p=o.GetMethodParameters(method);
            if(pairs.Length%2!=0)throw new ArgumentException("Invalid method parameters");
            for(int i=0;i<pairs.Length;i+=2)p[(string)pairs[i]]=pairs[i+1];
            ManagementBaseObject r=o.InvokeMethod(method,p,null);
            uint rc=Convert.ToUInt32(r["ReturnValue"],CultureInfo.InvariantCulture);
            if(rc==4096&&Has(r,"Job")&&r["Job"]!=null) {
                using(var job=new ManagementObject(o.Scope,new ManagementPath((string)r["Job"]),null)) {
                    Stopwatch time=Stopwatch.StartNew();
                    while(true) {
                        job.Get(); int state=Convert.ToInt32(job["JobState"]);
                        if(state==7) {if(Has(job,"ErrorCode")&&Convert.ToUInt32(job["ErrorCode"]??0)!=0)throw new InvalidOperationException(method+": "+Text(job,"ErrorDescription"));break;}
                        if(state>=8)throw new InvalidOperationException(method+": "+Text(job,"ErrorDescription")+" (job "+state+")");
                        if(time.Elapsed.TotalMinutes>30)throw new TimeoutException(method+L.T(": операция не завершилась; проверьте Hyper-V Manager."));
                        Thread.Sleep(400);
                    }
                }
            } else if(rc!=0) { string details=Has(r,"ExtendedStatus")?Text(r,"ExtendedStatus"):"";throw new InvalidOperationException(method+L.T(" вернул ")+rc+". "+details); }
            return r;
        }
    }
    internal static class NativeTools {
        public const long GB=1024L*1024*1024;
        [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
        static extern uint GetCompressedFileSizeW(string file,out uint high);
        public static long FileBytes(string file) {
            uint high;uint low=GetCompressedFileSizeW(file,out high);
            if(low==UInt32.MaxValue&&Marshal.GetLastWin32Error()!=0)return new FileInfo(file).Length;
            return checked((long)(((ulong)high<<32)|low));
        }
        public static long VirtualDiskBytes(string folder) {return FolderBytes(folder,true);}
        public static long FolderBytes(string folder,bool onlyDisks) {
            if(!Directory.Exists(folder))return 0;
            long bytes=0;var pending=new Stack<string>();pending.Push(folder);
            while(pending.Count>0){
                string dir=pending.Pop();
                if((File.GetAttributes(dir)&FileAttributes.ReparsePoint)!=0)continue;
                foreach(string f in Directory.EnumerateFiles(dir)){
                    if((File.GetAttributes(f)&FileAttributes.ReparsePoint)==0&&(!onlyDisks||f.EndsWith(".vhdx",StringComparison.OrdinalIgnoreCase)||f.EndsWith(".avhdx",StringComparison.OrdinalIgnoreCase)))bytes=checked(bytes+FileBytes(f));
                }
                foreach(string child in Directory.EnumerateDirectories(dir))pending.Push(child);
            }
            return bytes;
        }

        public static string Sys(string exe) {return Path.Combine(Environment.SystemDirectory,exe);}
        // CreateProcess quoting, not a command shell.
        public static string Arg(string s) {
            if(s.IndexOf('\0')>=0)throw new ArgumentException(L.T("Недопустимый аргумент"));
            var b=new StringBuilder("\"");int slashes=0;
            foreach(char ch in s) {
                if(ch=='\\'){slashes++;continue;}
                if(ch=='"'){b.Append('\\',slashes*2+1);b.Append('"');}
                else {b.Append('\\',slashes);b.Append(ch);}
                slashes=0;
            }
            b.Append('\\',slashes*2); b.Append('"'); return b.ToString();
        }
        public static string Run(string exe,string log,params string[] args) {
            var output=new StringBuilder();var errors=new StringBuilder();
            var info=new ProcessStartInfo(exe,String.Join(" ",args.Select(Arg))) {UseShellExecute=false,CreateNoWindow=true,RedirectStandardOutput=true,RedirectStandardError=true,WorkingDirectory=Environment.SystemDirectory};
            using(var p=new Process{StartInfo=info}) {
                p.OutputDataReceived+=(o,e)=>{if(e.Data!=null)lock(output)output.AppendLine(e.Data);};
                p.ErrorDataReceived+=(o,e)=>{if(e.Data!=null)lock(errors)errors.AppendLine(e.Data);};
                p.Start(); p.BeginOutputReadLine();p.BeginErrorReadLine();p.WaitForExit();
                string text=output.ToString();string err=errors.ToString();
                if(log!=null)File.AppendAllText(log,"\r\n"+Path.GetFileName(exe)+" "+info.Arguments+"\r\n"+text+"\r\n"+err,Encoding.UTF8);
                if(p.ExitCode!=0)throw new InvalidOperationException(Path.GetFileName(exe)+L.T(" завершился с кодом ")+p.ExitCode+L.T(". Журнал: ")+log+"\n"+(err.Length>500?err.Substring(0,500):err));
                return text;
            }
        }
        public static string SafeFolder(string folder) {
            string p=Path.GetFullPath(folder), root=Path.GetPathRoot(p);
            if(String.IsNullOrEmpty(root)||root.StartsWith(@"\\"))throw new InvalidOperationException(L.T("Нужна локальная папка NTFS/ReFS."));
            var d=new DriveInfo(root);
            if(!d.IsReady||d.DriveType!=DriveType.Fixed||!(d.DriveFormat.Equals("NTFS",StringComparison.OrdinalIgnoreCase)||d.DriveFormat.Equals("ReFS",StringComparison.OrdinalIgnoreCase)))throw new InvalidOperationException(L.T("Выберите локальный фиксированный NTFS/ReFS-диск."));
            for(DirectoryInfo x=new DirectoryInfo(p);x!=null;x=x.Parent){if(!x.Exists||(x.Attributes&FileAttributes.ReparsePoint)!=0)throw new InvalidOperationException(L.T("Папка отсутствует или перенаправлена: ")+x.FullName);}
            return p;
        }
        public static string NewFolder(string parent) {
            string dir=Path.Combine(SafeFolder(parent),"WSM-CS-"+Guid.NewGuid().ToString("N").Substring(0,12));Directory.CreateDirectory(dir);return dir;
        }
        public static void CheckFree(string folder,long bytes) {
            var d=new DriveInfo(Path.GetPathRoot(SafeFolder(folder)));
            if(d.AvailableFreeSpace<bytes)throw new InvalidOperationException(L.T("Свободно ")+(d.AvailableFreeSpace/(double)GB).ToString("0.0")+L.T(" ГБ; необходимо не менее ")+(bytes/(double)GB).ToString("0.0")+L.T(" ГБ свободного места. Это запас, не размер VHDX."));
        }
    }
}
