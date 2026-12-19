using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.IO;
using System.Linq;
using System.Management;
using System.Runtime.InteropServices;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;
using Microsoft.Win32;
using Microsoft.Win32.SafeHandles;

namespace WindowsSandboxManager {
    // A handle to the exact selected file. Attachment is NOT permanent, so the
    // OS detaches on closing the handle even if this process fails.
    internal sealed class AttachedDisk : IDisposable {
        [StructLayout(LayoutKind.Sequential)]
        struct StorageType {public uint DeviceId;public Guid VendorId;}
        [StructLayout(LayoutKind.Sequential)]
        struct AttachParams {public uint Version;public uint Reserved;}
        [DllImport("virtdisk.dll",CharSet=CharSet.Unicode)]
        static extern uint OpenVirtualDisk(ref StorageType type,string path,uint access,uint flags,IntPtr parameters,out SafeFileHandle handle);
        [DllImport("virtdisk.dll")]
        static extern uint AttachVirtualDisk(SafeFileHandle handle,IntPtr security,uint flags,uint providerFlags,ref AttachParams parameters,IntPtr overlapped);
        [DllImport("virtdisk.dll",CharSet=CharSet.Unicode)]
        static extern uint GetVirtualDiskPhysicalPath(SafeFileHandle handle,ref uint bytes,StringBuilder path);
        [DllImport("virtdisk.dll")]
        static extern uint DetachVirtualDisk(SafeFileHandle handle,uint flags,uint providerFlags);
        [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true)]
        static extern uint QueryDosDevice(string name,StringBuilder path,uint chars);
        static void Check(uint error,string action){if(error!=0)throw new Win32Exception((int)error,action+" (Win32 "+error+")");}
        SafeFileHandle handle;bool attached;
        public readonly string FilePath;
        public AttachedDisk(string path,bool iso,bool readOnly=false) {
            FilePath=Path.GetFullPath(path);
            var type=new StorageType{DeviceId=iso?1u:3u,VendorId=new Guid("ec984aec-a0f9-47e9-901f-71415a66345b")};
            Check(OpenVirtualDisk(ref type,FilePath,(iso||readOnly)?0x000d0000u:0x000e0000u,0,IntPtr.Zero,out handle),L.T("Открытие образа"));
            try {
                var ap=new AttachParams{Version=1};
                Check(AttachVirtualDisk(handle,IntPtr.Zero,iso?1u:(readOnly?3u:2u),0,ref ap,IntPtr.Zero),L.T("Подключение образа"));
                attached=true;
            } catch {handle.Dispose();throw;}
        }
        public string DevicePath() {
            var buffer=new StringBuilder(1024);uint bytes=2048;
            Check(GetVirtualDiskPhysicalPath(handle,ref bytes,buffer),L.T("Проверка виртуального устройства"));
            return buffer.ToString();
        }
        public string IsoRoot(){
            string device=DevicePath();
            var m=Regex.Match(device,@"^\\\\\.\\CDROM(\d+)$",RegexOptions.IgnoreCase);
            if(!m.Success)throw new InvalidOperationException(L.T("Не подтверждено виртуальное DVD: ")+device);
            string expected=@"\Device\CdRom"+m.Groups[1].Value;
            for(int t=0;t<30;t++) {
                foreach(var d in DriveInfo.GetDrives().Where(x=>x.DriveType==DriveType.CDRom)){
                    var b=new StringBuilder(4096);
                    if(QueryDosDevice(d.Name.TrimEnd('\\'),b,4096)>0&&b.ToString().Split('\0')[0].Equals(expected,StringComparison.OrdinalIgnoreCase))return d.RootDirectory.FullName;
                }Thread.Sleep(300);
            }
            throw new IOException(L.T("Не найдена буква подключённого ISO."));
        }
        public uint DiskNumber() {
            var m=Regex.Match(DevicePath(),@"^\\\\\.\\PhysicalDrive(\d+)$",RegexOptions.IgnoreCase);
            if(!m.Success)throw new InvalidOperationException(L.T("Виртуальный физический путь не подтверждён."));return UInt32.Parse(m.Groups[1].Value);
        }
        public void Dispose(){if(handle==null)return;try{if(attached)Check(DetachVirtualDisk(handle,0,0),L.T("Отключение образа"));}finally{handle.Dispose();handle=null;attached=false;}}
    }
    internal sealed class GuestDisk {
        readonly AttachedDisk attached;readonly ManagementScope storage;readonly uint number;
        readonly ulong? expectedSize;
        const string EFI="c12a7328-f81f-11d2-ba4b-00a0c93ec93b",MSR="e3c9e316-0b5c-4db8-817d-f92df00215ae",BASIC="ebd0a0a2-b9e5-4433-87c0-68b6b72699c7";
        public GuestDisk(AttachedDisk a,ulong? capacity){attached=a;expectedSize=capacity;number=a.DiskNumber();storage=Wmi.Scope(Wmi.Storage);}
        ManagementObject Disk() {
            for(int i=0;i<30;i++){
                if(attached.DiskNumber()!=number)throw new InvalidOperationException(L.T("Изменился номер подключённого VHDX."));
                var list=Wmi.Query(storage,"SELECT * FROM MSFT_Disk WHERE Number="+number);
                if(list.Count==0){Thread.Sleep(300);continue;}
                var d=Wmi.One(list,L.T("точно подключённый VHDX"));
                if(Wmi.U(d,"BusType")!=15||Wmi.B(d,"IsBoot")||Wmi.B(d,"IsSystem")||Wmi.B(d,"IsReadOnly")||(expectedSize.HasValue&&Wmi.U(d,"Size")!=expectedSize.Value))
                    throw new InvalidOperationException(L.T("Защита: устройство не является подтверждённым файловым VHDX нужного размера."));
                return d;
            }throw new InvalidOperationException(L.T("Виртуальный диск не появился в Storage WMI."));
        }
        List<ManagementObject> Parts(){Disk();return Wmi.Query(storage,"SELECT * FROM MSFT_Partition WHERE DiskNumber="+number);}
        static bool Type(ManagementObject p,string guid){Guid g;return Guid.TryParse(Wmi.Text(p,"GptType"),out g)&&g==new Guid(guid);}
        ManagementObject Part(string guid){
            for(int j=0;j<20;j++){
                var list=Parts().Where(p=>Type(p,guid)).ToList();
                if(list.Count==1)return list[0];if(list.Count>1)throw new InvalidOperationException(L.T("Неоднозначный раздел."));Thread.Sleep(250);
            }
            throw new InvalidOperationException(L.T("Раздел не найден: ")+guid);
        }
        void Create(string guid,ulong? size) {
            var d=Disk();
            if(size.HasValue)Wmi.Invoke(d,"CreatePartition","Size",size.Value,"GptType","{"+guid+"}","IsHidden",false);
            else Wmi.Invoke(d,"CreatePartition","UseMaximumSize",true,"GptType","{"+guid+"}","IsHidden",false);
        }
        ManagementObject VerifiedPart(uint index,string guid){
            var p=Wmi.One(Parts().Where(x=>Wmi.U(x,"PartitionNumber")==index&&Type(x,guid)),L.T("виртуальный раздел"));
            if(Wmi.U(p,"DiskNumber")!=number||Wmi.B(p,"IsBoot")||Wmi.B(p,"IsSystem"))throw new InvalidOperationException(L.T("Защитная проверка раздела не пройдена."));
            return p;
        }
        string Letter(ManagementObject p,string guid){
            uint idx=(uint)Wmi.U(p,"PartitionNumber");
            p=VerifiedPart(idx,guid);string l=Wmi.Text(p,"DriveLetter");
            if(!Regex.IsMatch(l,"^[A-Za-z]$")){
                Wmi.Invoke(p,"AddAccessPath","AssignDriveLetter",true);
                p=VerifiedPart(idx,guid);l=Wmi.Text(p,"DriveLetter");
            }
            if(!Regex.IsMatch(l,"^[A-Za-z]$"))throw new InvalidOperationException(L.T("Не удалось назначить виртуальному разделу букву."));
            var withLetter=Wmi.Query(storage,"SELECT * FROM MSFT_Partition").Where(x=>Wmi.Text(x,"DriveLetter").Equals(l,StringComparison.OrdinalIgnoreCase)).ToList();
            var checkedPart=Wmi.One(withLetter,L.T("буква виртуального раздела"));
            if(Wmi.U(checkedPart,"DiskNumber")!=number||Wmi.U(checkedPart,"PartitionNumber")!=idx||String.Equals(l+":",Path.GetPathRoot(Environment.SystemDirectory).TrimEnd('\\'),StringComparison.OrdinalIgnoreCase))throw new InvalidOperationException(L.T("Буква не принадлежит новому VHDX."));
            return l+":\\";
        }
        void Format(string guid,string fs,string label) {
            var p=Part(guid);uint idx=(uint)Wmi.U(p,"PartitionNumber");
            string root=Letter(p,guid);p=VerifiedPart(idx,guid);
            var volume=Wmi.One(Wmi.Related(p,"MSFT_Volume"),L.T("том собственного виртуального раздела"));
            if(Wmi.Text(volume,"DriveLetter")+":\\"!=root)throw new InvalidOperationException(L.T("Том не совпадает с подтверждённым разделом."));
            // Formatting is an instance method on the exact associated virtual volume.
            Disk();Wmi.Invoke(volume,"Format","FileSystem",fs,"FileSystemLabel",label,"Full",false,"Force",false);
        }
        public void PrepareEmpty(){
            var d=Disk();
            if(Wmi.B(d,"IsOffline")){Wmi.Invoke(d,"Online");d=Disk();}
            if(Wmi.U(d,"PartitionStyle")!=0||Parts().Count!=0)throw new InvalidOperationException(L.T("Ожидался новый RAW VHDX, форматирование отменено."));
            Wmi.Invoke(d,"Initialize","PartitionStyle",(ushort)2);
            Create(EFI,300ul*1024*1024);
            if(!Parts().Any(x=>Type(x,MSR)))Create(MSR,16ul*1024*1024);
            Create(BASIC,null);
            Format(EFI,"FAT32","WSM-EFI");Format(BASIC,"NTFS","WSM-Windows");
        }
        public string Efi(){return Letter(Part(EFI),EFI);}
        public static string GuestFile(string root,string relative){
            string current=root;
            foreach(string name in relative.Split('\\')){
                current=Path.Combine(current,name);
                if(!File.Exists(current)&&!Directory.Exists(current))throw new IOException(L.T("Гостевой путь отсутствует: ")+current);
                if((File.GetAttributes(current)&FileAttributes.ReparsePoint)!=0)throw new IOException(L.T("Гостевой путь перенаправлен: ")+current);
            }
            return current;
        }
        public string WindowsRoot(){
            var parts=Parts().Where(x=>Type(x,BASIC)).ToList();
            // For imported systems there can be several basic partitions; only the one
            // with a Windows SOFTWARE hive is eligible. Never write to another device.
            if(expectedSize.HasValue)return Letter(Wmi.One(parts,L.T("раздел Windows")),BASIC);
            var matches=new List<string>();
            foreach(var p in parts) {
                string root=Letter(p,BASIC);
                if(File.Exists(Path.Combine(root,@"Windows\System32\config\SOFTWARE"))){GuestFile(root,@"Windows\System32\config\SOFTWARE");matches.Add(root);}
            }
            if(matches.Count!=1)throw new InvalidOperationException(L.T("Не удалось однозначно найти гостевую Windows (возможно, диск зашифрован)."));
            return matches[0];
        }
    }
    internal sealed class ImageChoice {
        public int Index;public string Name,Edition,Version;public long Bytes;
        public override string ToString(){return Index+" — "+Name+" ("+Version+")";}
    }
    internal static class Deployment {
        static string Field(string text,string key){return Regex.Match(text,@"(?im)^\s*"+Regex.Escape(key)+@"\s*:\s*([^\r\n]+)").Groups[1].Value.Trim();}
        public static bool IsWindows11(string mode){return mode=="win11"||mode=="win11-21h2";}
        public static bool IsLegacy11(string mode){return mode=="win11-21h2";}
        public static bool Eligible(string mode,string arch,string ver,string edition,string installation){
            Version v;if(!Version.TryParse(ver,out v)||!arch.Equals("x64",StringComparison.OrdinalIgnoreCase)||!installation.Equals("Client",StringComparison.OrdinalIgnoreCase))return false;
            if(mode=="win10")return v.Build==17763&&Regex.IsMatch(edition,"^EnterpriseS(N|Eval|NEval)?$",RegexOptions.IgnoreCase);
            return IsWindows11(mode)&&(IsLegacy11(mode)?v.Build==22000:v.Build>=22621)&&Regex.IsMatch(edition,"^(Professional|Enterprise|Education|IoTEnterprise)",RegexOptions.IgnoreCase);
        }
        public static long Required(string mode,long bytes){return Math.Max((IsWindows11(mode)?30:20)*NativeTools.GB,bytes+4*NativeTools.GB);}
        static string[] Tools(){
            string dism=NativeTools.Sys("dism.exe"),bcd=NativeTools.Sys("bcdboot.exe");
            string pf=Environment.GetFolderPath(Environment.SpecialFolder.ProgramFilesX86);
            string adk=Path.Combine(pf,@"Windows Kits\10\Assessment and Deployment Kit\Deployment Tools\amd64");
            string adkDism=Path.Combine(adk,@"DISM\dism.exe"),adkBcd=Path.Combine(adk,@"BCDBoot\bcdboot.exe");
            if(File.Exists(adkDism)&&File.Exists(adkBcd)&&FileVersionInfo.GetVersionInfo(adkDism).FileBuildPart>FileVersionInfo.GetVersionInfo(dism).FileBuildPart){dism=adkDism;bcd=adkBcd;}
            return new[]{dism,bcd};
        }
        internal static string DismPath(){return Tools()[0];}
        // DISM prints its own Version before the image's Index. Only parse
        // fields in the requested image block, never the tool's header.
        internal static string ImageBlock(int index,string text){
            var m=Regex.Match(text??"",@"(?im)^[ \t]*Index[ \t]*:[ \t]*"+index+@"[ \t]*\r?$");
            if(!m.Success)return "";
            string block=text.Substring(m.Index+m.Length);
            var next=Regex.Match(block,@"(?im)^[ \t]*Index[ \t]*:");
            return next.Success?block.Substring(0,next.Index):block;
        }
        internal static ImageChoice ParseChoice(string mode,int index,string text){
            string block=ImageBlock(index,text);
            string edition=Field(block,"Edition"),ver=Field(block,"Version");
            if(!Eligible(mode,Field(block,"Architecture"),ver,edition,Field(block,"Installation")))return null;
            long bytes;Int64.TryParse(Regex.Replace(Field(block,"Size"),"[^0-9]",""),out bytes);
            return new ImageChoice{Index=index,Name=Field(block,"Name"),Version=ver,Edition=edition,Bytes=bytes};
        }
        internal static string DescribeChoice(int index,string text){
            string block=ImageBlock(index,text);
            return "#"+index+" | Name: "+Field(block,"Name")+" | Version: "+Field(block,"Version")+" | Edition: "+Field(block,"Edition")+
                " | Architecture: "+Field(block,"Architecture")+" | Installation: "+Field(block,"Installation");
        }
        internal static void ImageParserSelfTest(){
            string sample="Deployment Image Servicing and Management tool\r\nVersion: 10.0.26100.1\r\n\r\nDetails for image: X:\\sources\\install.wim\r\nIndex : 1\r\nName : Windows 10 Enterprise LTSC Evaluation\r\nArchitecture : x64\r\nVersion : 10.0.17763\r\nEdition : EnterpriseSEval\r\nInstallation : Client\r\nSize : 12,345 bytes\r\n";
            var c=ParseChoice("win10",1,sample);
            if(c==null||c.Version!="10.0.17763"||c.Bytes!=12345||ParseChoice("win11",1,sample)!=null||ParseChoice("win10",2,sample)!=null)throw new Exception("DISM image version parser");
            if(ParseChoice("win10",1,sample.Replace("Architecture : x64","Architecture : arm64"))!=null||
                ParseChoice("win10",1,sample.Replace("EnterpriseSEval","Professional"))!=null)throw new Exception("DISM edition guard");
        }
        public static Profile FromIso(HyperV hv,string mode,string parent,string iso,int ram,int cpus,Func<List<ImageChoice>,ImageChoice> select,Action<string> status,DiskOptions options=null) {
            return FromMedia(hv,mode,parent,iso,ram,cpus,select,status,options);
        }
        public static bool MediaSupported(string path){
            string ext=Path.GetExtension(path);
            return ext.Equals(".iso",StringComparison.OrdinalIgnoreCase)||ext.Equals(".wim",StringComparison.OrdinalIgnoreCase)||ext.Equals(".esd",StringComparison.OrdinalIgnoreCase);
        }
        public static Profile FromMedia(HyperV hv,string mode,string parent,string file,int ram,int cpus,Func<List<ImageChoice>,ImageChoice> select,Action<string> status,DiskOptions options=null) {
            options=options??DiskOptions.Default(mode);options.Validate(mode,ram);
            file=Path.GetFullPath(file);
            if(!MediaSupported(file)||!File.Exists(file))throw new IOException(L.T("Выберите ISO, WIM или ESD."));
            bool isIso=Path.GetExtension(file).Equals(".iso",StringComparison.OrdinalIgnoreCase);
            string folder=NativeTools.NewFolder(parent), log=Path.Combine(folder,"deployment.txt"),scratch=Path.Combine(folder,"scratch");
            Directory.CreateDirectory(scratch);
            string disk=Path.Combine(folder,"system.vhdx");long capacity=options.CapacityBytes;
            try {
                status(isIso?L.T("Подключение ISO только для чтения…"):L.T("Чтение WIM/ESD без ISO…"));
                using(var media=isIso?new AttachedDisk(file,true):null) {
                    string image=file;
                    if(isIso){
                        string root=media.IsoRoot();image=Path.Combine(root,@"sources\install.wim");
                        if(!File.Exists(image))image=Path.Combine(root,@"sources\install.esd");
                        if(!File.Exists(image))throw new IOException(L.T("В ISO отсутствует install.wim/install.esd."));
                    }
                    string[] tools=Tools();string imageArg="/ImageFile:"+image;
                    string overview=NativeTools.Run(tools[0],log,"/English","/Get-ImageInfo",imageArg,"/ScratchDir:"+scratch,"/LogPath:"+Path.Combine(folder,"dism.log"));
                    var choices=new List<ImageChoice>();var detected=new List<string>();
                    foreach(Match m in Regex.Matches(overview,@"(?im)^[ \t]*Index[ \t]*:[ \t]*(\d+)[ \t]*\r?$")){
                        int i=Int32.Parse(m.Groups[1].Value);
                        string text=NativeTools.Run(tools[0],log,"/English","/Get-ImageInfo",imageArg,"/Index:"+i,"/ScratchDir:"+scratch,"/LogPath:"+Path.Combine(folder,"dism.log"));
                        detected.Add(DescribeChoice(i,text));
                        var candidate=ParseChoice(mode,i,text);if(candidate!=null)choices.Add(candidate);
                    }
                    File.AppendAllText(log,"\r\nImage metadata (not DISM version):\r\n"+String.Join("\r\n",detected)+"\r\n",Encoding.UTF8);
                    if(choices.Count==0)throw new InvalidOperationException(L.T("Образ не соответствует выбранной сборке и редакции x64 Windows.")+"\r\n"+String.Join("\r\n",detected.Take(4)));
                    var choice=select(choices);if(choice==null)return null;
                    int build=FileVersionInfo.GetVersionInfo(tools[0]).FileBuildPart;
                    if(build<new Version(choice.Version).Build)throw new InvalidOperationException(L.T("DISM старее образа. Установите подходящий Windows ADK Deployment Tools."));
                    if(choice.Bytes>0&&choice.Bytes+NativeTools.GB>capacity)throw new IOException(L.T("Выбранная ёмкость диска слишком мала для развёртывания этого образа."));
                    long required=Required(mode,choice.Bytes);
                    if(options.Fixed)required=Math.Max(required,checked(capacity+4*NativeTools.GB));
                    NativeTools.CheckFree(folder,required);
                    status(options.Fixed?L.T("Создание фиксированного VHDX…"):L.T("Создание нового динамического VHDX…"));hv.NewDisk(disk,capacity,null,options.Fixed);
                    if(hv.DiskCapacity(disk)!=capacity)throw new IOException(L.T("Ёмкость созданного VHDX не совпала с выбранной."));
                    using(var attachment=new AttachedDisk(disk,false)){
                        var g=new GuestDisk(attachment,(ulong)capacity);g.PrepareEmpty();
                        string win=g.WindowsRoot();status(L.T("DISM: развёртывание Compact OS. Это может занять несколько минут…"));
                        NativeTools.Run(tools[0],log,"/English","/Apply-Image",imageArg,"/Index:"+choice.Index,"/ApplyDir:"+win,"/Compact","/CheckIntegrity","/ScratchDir:"+scratch,"/LogPath:"+Path.Combine(folder,"dism.log"));
                        win=g.WindowsRoot();string efi=g.Efi();
                        GuestDisk.GuestFile(win,@"Windows\System32\config\SYSTEM");
                        if(efi.Equals(win,StringComparison.OrdinalIgnoreCase))throw new InvalidOperationException(L.T("EFI и Windows имеют одинаковую букву."));
                        NativeTools.Run(tools[1],log,Path.Combine(win,"Windows"),"/s",efi.TrimEnd('\\'),"/f","UEFI","/c");
                        if(!File.Exists(Path.Combine(efi,@"EFI\Microsoft\Boot\BCD"))||!File.Exists(Path.Combine(efi,@"EFI\Boot\bootx64.efi")))throw new IOException(L.T("UEFI-загрузчик не подтверждён."));
                    }
                }
                if(options.HostLimitBytes>0)DiskBudget.Check(DiskBudget.Used(folder,null),options.HostLimitBytes);
                status(L.T("Создание VM Hyper-V…"));
                var profile=hv.Create(mode,folder,disk,null,ram,cpus,false);
                profile.CapacityBytes=capacity;profile.FixedDisk=options.Fixed;profile.HostLimitBytes=options.HostLimitBytes;
                return profile;
            }catch(Exception e){throw new InvalidOperationException(e.Message+L.T("\nНовые файлы и журналы: ")+folder,e);}
        }
        public static void OptimizeBase(HyperV hv,Profile p,Store store,bool resetBase,Action<string> status) {
            if(p.MaintenancePending)hv.VerifyMaintenanceFinished(p);
            string path=hv.RequireStandaloneBase(p);
            NativeTools.CheckFree(p.Folder,4L*NativeTools.GB);
            long before=NativeTools.FileBytes(path);
            string log=Path.Combine(p.Folder,"compact.log"),scratch=Path.Combine(p.Folder,"optimize-scratch");
            Directory.CreateDirectory(scratch);
            NativeTools.SafeFolder(scratch);
            p.MaintenancePending=true;store.Save();
            try {
                status(L.T("Очистка хранилища компонентов гостевой Windows…"));
                using(var a=new AttachedDisk(path,false)){
                    var guest=new GuestDisk(a,null);
                    string root=guest.WindowsRoot();
                    GuestDisk.GuestFile(root,@"Windows\System32\config\SYSTEM");
                    GuestDisk.GuestFile(root,@"Windows\System32\config\SOFTWARE");
                    // Offline /Image only. Never run component cleanup on the host.
                    string[] tools=Tools();
                    var args=new List<string>{"/English","/Image:"+root,"/Cleanup-Image","/StartComponentCleanup","/ScratchDir:"+scratch,"/LogPath:"+Path.Combine(p.Folder,"compact-dism.log")};
                    if(resetBase)args.Add("/ResetBase");
                    NativeTools.Run(tools[0],log,args.ToArray());
                }
                // Re-check ownership and standalone status after DISM detached the disk.
                if(!String.Equals(hv.RequireStandaloneBase(p),path,StringComparison.OrdinalIgnoreCase))
                    throw new InvalidOperationException(L.T("База изменилась после очистки."));
                status(L.T("Уплотнение динамического VHDX…"));
                using(var readOnly=new AttachedDisk(path,false,true)){
                    readOnly.DiskNumber();
                    hv.CompactBase(p,path);
                }
                long after=NativeTools.FileBytes(path);
                p.LastCompactBefore=before;p.LastCompactAfter=after;p.MaintenancePending=false;store.Save();
                try{File.AppendAllText(log,String.Format("\r\nBase allocated bytes: {0} -> {1}\r\n",before,after));}catch{}
                try{if(!Directory.EnumerateFileSystemEntries(scratch).Any())Directory.Delete(scratch,false);}catch{}
                status(String.Format(L.T("Оптимизация завершена: {0:0.00} → {1:0.00} ГБ."),before/(double)NativeTools.GB,after/(double)NativeTools.GB));
            }catch(Exception e){
                // Leave a persistent marker: the user must resolve errors before
                // launching a possibly still-serviced VM. Do not silently delete files.
                throw new InvalidOperationException(e.Message+L.T("\nОптимизация не завершена. Проверьте журнал и повторите операцию: ")+log,e);
            }
        }
        // Offline guest-only policies. A uniquely named temporary hive is unloaded
        // in finally. No changes are made to normal host Terminal Services policies.
        public static void GuestPolicies(HyperV hv,Profile p,bool camera,bool mic,bool files){
            string path=hv.ActiveDisk(p),log=Path.Combine(p.Folder,"guest-policy.txt");
            using(var a=new AttachedDisk(path,false)){
                var g=new GuestDisk(a,null);string root=g.WindowsRoot(),hive=GuestDisk.GuestFile(root,@"Windows\System32\config\SOFTWARE");
                string key="WSM_Guest_"+Guid.NewGuid().ToString("N");
                NativeTools.Run(NativeTools.Sys("reg.exe"),log,"load","HKLM\\"+key,hive);
                try{
                    using(var mounted=Registry.LocalMachine.OpenSubKey(key,true)){
                      if(mounted==null)throw new IOException(L.T("Гостевой SOFTWARE не смонтирован."));
                      using(var k=mounted.CreateSubKey(@"Policies\Microsoft\Windows NT\Terminal Services")){
                        if(k==null)throw new IOException(L.T("Невозможно открыть гостевой реестр."));
                        k.SetValue("fDisableCameraRedir",camera?0:1,RegistryValueKind.DWord);
                        k.SetValue("fDisableAudioCapture",mic?0:1,RegistryValueKind.DWord);
                        k.SetValue("fDisableClip",files?0:1,RegistryValueKind.DWord);
                        k.SetValue("fDisableCdm",files?0:1,RegistryValueKind.DWord);
                        k.SetValue("fDisablePNPRedir",1,RegistryValueKind.DWord);
                        k.SetValue("fDisableCpm",1,RegistryValueKind.DWord);
                    }
                    }
                }finally{NativeTools.Run(NativeTools.Sys("reg.exe"),log,"unload","HKLM\\"+key);}
            }
        }
    }
}
