using System;
using System.Collections.Generic;
using System.IO;
using System.Linq;
using System.Management;
using System.Diagnostics;
using System.Threading;
using System.Xml.Serialization;
using System.Xml.Linq;

namespace WindowsSandboxManager {
    public class Profile {
        public string Mode, Id, Name, Marker, Folder, Disk, Parent, Snapshot;
        public long ParentSize, ParentWrite;
        public bool Ready;
        public long LastCompactBefore,LastCompactAfter;
        public long CapacityBytes,HostLimitBytes;public bool FixedDisk;
        public bool MaintenancePending;
        public bool LabSession;
    }
    internal sealed class Store {
        private readonly string file;
        public readonly List<Profile> Items;
        public Store(string folder) {
            Directory.CreateDirectory(folder);file=Path.Combine(folder,"profiles.xml");
            if(File.Exists(file))using(var input=File.OpenRead(file)) Items=(List<Profile>)new XmlSerializer(typeof(List<Profile>)).Deserialize(input);
            else Items=new List<Profile>();
        }
        public Profile Find(string mode){return Items.SingleOrDefault(x=>x.Mode==mode);}
        public void Save() {
            string temp=file+".tmp";
            using(var output=File.Create(temp))new XmlSerializer(typeof(List<Profile>)).Serialize(output,Items);
            if(File.Exists(file))File.Replace(temp,file,file+".bak");else File.Move(temp,file);
        }
    }
    internal sealed class HyperV {
        readonly ManagementScope scope;
        readonly ManagementObject vsms;
        public HyperV(){scope=Wmi.Scope(Wmi.HyperV);vsms=Wmi.Service(scope,"Msvm_VirtualSystemManagementService");}
        static string PathOf(ManagementObject o){return o.Path.Path;}
        List<ManagementObject> SettingsList(ManagementObject vm) {
            string id=Wmi.Text(vm,"Name");
            return Wmi.Query(scope,"SELECT * FROM Msvm_VirtualSystemSettingData WHERE VirtualSystemIdentifier="+Wmi.Quote(id));
        }
        ManagementObject Settings(ManagementObject vm) {
            return Wmi.One(SettingsList(vm).Where(s=>Wmi.Text(s,"VirtualSystemType").Equals("Microsoft:Hyper-V:System:Realized",StringComparison.OrdinalIgnoreCase)),L.T("текущие настройки виртуальной машины"));
        }
        List<ManagementObject> Resources(ManagementObject vm,string cls) {return Wmi.Related(Settings(vm),cls);}
        ManagementObject OwnIdentity(Profile p) {
            Guid g;if(p==null||String.IsNullOrEmpty(p.Marker)||!p.Marker.StartsWith("WindowsSandboxManagerCS:",StringComparison.Ordinal)||!Guid.TryParse(p.Id,out g))throw new InvalidOperationException(L.T("Неверный ID профиля."));
            var vm=Wmi.One(Wmi.Query(scope,"SELECT * FROM Msvm_ComputerSystem WHERE Name="+Wmi.Quote(p.Id)),L.T("сохранённая VM"));
            var notes=Settings(vm)["Notes"] as string[];
            if(notes==null||!notes.Contains(p.Marker)||!Wmi.Text(vm,"ElementName").Equals(p.Name,StringComparison.Ordinal))throw new InvalidOperationException(L.T("Маркер VM не совпал. Изменения остановлены."));
            return vm;
        }
        public ManagementObject Own(Profile p) {
            var vm=OwnIdentity(p);
            if(!String.IsNullOrEmpty(p.Parent)) {
                var f=new FileInfo(p.Parent);
                if(!f.Exists||f.Length!=p.ParentSize||f.LastWriteTimeUtc.Ticks!=p.ParentWrite)throw new InvalidOperationException(L.T("Исходный VHDX изменён. Запуск и сброс остановлены."));
            }
            return vm;
        }
        public bool Off(Profile p){return Wmi.U(Own(p),"EnabledState")==3;}
        ManagementObject Default(string cls,string subtype) {
            var rows=Wmi.Query(scope,"SELECT * FROM "+cls+" WHERE ResourceSubType="+Wmi.Quote(subtype))
                .Where(o=>Wmi.Text(o,"InstanceID").EndsWith("Default",StringComparison.OrdinalIgnoreCase)).ToList();
            return Wmi.One(rows,L.T("стандартный ресурс ")+subtype);
        }
        ManagementObject Add(ManagementObject vm,ManagementBaseObject r,string cls,Func<ManagementObject,bool> filter){
            Wmi.Invoke(vsms,"AddResourceSettings","AffectedConfiguration",PathOf(Settings(vm)),"ResourceSettings",new string[]{Wmi.Embedded(r)});
            return Wmi.One(Resources(vm,cls).Where(filter),L.T("добавленный ресурс"));
        }
        void Modify(params ManagementObject[] r){Wmi.Invoke(vsms,"ModifyResourceSettings","ResourceSettings",r.Select(x=>Wmi.Embedded(x)).ToArray());}
        public void ValidateImportBase(string path){
            var info=Wmi.Invoke(Wmi.Service(scope,"Msvm_ImageManagementService"),"GetVirtualHardDiskSettingData","Path",path);
            string xml=Wmi.Text(info,"SettingData");
            string type=String.IsNullOrEmpty(xml)?"":DiskSetting(xml,"Type");
            if(String.IsNullOrEmpty(xml)||DiskSetting(xml,"Format")!="3"||(type!="2"&&type!="3")||!String.IsNullOrEmpty(DiskSetting(xml,"ParentPath")))
                throw new InvalidOperationException(L.T("Нужен самостоятельный фиксированный или динамический VHDX, не разностный."));
        }
        public void NewDisk(string file,long capacity,string parent,bool fixedDisk=false) {
            if(File.Exists(file))throw new InvalidOperationException(L.T("VHDX уже существует: ")+file);
            var disk=Wmi.New(scope,"Msvm_VirtualHardDiskSettingData");
            disk["Path"]=file;disk["Format"]=(ushort)3; disk["Type"]=(ushort)(parent==null?(fixedDisk?2:3):4);
            if(parent==null){disk["MaxInternalSize"]=(ulong)capacity;if(!fixedDisk)disk["BlockSize"]=(uint)(2*1024*1024);disk["LogicalSectorSize"]=(uint)512;disk["PhysicalSectorSize"]=(uint)4096;}
            else disk["ParentPath"]=parent;
            Wmi.Invoke(Wmi.Service(scope,"Msvm_ImageManagementService"),"CreateVirtualHardDisk","VirtualDiskSettingData",Wmi.Embedded(disk));
            if(!File.Exists(file))throw new IOException(L.T("VHDX не создан."));
        }
        public long DiskCapacity(string path){
            var info=Wmi.Invoke(Wmi.Service(scope,"Msvm_ImageManagementService"),"GetVirtualHardDiskSettingData","Path",path);
            string xml=Wmi.Text(info,"SettingData");
            long capacity;
            if(String.IsNullOrWhiteSpace(xml)||!Int64.TryParse(DiskSetting(xml,"MaxInternalSize"),System.Globalization.NumberStyles.Integer,System.Globalization.CultureInfo.InvariantCulture,out capacity)||capacity<=0)
                throw new IOException(L.T("Не удалось прочитать ёмкость VHDX."));
            return capacity;
        }
        public void VerifyFixed(Profile p){
            if(!p.FixedDisk)return;
            if(!String.IsNullOrEmpty(p.Parent)||Snapshots(p).Count!=0||!String.IsNullOrEmpty(p.Snapshot)||
                !String.Equals(ActiveDisk(p),Path.GetFullPath(p.Disk),StringComparison.OrdinalIgnoreCase))
                throw new InvalidOperationException(L.T("Фиксированный режим требует самостоятельного VHDX без контрольных точек."));
            var info=Wmi.Invoke(Wmi.Service(scope,"Msvm_ImageManagementService"),"GetVirtualHardDiskSettingData","Path",p.Disk);
            string xml=Wmi.Text(info,"SettingData");
            if(String.IsNullOrEmpty(xml)||DiskSetting(xml,"Type")!="2"||!String.IsNullOrEmpty(DiskSetting(xml,"ParentPath")))
                throw new InvalidOperationException(L.T("Фиксированный режим требует самостоятельного VHDX без контрольных точек."));
        }
        public Profile Create(string mode,string folder,string disk,string parent,int ram,int cpus,bool ready) {
            if(!File.Exists(disk))throw new IOException(L.T("VHDX отсутствует."));
            string tag=Guid.NewGuid().ToString("N"),name="WSM-CS-"+mode+"-"+tag.Substring(0,10),marker="WindowsSandboxManagerCS:"+tag;
            var data=Wmi.New(scope,"Msvm_VirtualSystemSettingData");
            data["ElementName"]=name;data["VirtualSystemSubType"]="Microsoft:Hyper-V:SubType:2";data["Notes"]=new string[]{marker};
            data["ConfigurationDataRoot"]=folder;data["SnapshotDataRoot"]=folder;data["SwapFileDataRoot"]=folder;
            Wmi.Optional(data,"AutomaticSnapshotsEnabled",false);Wmi.Optional(data,"SecureBootEnabled",true);
            Wmi.Invoke(vsms,"DefineSystem","SystemSettings",Wmi.Embedded(data));
            var vm=Wmi.One(Wmi.Query(scope,"SELECT * FROM Msvm_ComputerSystem WHERE ElementName="+Wmi.Quote(name)),L.T("созданная VM"));
            var p=new Profile{Mode=mode,Id=Wmi.Text(vm,"Name"),Name=name,Marker=marker,Folder=folder,Disk=disk,Parent=parent,Ready=ready};
            if(parent!=null){var f=new FileInfo(parent);p.ParentSize=f.Length;p.ParentWrite=f.LastWriteTimeUtc.Ticks;}
            vm=Own(p);
            var sd=Settings(vm);Wmi.Optional(sd,"AutomaticSnapshotsEnabled",false);Wmi.Optional(sd,"SecureBootEnabled",true);
            Wmi.Invoke(vsms,"ModifySystemSettings","SystemSettings",Wmi.Embedded(sd));
            sd=Settings(vm);if(Wmi.Has(sd,"AutomaticSnapshotsEnabled")&&Wmi.B(sd,"AutomaticSnapshotsEnabled"))throw new InvalidOperationException(L.T("Не удалось отключить автоматические снимки VM."));
            SetResources(p,ram,cpus);
            var controllers=Resources(vm,"Msvm_ResourceAllocationSettingData").Where(x=>Wmi.Text(x,"ResourceSubType")=="Microsoft:Hyper-V:Synthetic SCSI Controller").ToList();
            ManagementObject controller;
            if(controllers.Count==0) {
                var r=Default("Msvm_ResourceAllocationSettingData","Microsoft:Hyper-V:Synthetic SCSI Controller");
                controller=Add(vm,r,"Msvm_ResourceAllocationSettingData",x=>Wmi.Text(x,"ResourceSubType")=="Microsoft:Hyper-V:Synthetic SCSI Controller");
            } else controller=controllers[0];
            var drive=Default("Msvm_ResourceAllocationSettingData","Microsoft:Hyper-V:Synthetic Disk Drive");
            drive["Parent"]=PathOf(controller);drive["AddressOnParent"]="0";
            var virtualDrive=Add(vm,drive,"Msvm_ResourceAllocationSettingData",x=>Wmi.Text(x,"ResourceSubType")=="Microsoft:Hyper-V:Synthetic Disk Drive");
            var resource=Default("Msvm_StorageAllocationSettingData","Microsoft:Hyper-V:Virtual Hard Disk");
            resource["Parent"]=PathOf(virtualDrive);resource["HostResource"]=new string[]{disk};
            Add(vm,resource,"Msvm_StorageAllocationSettingData",x=>Wmi.Text(x,"ResourceSubType")=="Microsoft:Hyper-V:Virtual Hard Disk");
            return p;
        }
        public void SetResources(Profile p,int ram,int cpus){
            var vm=Own(p);if(Wmi.U(vm,"EnabledState")!=3)throw new InvalidOperationException(L.T("Сначала выключите VM."));
            var m=Wmi.One(Resources(vm,"Msvm_MemorySettingData"),L.T("память VM"));var c=Wmi.One(Resources(vm,"Msvm_ProcessorSettingData"),L.T("процессоры VM"));
            m["VirtualQuantity"]=(ulong)ram;m["Reservation"]=(ulong)ram;m["Limit"]=(ulong)ram;Wmi.Optional(m,"DynamicMemoryEnabled",false);
            c["VirtualQuantity"]=(ulong)cpus;Modify(m,c);
        }
        public List<ManagementObject> Switches(){return Wmi.Query(scope,"SELECT * FROM Msvm_VirtualEthernetSwitch");}
        public void Network(Profile p,bool enabled,string switchId) {
            var vm=Own(p);if(Wmi.U(vm,"EnabledState")!=3)throw new InvalidOperationException(L.T("Сначала выключите VM."));
            var links=Resources(vm,"Msvm_EthernetPortAllocationSettingData");
            if(links.Count>0)Wmi.Invoke(vsms,"RemoveResourceSettings","ResourceSettings",links.Select(PathOf).ToArray());
            if(Resources(vm,"Msvm_EthernetPortAllocationSettingData").Count!=0)throw new InvalidOperationException(L.T("Не удалось подтвердить отключение сетевых подключений."));
            if(!enabled)return;
            var sw=Wmi.One(Switches().Where(x=>Wmi.Text(x,"Name")==switchId),L.T("сетевой коммутатор"));
            var adapters=Resources(vm,"Msvm_SyntheticEthernetPortSettingData");
            ManagementObject adapter;
            if(adapters.Count==0) {
                var def=Default("Msvm_SyntheticEthernetPortSettingData","Microsoft:Hyper-V:Synthetic Ethernet Port");
                Wmi.Optional(def,"VirtualSystemIdentifiers",new string[]{"{"+Guid.NewGuid().ToString()+"}"});
                adapter=Add(vm,def,"Msvm_SyntheticEthernetPortSettingData",x=>true);
            }else adapter=Wmi.One(adapters,L.T("виртуальный сетевой адаптер"));
            var link=Default("Msvm_EthernetPortAllocationSettingData","Microsoft:Hyper-V:Ethernet Connection");
            link["Parent"]=PathOf(adapter);link["HostResource"]=new string[]{PathOf(sw)};
            Add(vm,link,"Msvm_EthernetPortAllocationSettingData",x=>Wmi.Text(x,"ResourceSubType")=="Microsoft:Hyper-V:Ethernet Connection");
        }
        public void RequireTpm(Profile p) {
            if(!Deployment.IsWindows11(p.Mode))return;
            var vm=Own(p);var sd=Settings(vm);
            if(!Wmi.B(sd,"SecureBootEnabled"))throw new InvalidOperationException(L.T("Включите Secure Boot (Microsoft Windows) в настройках этой VM."));
            var sec=Resources(vm,"Msvm_SecuritySettingData");
            if(sec.Count==0)sec=Wmi.Related(vm,"Msvm_SecuritySettingData");
            if(sec.Count!=1||!Wmi.Has(sec[0],"TpmEnabled")||!Wmi.B(sec[0],"TpmEnabled"))
                throw new InvalidOperationException(L.T("Включите TPM один раз в Диспетчере Hyper-V: ")+p.Name+L.T(" → Параметры → Безопасность → Включить доверенный платформенный модуль. Затем запустите снова."));
        }
        List<ManagementObject> Snapshots(Profile p) {
            return SettingsList(Own(p)).Where(x=>Wmi.Text(x,"VirtualSystemType").StartsWith("Microsoft:Hyper-V:Snapshot",StringComparison.OrdinalIgnoreCase)).ToList();
        }
        public void BeginSnapshot(Profile p,Store store) {
            if(p.FixedDisk)throw new InvalidOperationException(L.T("Фиксированный режим требует самостоятельного VHDX без контрольных точек."));
            if(Snapshots(p).Count!=0)throw new InvalidOperationException(L.T("У VM уже есть контрольные точки. Автоматический сброс не будет изменять чужие точки."));
            var vm=Own(p);Wmi.Invoke(Wmi.Service(scope,"Msvm_VirtualSystemSnapshotService"),"CreateSnapshot","AffectedSystem",PathOf(vm),"SnapshotType",(ushort)2);
            var s=Wmi.One(Snapshots(p),L.T("новая контрольная точка"));p.Snapshot=Wmi.Text(s,"InstanceID");store.Save();
        }
        public void Reset(Profile p,Store store) {
            if(String.IsNullOrEmpty(p.Snapshot)||!Off(p))return;
            var points=Snapshots(p);
            var snap=Wmi.One(points.Where(x=>Wmi.Text(x,"InstanceID")==p.Snapshot),L.T("контрольная точка этого сеанса"));
            if(points.Count!=1)throw new InvalidOperationException(L.T("Есть сторонние контрольные точки; сброс остановлен."));
            var service=Wmi.Service(scope,"Msvm_VirtualSystemSnapshotService");
            Wmi.Invoke(service,"ApplySnapshot","Snapshot",PathOf(snap));
            snap=Wmi.One(Snapshots(p).Where(x=>Wmi.Text(x,"InstanceID")==p.Snapshot),L.T("восстановленная контрольная точка"));
            Wmi.Invoke(service,"DestroySnapshot","AffectedSnapshot",PathOf(snap));
            if(p.LabSession&&(Snapshots(p).Count!=0||!String.Equals(ActiveDisk(p),Path.GetFullPath(p.Disk),StringComparison.OrdinalIgnoreCase)))
                throw new InvalidOperationException(L.T("Восстановление защищённой базы не подтверждено. Обычный запуск заблокирован."));
            p.Snapshot=null;p.LabSession=false;store.Save();
        }
        public string ActiveDisk(Profile p) {
            var vm=Own(p);if(Wmi.U(vm,"EnabledState")!=3)throw new InvalidOperationException(L.T("VM должна быть выключена."));
            var r=Wmi.One(Resources(vm,"Msvm_StorageAllocationSettingData").Where(x=>Wmi.Text(x,"ResourceSubType")=="Microsoft:Hyper-V:Virtual Hard Disk"),L.T("активный виртуальный диск"));
            var files=r["HostResource"] as string[];if(files==null||files.Length!=1)throw new InvalidOperationException(L.T("Неоднозначный VHDX."));
            string path=Path.GetFullPath(files[0]),folder=Path.GetFullPath(p.Folder).TrimEnd('\\')+"\\";
            if(!path.StartsWith(folder,StringComparison.OrdinalIgnoreCase)||!File.Exists(path)||(!path.EndsWith(".vhdx",StringComparison.OrdinalIgnoreCase)&&!path.EndsWith(".avhdx",StringComparison.OrdinalIgnoreCase))||(File.GetAttributes(path)&FileAttributes.ReparsePoint)!=0)
                throw new InvalidOperationException(L.T("Активный диск находится вне папки этой VM."));
            NativeTools.SafeFolder(Path.GetDirectoryName(path));return path;
        }
        static string DiskSetting(string xml,string name) {
            var doc=XDocument.Parse(xml);
            var properties=doc.Descendants().Where(x=>x.Name.LocalName.Equals("PROPERTY",StringComparison.OrdinalIgnoreCase)&&String.Equals((string)x.Attribute("NAME"),name,StringComparison.OrdinalIgnoreCase)).ToList();
            if(properties.Count!=1)throw new InvalidOperationException("VHDX metadata unavailable: "+name);
            var value=properties[0].Elements().FirstOrDefault(x=>x.Name.LocalName=="VALUE");
            return value!=null?value.Value:"";
        }
        // Only a standalone base created by this launcher may be serviced or compacted.
        public string RequireStandaloneBase(Profile p) {
            if(p==null||!p.Ready||!String.IsNullOrEmpty(p.Parent)||p.LabSession)
                throw new InvalidOperationException(L.T("Оптимизация доступна только для собственной установленной базы, не импортированного образа."));
            if(!Off(p)||Snapshots(p).Count!=0||!String.IsNullOrEmpty(p.Snapshot))
                throw new InvalidOperationException(L.T("Выключите VM и завершите сброс сеанса перед оптимизацией."));
            string path=ActiveDisk(p);
            if(!String.Equals(path,Path.GetFullPath(p.Disk),StringComparison.OrdinalIgnoreCase)||!String.Equals(Path.GetFileName(path),"system.vhdx",StringComparison.OrdinalIgnoreCase))
                throw new InvalidOperationException(L.T("Активный диск не совпадает с собственной базой."));
            // Refuse if the same path appears in more than one Hyper-V disk allocation.
            var allocations=Wmi.Query(scope,"SELECT * FROM Msvm_StorageAllocationSettingData")
                .Where(x=>Wmi.Text(x,"ResourceSubType")=="Microsoft:Hyper-V:Virtual Hard Disk")
                .Where(x=>{var files=x["HostResource"] as string[];return files!=null&&files.Any(f=>String.Equals(f,path,StringComparison.OrdinalIgnoreCase));}).ToList();
            if(allocations.Count!=1)throw new InvalidOperationException(L.T("VHDX используется вне единственной собственной VM; оптимизация остановлена."));
            var info=Wmi.Invoke(Wmi.Service(scope,"Msvm_ImageManagementService"),"GetVirtualHardDiskSettingData","Path",path);
            string xml=Wmi.Text(info,"SettingData");
            if(String.IsNullOrWhiteSpace(xml)||DiskSetting(xml,"Format")!="3"||DiskSetting(xml,"Type")!="3"||!String.IsNullOrEmpty(DiskSetting(xml,"ParentPath")))
                throw new InvalidOperationException(L.T("Не подтверждён самостоятельный динамический VHDX."));
            return path;
        }
        public void VerifyMaintenanceFinished(Profile p) {
            string path=RequireStandaloneBase(p);
            if(Process.GetProcessesByName("dism").Length!=0||
                Wmi.Query(scope,"SELECT * FROM Msvm_ConcreteJob").Any(j=>Wmi.U(j,"JobState")>=2&&Wmi.U(j,"JobState")<=6))
                throw new InvalidOperationException(L.T("Ещё выполняется DISM или задание Hyper-V. Дождитесь его завершения."));
            using(var probe=new AttachedDisk(path,false,true))probe.DiskNumber();
        }
        public void CompactBase(Profile p,string path) {
            // Called while the verified base is attached read-only. A full compact
            // can then use free-space information and reclaim unused blocks.
            if(!Off(p)||Snapshots(p).Count!=0||!String.IsNullOrEmpty(p.Snapshot)||!String.Equals(ActiveDisk(p),path,StringComparison.OrdinalIgnoreCase))
                throw new InvalidOperationException(L.T("Состояние базы изменилось; уплотнение отменено."));
            Wmi.Invoke(Wmi.Service(scope,"Msvm_ImageManagementService"),"CompactVirtualHardDisk","Path",path,"Mode",(ushort)0);
        }
        // Hyper-V host policy is read, never changed globally by this app.
        void RequireBasicSession(){
            var settings=Wmi.One(Wmi.Query(scope,"SELECT * FROM Msvm_VirtualSystemManagementServiceSettingData"),L.T("политика Hyper-V"));
            if(!Wmi.Has(settings,"EnhancedSessionModeEnabled")||settings["EnhancedSessionModeEnabled"]==null||
                Wmi.B(settings,"EnhancedSessionModeEnabled"))
                throw new InvalidOperationException(L.T("Для Malware LAB отключите «Разрешить расширенный режим сеанса» в параметрах Hyper-V → Политика расширенного режима сеанса (сервер). Лаунчер не меняет настройки всего хоста."));
        }
        void SetIntegrationOff(Profile p,string cls){
            var vm=Own(p);var setting=Wmi.One(Resources(vm,cls),cls);
            if(!Wmi.Has(setting,"EnabledState"))throw new InvalidOperationException(cls);
            if(Wmi.U(setting,"EnabledState")!=3){setting["EnabledState"]=(ushort)3;Modify(setting);}
            VerifyIntegrationOff(vm,cls);
        }
        void VerifyIntegrationOff(ManagementObject vm,string cls){
            var s=Wmi.One(Resources(vm,cls),cls);
            if(!Wmi.Has(s,"EnabledState")||Wmi.U(s,"EnabledState")!=3)
                throw new InvalidOperationException(L.T("Канал интеграции не отключён: ")+cls);
        }
        void VerifyNoExternalDevices(ManagementObject vm){
            var storage=Resources(vm,"Msvm_StorageAllocationSettingData");
            var attached=storage.Where(x=>{var files=x["HostResource"] as string[];return files!=null&&files.Any(f=>!String.IsNullOrWhiteSpace(f));}).ToList();
            if(attached.Count!=1||Wmi.Text(attached[0],"ResourceSubType")!="Microsoft:Hyper-V:Virtual Hard Disk")
                throw new InvalidOperationException(L.T("В Malware LAB разрешён только один системный VHDX. Отключите дополнительные диски и ISO."));
            foreach(var r in Resources(vm,"Msvm_ResourceAllocationSettingData")){
                string subtype=Wmi.Text(r,"ResourceSubType").ToLowerInvariant();
                if(subtype.Contains("gpu")||subtype.Contains("remote fx")||subtype.Contains("remotefx")||
                    subtype.Contains("pciexpress")||subtype.Contains("pci express")||subtype.Contains("fibre channel")||
                    subtype.Contains("physical disk")||subtype.Contains("usb")||subtype.Contains("passthrough"))
                    throw new InvalidOperationException(L.T("Обнаружено дополнительное устройство: ")+subtype);
                if(subtype.Contains("serial")||subtype.Contains("com port")){
                    foreach(string property in new[]{"HostResource","Connection"}){
                        var values=Wmi.Has(r,property)?r[property] as string[]:null;
                        if(values!=null&&values.Any(v=>!String.IsNullOrWhiteSpace(v)))throw new InvalidOperationException(L.T("Отключите перенаправленные последовательные порты."));
                    }
                }
            }
        }
        void VerifyNoNetwork(ManagementObject vm){
            foreach(string cls in new[]{"Msvm_EthernetPortAllocationSettingData","Msvm_SyntheticEthernetPortSettingData","Msvm_EmulatedEthernetPortSettingData"})
                if(Resources(vm,cls).Count!=0)throw new InvalidOperationException(L.T("Не подтверждено полное отключение сетевых адаптеров."));
        }
        public void PrepareLab(Profile p){
            RequireBasicSession();
            if(!Off(p)||!p.Ready||p.FixedDisk||p.MaintenancePending||p.LabSession)
                throw new InvalidOperationException(L.T("Malware LAB требует готовую выключенную VM с динамической собственной базой."));
            RequireStandaloneBase(p);
            var vm=Own(p);VerifyNoExternalDevices(vm);
            Network(p,false,null);
            foreach(string cls in new[]{"Msvm_SyntheticEthernetPortSettingData","Msvm_EmulatedEthernetPortSettingData"}){
                var adapters=Resources(vm,cls);
                if(adapters.Count>0)Wmi.Invoke(vsms,"RemoveResourceSettings","ResourceSettings",adapters.Select(PathOf).ToArray());
            }
            VerifyNoNetwork(vm);
            SetIntegrationOff(p,"Msvm_GuestServiceInterfaceComponentSettingData");
            SetIntegrationOff(p,"Msvm_KvpExchangeComponentSettingData");
            VerifyLabIsolation(p,false);
        }
        public void CancelLabPreparation(Profile p,Store store){
            // Only during failed preparation, before any guest start was requested.
            if(p.LabSession&&String.IsNullOrEmpty(p.Snapshot)&&Off(p)&&Snapshots(p).Count==0&&
                String.Equals(ActiveDisk(p),Path.GetFullPath(p.Disk),StringComparison.OrdinalIgnoreCase)){
                p.LabSession=false;store.Save();
            }
        }
        public void VerifyLabIsolation(Profile p,bool requireCheckpoint){
            RequireBasicSession();var vm=Own(p);
            VerifyNoNetwork(vm);VerifyNoExternalDevices(vm);
            VerifyIntegrationOff(vm,"Msvm_GuestServiceInterfaceComponentSettingData");
            VerifyIntegrationOff(vm,"Msvm_KvpExchangeComponentSettingData");
            if(requireCheckpoint){
                var points=Snapshots(p);
                if(!p.LabSession||String.IsNullOrEmpty(p.Snapshot)||points.Count!=1||
                    Wmi.Text(points[0],"InstanceID")!=p.Snapshot)throw new InvalidOperationException(L.T("Защитная контрольная точка не подтверждена."));
                if(Wmi.U(vm,"EnabledState")==3){
                    string path=ActiveDisk(p);
                    if(String.Equals(path,Path.GetFullPath(p.Disk),StringComparison.OrdinalIgnoreCase))
                        throw new InvalidOperationException(L.T("Сеанс не использует отдельный слой записи."));
                    var info=Wmi.Invoke(Wmi.Service(scope,"Msvm_ImageManagementService"),"GetVirtualHardDiskSettingData","Path",path);
                    string xml=Wmi.Text(info,"SettingData");
                    if(String.IsNullOrWhiteSpace(xml)||DiskSetting(xml,"Type")!="4"||
                        !String.Equals(Path.GetFullPath(DiskSetting(xml,"ParentPath")),Path.GetFullPath(p.Disk),StringComparison.OrdinalIgnoreCase))
                        throw new InvalidOperationException(L.T("Сеанс не использует отдельный слой записи."));
                }
            }
        }
        public void EmergencyOff(Profile p){
            // Identity only: damage to a disk must not prevent an emergency stop.
            var vm=OwnIdentity(p);
            if(Wmi.U(vm,"EnabledState")!=3)Wmi.Invoke(vm,"RequestStateChange","RequestedState",(ushort)3);
            for(int i=0;i<40;i++){
                if(Wmi.U(OwnIdentity(p),"EnabledState")==3)return;
                Thread.Sleep(250);
            }
            throw new InvalidOperationException(L.T("Не удалось подтвердить аварийное отключение. Проверьте Диспетчер Hyper-V."));
        }
        public void Start(Profile p){if(p.MaintenancePending)throw new InvalidOperationException(L.T("Предыдущая оптимизация не завершилась. Проверьте Hyper-V и повторите оптимизацию."));var vm=Own(p);if(Wmi.U(vm,"EnabledState")==3)Wmi.Invoke(vm,"RequestStateChange","RequestedState",(ushort)2);Connect(p);}
        public void Connect(Profile p){Own(p);Process.Start(new ProcessStartInfo(NativeTools.Sys("vmconnect.exe"),"localhost "+NativeTools.Arg(p.Name)){UseShellExecute=true});}
        public void Stop(Profile p){
            var vm=Own(p);var component=Wmi.One(Wmi.Related(vm,"Msvm_ShutdownComponent"),L.T("служба завершения работы гостя"));
            Wmi.Invoke(component,"InitiateShutdown","Force",false,"Reason","Windows Sandbox Manager");
        }
    }
}
