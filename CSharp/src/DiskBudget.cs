using System;
using System.Drawing;
using System.IO;
using System.Windows.Forms;

namespace WindowsSandboxManager {
    internal sealed class DiskOptions {
        public int CapacityGiB,HostLimitGiB;
        public bool Fixed;
        public DiskOptions Copy(){return new DiskOptions{CapacityGiB=CapacityGiB,HostLimitGiB=HostLimitGiB,Fixed=Fixed};}
        public static int Minimum(string mode){return Deployment.IsWindows11(mode)?64:32;}
        public static DiskOptions Default(string mode){return new DiskOptions{CapacityGiB=Deployment.IsWindows11(mode)?64:40};}
        public long CapacityBytes{get{return CapacityGiB*NativeTools.GB;}}
        public long HostLimitBytes{get{return HostLimitGiB*NativeTools.GB;}}
        public void Validate(string mode,int ramMiB){
            if(CapacityGiB<Minimum(mode)||CapacityGiB>2048||HostLimitGiB<0||HostLimitGiB>16384)
                throw new InvalidOperationException(L.T("Недопустимый размер виртуального диска или бюджета."));
            if(Fixed&&HostLimitGiB>0&&HostLimitBytes<CapacityBytes+(long)ramMiB*1024*1024+2*NativeTools.GB)
                throw new InvalidOperationException(L.T("Для фиксированного VHDX бюджет должен включать всю ёмкость диска, ОЗУ и запас 2 ГиБ."));
        }
    }
    internal static class DiskBudget {
        // A host budget is a monitored threshold, NOT an OS-enforced folder quota.
        public static long GuardMargin(long limit){return Math.Max(NativeTools.GB/4,Math.Min(2*NativeTools.GB,limit/10));}
        public static bool Near(long used,long limit){return limit>0&&used>=Math.Max(0,limit-GuardMargin(limit));}
        public static long Used(string folder,string parent){
            if(!Directory.Exists(folder))throw new DirectoryNotFoundException(folder);
            long result=NativeTools.FolderBytes(folder,false);
            if(!String.IsNullOrEmpty(parent)){
                if(!File.Exists(parent))throw new FileNotFoundException(parent);
                string prefix=Path.GetFullPath(folder).TrimEnd('\\')+"\\";
                if(!Path.GetFullPath(parent).StartsWith(prefix,StringComparison.OrdinalIgnoreCase))result=checked(result+NativeTools.FileBytes(parent));
            }
            return result;
        }
        public static long Used(Profile p){return Used(p.Folder,p.Parent);}
        public static void Check(long used,long limit){
            if(Near(used,limit))throw new IOException(String.Format(L.T("Бюджет хоста слишком мал: занято {0:0.00} / {1:0.00} ГиБ. Увеличьте бюджет или освободите место; запуск отменён."),used/(double)NativeTools.GB,limit/(double)NativeTools.GB));
        }
        public static void CheckProfile(Profile p){if(p.HostLimitBytes>0)Check(Used(p),p.HostLimitBytes);}
        public static void SelfTest(){
            if(DiskOptions.Minimum("win11-21h2")!=64||DiskOptions.Minimum("win10")!=32||DiskOptions.Default("win11").CapacityBytes!=64*NativeTools.GB||
                Near(5*NativeTools.GB,0)||Near(7*NativeTools.GB,10*NativeTools.GB)||!Near(9*NativeTools.GB,10*NativeTools.GB))
                throw new Exception("Disk limit test");
            bool blocked=false;try{Check(10*NativeTools.GB,10*NativeTools.GB);}catch(IOException){blocked=true;}
            if(!blocked)throw new Exception("Host budget check");
        }
    }
    internal sealed class DiskOptionsDialog:Form {
        public DiskOptions Result{get;private set;}
        public DiskOptionsDialog(string mode,DiskOptions current,bool existing,long actualCapacity,int memory){
            Text=L.T("Диск и бюджет");ClientSize=new Size(630,392);StartPosition=FormStartPosition.CenterParent;
            FormBorderStyle=FormBorderStyle.FixedDialog;MaximizeBox=false;MinimizeBox=false;
            AutoScaleMode=AutoScaleMode.Dpi;Font=new Font("Segoe UI",10);BackColor=ModernTheme.Background;ForeColor=ModernTheme.Text;
            Controls.Add(new Label{Text=L.T("Хранилище виртуальной машины"),Font=new Font("Segoe UI Semibold",18),Location=new Point(18,14),Size=new Size(594,39)});
            Controls.Add(new Label{Text=L.T("Максимальная ёмкость виртуального диска, ГиБ"),Location=new Point(18,70),Size=new Size(435,28)});
            var cap=new NumericUpDown{Location=new Point(460,66),Size=new Size(151,31),Minimum=existing?0:DiskOptions.Minimum(mode),Maximum=existing?16384:2048,Increment=1,BackColor=ModernTheme.Panel,ForeColor=ModernTheme.Text,Enabled=!existing};
            cap.Value=existing?Math.Min(cap.Maximum,(decimal)Math.Ceiling(actualCapacity/(double)NativeTools.GB)):Math.Max(cap.Minimum,Math.Min(cap.Maximum,current.CapacityGiB));Controls.Add(cap);
            Controls.Add(new Label{Text=existing?L.T("Ёмкость существующего VHDX не меняется."):L.T("Динамический VHDX растёт по мере записи до выбранной ёмкости. Минимум зависит от Windows."),ForeColor=ModernTheme.Muted,Location=new Point(18,106),Size=new Size(594,42)});
            Controls.Add(new Label{Text=L.T("Бюджет места на хосте, ГиБ (0 — отключён)"),Location=new Point(18,157),Size=new Size(435,28)});
            var budget=new NumericUpDown{Location=new Point(460,153),Size=new Size(151,31),Minimum=0,Maximum=16384,Value=Math.Min(16384,Math.Max(0,current.HostLimitGiB)),BackColor=ModernTheme.Panel,ForeColor=ModernTheme.Text};Controls.Add(budget);
            Controls.Add(new Label{Text=L.T("При приближении к бюджету лаунчер блокирует запуск или запрашивает штатное выключение. Это не жёсткая квота папки."),ForeColor=Color.FromArgb(255,196,115),Location=new Point(18,193),Size=new Size(594,55)});
            var fixedBox=new CheckBox{Text=L.T("Фиксированный VHDX (без контрольных точек)"),Checked=current.Fixed,Enabled=!existing,Location=new Point(18,254),Size=new Size(594,27)};Controls.Add(fixedBox);
            Controls.Add(new Label{Text=L.T("Фиксированный VHDX сразу занимает выбранную ёмкость плюс служебные данные. Дополнительные файлы VM учитываются отдельно."),ForeColor=ModernTheme.Muted,Location=new Point(18,285),Size=new Size(594,54)});
            var ok=new PolishedButton{Primary=true,Text=L.T("Применить"),Location=new Point(18,346),Size=new Size(294,37)};
            var cancel=new PolishedButton{Text=L.T("Отмена"),DialogResult=DialogResult.Cancel,Location=new Point(320,346),Size=new Size(292,37)};
            ok.Click+=(o,e)=>{
                try{
                    var value=new DiskOptions{CapacityGiB=(int)cap.Value,HostLimitGiB=(int)budget.Value,Fixed=fixedBox.Checked};
                    if(!existing)value.Validate(mode,memory);
                    else if(value.Fixed&&value.HostLimitGiB>0&&value.HostLimitBytes<actualCapacity+(long)memory*1024*1024+2*NativeTools.GB)
                        throw new InvalidOperationException(L.T("Для фиксированного VHDX бюджет должен включать всю ёмкость диска, ОЗУ и запас 2 ГиБ."));
                    Result=value;DialogResult=DialogResult.OK;
                }catch(Exception ex){MessageBox.Show(this,ex.Message);}
            };
            Controls.Add(ok);Controls.Add(cancel);AcceptButton=ok;CancelButton=cancel;
        }
    }
}
