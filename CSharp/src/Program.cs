using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.IO;
using System.Linq;
using System.Management;
using System.Security.Principal;
using System.Threading;
using System.Windows.Forms;
using System.Xml.Linq;

namespace WindowsSandboxManager {
    internal static class Program {
        [STAThread] static void Main(string[] args){
            if(args.Length==1&&args[0]=="--guest-appearance"){Environment.ExitCode=NativeAppearance.GuestRun();return;}
            if(args.Length==1&&args[0]=="--self-test"){Environment.ExitCode=SelfTest.Run();return;}
            Application.EnableVisualStyles();Application.SetCompatibleTextRenderingDefault(false);
            string settingsRoot=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"WindowsSandboxManagerCS");
            L.Load(settingsRoot);ModernTheme.Load(settingsRoot);
            if(args.Length==1&&args[0]=="--guest-lab"){Application.Run(new GuestLabForm());return;}
            if(!new WindowsPrincipal(WindowsIdentity.GetCurrent()).IsInRole(WindowsBuiltInRole.Administrator)){MessageBox.Show(L.T("Для Hyper-V требуются права администратора."),"Windows Sandbox Manager");return;}
            bool owned;
            using(var mutex=new Mutex(true,@"Local\WindowsSandboxManagerCS",out owned)){
                if(!owned){MessageBox.Show(L.T("Лаунчер уже открыт."));return;}
                int initial=-1;bool lab=false;
                if(args.Length==2&&(args[0]=="--open-profile"||args[0]=="--open-lab")){
                    initial=Array.IndexOf(new[]{"native","win10","win11","win11-21h2"},args[1]);lab=initial>=0&&args[0]=="--open-lab";
                }
                try{Application.Run(new MainForm(initial,lab));}
                catch(Exception e){MessageBox.Show(e.Message,"Windows Sandbox Manager",MessageBoxButtons.OK,MessageBoxIcon.Error);}
            }
        }
    }
    internal sealed class Host {
        public long Total,Free;public int CPUs,Cores;
        public static Host Read(){
            var s=Wmi.Scope(@"root\cimv2");
            var system=Wmi.One(Wmi.Query(s,"SELECT TotalPhysicalMemory,NumberOfLogicalProcessors FROM Win32_ComputerSystem"),L.T("ресурсы хоста"));
            var os=Wmi.One(Wmi.Query(s,"SELECT FreePhysicalMemory FROM Win32_OperatingSystem"),L.T("память хоста"));
            return new Host{Total=(long)(Wmi.U(system,"TotalPhysicalMemory")/(1024*1024)),Free=(long)(Wmi.U(os,"FreePhysicalMemory")/1024),CPUs=(int)Wmi.U(system,"NumberOfLogicalProcessors"),
                Cores=Wmi.Query(s,"SELECT NumberOfCores FROM Win32_Processor").Sum(p=>(int)Wmi.U(p,"NumberOfCores"))};
        }
        public static int Limit(long mb){return (int)Math.Max(0,Math.Min(1048576,((mb-1024)/512)*512));}
        public void Verify(string mode,int ram,int cpu){
            int min=Deployment.IsWindows11(mode)?4096:2048;
            if(ram<min||ram>Limit(Total)||Free<ram+512)throw new InvalidOperationException(L.T("Недостаточно оперативной памяти: проверьте доступную ОЗУ и резерв для основной Windows."));
            if(mode!="native"&&(cpu< (Deployment.IsWindows11(mode)?2:1)||cpu>CPUs))throw new InvalidOperationException(L.T("Недопустимое число vCPU."));
        }
    }
    internal static class NativeSandbox {
        public static XDocument Configuration(int ram,bool net,bool cam,bool mic,bool files){
            if(ram<2048)throw new ArgumentOutOfRangeException("ram");
            return new XDocument(new XElement("Configuration",
                new XElement("MemoryInMB",ram),
                new XElement("Networking",net?"Default":"Disable"),
                new XElement("VideoInput",cam?"Enable":"Disable"),
                new XElement("AudioInput",mic?"Enable":"Disable"),
                new XElement("ClipboardRedirection",files?"Enable":"Disable"),
                new XElement("PrinterRedirection","Disable")));
        }
        public static void Open(string folder,int ram,bool net,bool cam,bool mic,bool files,AppearanceOptions appearance){
            string exe=NativeTools.Sys("WindowsSandbox.exe");
            if(!File.Exists(exe))throw new InvalidOperationException(L.T("Включите компонент Windows Sandbox и перезагрузите компьютер. Нужна поддерживаемая редакция Windows."));
            var config=Configuration(ram,net,cam,mic,files);
            string file;
            if(appearance!=null&&appearance.HasChanges)file=NativeAppearance.Prepare(folder,config,appearance);
            else{file=Path.Combine(folder,"OriginalSandbox.wsb");config.Save(file);}
            Process.Start(new ProcessStartInfo(file){UseShellExecute=true});
        }
    }
    internal sealed class SwitchChoice {
        public string Id,Name;
        public override string ToString(){return Name;}
    }
    internal sealed class MainForm : Form {
        readonly string root=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"WindowsSandboxManagerCS");
        readonly Store store;
        readonly LauncherPreferences preferences;
        readonly Dictionary<Control,Rectangle> designBounds=new Dictionary<Control,Rectangle>();
        readonly Dictionary<Control,Font> designFonts=new Dictionary<Control,Font>();
        readonly Dictionary<Control,Font> scaledFonts=new Dictionary<Control,Font>();
        readonly Button settingsButton=new PolishedButton(),fullScreenButton=new PolishedButton(),labButton=new PolishedButton();
        readonly MalwareLabPage labPage;bool labVisible;
        readonly System.Windows.Forms.Timer pageTimer=new System.Windows.Forms.Timer();
        readonly FrameMotion pageMotion=new FrameMotion();
        int pageFrom,pageTo;
        readonly object launchGuard=new object();
        volatile bool emergencyRequested;bool emergencyBusy;
        readonly ToolTip tips=new ToolTip();
        bool layoutReady,fullScreen,changingWindow,applyingSettings;
        Rectangle beforeFullScreenBounds;
        Size beforeFullScreenMinimum;
        FormWindowState beforeFullScreenState=FormWindowState.Normal;
        readonly ComboBox modes=new ComboBox(),switches=new ComboBox(),language=new ComboBox();
        readonly Label sub=new Label(),systemLabel=new Label(),ramLabel=new Label(),languageLabel=new Label(),settingsTitle=new Label();
        readonly AnimatedTitle selectedTitle=new AnimatedTitle();
        readonly TabRail tabRail=new TabRail();
        readonly NumericUpDown ram=new NumericUpDown(),cpu=new NumericUpDown();
        readonly CheckBox internet=new SwitchCheckBox(),camera=new SwitchCheckBox(),mic=new SwitchCheckBox(),drag=new SwitchCheckBox(),clean=new SwitchCheckBox();
        readonly Label hostInfo=new Label(),modeInfo=new Label(),state=new Label(),diskInfo=new Label(),error=new Label(),appearanceInfo=new Label();
        readonly Button deploy=new PolishedButton(),import=new PolishedButton(),finish=new PolishedButton(),start=new PolishedButton(),stop=new PolishedButton(),refresh=new PolishedButton(),manager=new PolishedButton(),autoWindows=new PolishedButton(),cancelDownload=new PolishedButton(),optimize=new PolishedButton(),dbi=new PolishedButton(),appearanceButton=new PolishedButton(),appearanceClean=new PolishedButton(),diskSettings=new PolishedButton();
        readonly SystemTile[] systemTiles=new SystemTile[4];
        readonly SwitchCheckBox themeSwitch=new SwitchCheckBox(),snowSwitch=new SwitchCheckBox();
        readonly WinterDecoration winterScene=new WinterDecoration();
        readonly Dictionary<Control,int> surfaceRegions=new Dictionary<Control,int>();
        readonly Dictionary<string,DiskOptions> diskDrafts=new Dictionary<string,DiskOptions>(StringComparer.OrdinalIgnoreCase);
        readonly HashSet<string> budgetStopRequested=new HashSet<string>();
        string lastMode="";
        AppearanceOptions appearance=new AppearanceOptions();
        readonly DownloadTrack downloadTrack=new DownloadTrack();
        CancellationTokenSource downloadCancel;bool switchingLanguage;
        readonly System.Windows.Forms.Timer timer=new System.Windows.Forms.Timer();
        bool busy;string blockedReset="";
        Host host;HyperV hv;string hyperError="";
        string Mode{get{return modes.SelectedIndex==0?"native":modes.SelectedIndex==1?"win10":modes.SelectedIndex==3?"win11-21h2":"win11";}}
        Profile Current{get{return store.Find(Mode);}}
        static Color Blue{get{return ModernTheme.Accent;}}
        static Color Ink{get{return ModernTheme.Text;}}
        static Color Muted{get{return ModernTheme.Muted;}}
        static Color Canvas{get{return ModernTheme.Background;}}
        static Color Line{get{return ModernTheme.Border;}}
        public MainForm(int initialIndex=-1,bool initialLab=false){
            store=new Store(root);preferences=LauncherPreferences.Load(root);
            Text="Windows Sandbox Manager";StartPosition=FormStartPosition.CenterScreen;
            FormBorderStyle=FormBorderStyle.Sizable;MaximizeBox=true;MinimizeBox=true;AutoScaleMode=AutoScaleMode.None;KeyPreview=true;
            Rectangle work=Screen.FromPoint(Cursor.Position).WorkingArea;
            MinimumSize=new Size(Math.Min(860,work.Width),Math.Min(620,work.Height));
            ClientSize=new Size(Math.Max(1,Math.Min(1000,work.Width-20)),Math.Max(1,Math.Min(700,work.Height-48)));
            if(preferences.RememberWindow&&preferences.Width>0&&preferences.Height>0)
                Size=new Size(Math.Max(MinimumSize.Width,Math.Min(preferences.Width,work.Width)),Math.Max(MinimumSize.Height,Math.Min(preferences.Height,work.Height)));
            BackColor=Canvas;Font=new Font("Segoe UI",10);ForeColor=Ink;DoubleBuffered=true;
            try{Icon=System.Drawing.Icon.ExtractAssociatedIcon(Application.ExecutablePath);}catch{}
            var mark=new PictureBox{SizeMode=PictureBoxSizeMode.Zoom,BackColor=ModernTheme.Sidebar};
            if(Icon!=null)mark.Image=Icon.ToBitmap();Place(mark,19,22,49,49);
            Place(new Label{Text="Sandbox\nManager",Font=new Font("Segoe UI Semibold",15),ForeColor=Ink},78,17,158,61);
            systemLabel.ForeColor=Muted;systemLabel.Font=new Font("Segoe UI Semibold",10);Place(systemLabel,21,99,210,25);
            string[] glyphs={"S","10","11","21"};
            modes.DropDownStyle=ComboBoxStyle.DropDownList;
            modes.Items.AddRange(SystemTitles());modes.Visible=false;Controls.Add(modes);
            for(int i=0;i<systemTiles.Length;i++){
                int index=i;
                var tile=new SystemTile{Glyph=glyphs[i],TileColor=ModernTheme.TileAccent(i),AccessibleName=SystemTitles()[i].ToString()};
                systemTiles[i]=tile;Place(tile,14,130+i*79,222,72);
                tile.Click+=(o,e)=>{if(!busy){ShowLab(false);modes.SelectedIndex=index;}};
            }
            Place(tabRail,4,130,8,349);
            Btn(labButton,"Malware LAB",14,445,222,34,false);labButton.Click+=(o,e)=>ShowLab(!labVisible);
            themeSwitch.Text=L.T("Новогодняя тема");themeSwitch.Checked=ModernTheme.Winter;
            Place(themeSwitch,20,483,215,27);
            snowSwitch.Text=L.T("Анимация снега");snowSwitch.Checked=ModernTheme.SnowAnimation;
            Place(snowSwitch,20,512,215,27);snowSwitch.Enabled=ModernTheme.Winter;
            Place(winterScene,14,546,222,103);winterScene.Visible=ModernTheme.Winter;
            snowSwitch.CheckedChanged+=(o,e)=>{
                if(applyingSettings)return;
                bool saved=ModernTheme.SaveAnimation(root,snowSwitch.Checked);UpdateSnowAnimation();
                if(!saved)MessageBox.Show(this,L.T("Тема применена, но сохранить настройку не удалось."),"Windows Sandbox Manager");
            };
            Shown+=(o,e)=>{
                if(preferences.RememberWindow&&preferences.Maximized)WindowState=FormWindowState.Maximized;
                ApplyResponsiveLayout();RefreshNativeChrome();UpdateSnowAnimation();if(initialLab)ShowLab(true);
            };
            VisibleChanged+=(o,e)=>{UpdateSnowAnimation();if(!Visible)SnapAnimations();};
            Resize+=(o,e)=>{ApplyResponsiveLayout();UpdateSnowAnimation();if(WindowState==FormWindowState.Minimized)SnapAnimations();};
            FormClosed+=(o,e)=>winterScene.SetAnimating(false);
            themeSwitch.CheckedChanged+=(o,e)=>{
                if(applyingSettings)return;
                bool saved=ModernTheme.Save(root,themeSwitch.Checked);ApplyTheme();
                if(!saved)MessageBox.Show(this,L.T("Тема применена, но сохранить настройку не удалось."),"Windows Sandbox Manager");
            };
            sub.Text="v2.18  •  Hyper-V";sub.ForeColor=Muted;sub.Font=new Font("Segoe UI",8);Place(sub,21,79,210,19);
            Btn(settingsButton,L.T("Настройки"),14,655,126,34,false);settingsButton.Click+=(o,e)=>OpenSettings();
            Btn(fullScreenButton,"F11",146,655,90,34,false);fullScreenButton.Click+=(o,e)=>ToggleFullScreen();UpdateFullScreenLabel();
            selectedTitle.Font=new Font("Segoe UI Semibold",24);selectedTitle.ForeColor=Ink;Place(selectedTitle,270,16,514,48);
            modeInfo.ForeColor=Muted;Place(modeInfo,272,70,696,36);
            languageLabel.ForeColor=Muted;Place(languageLabel,797,15,173,21);
            language.DropDownStyle=ComboBoxStyle.DropDownList;language.Items.AddRange(new object[]{"Русский","Українська","English"});Place(language,797,39,173,30);ModernTheme.Combo(language);
            hostInfo.Font=new Font("Segoe UI Semibold",10);hostInfo.ForeColor=Ink;Place(hostInfo,274,115,691,43);
            settingsTitle.Font=new Font("Segoe UI Semibold",13);Place(settingsTitle,274,182,691,29);
            Place(ramLabel,274,220,210,28);ram.Minimum=0;ram.Maximum=1048576;ram.Increment=512;Place(ram,490,217,145,31);
            Place(new Label{Text="vCPU"},664,220,78,28);cpu.Minimum=1;cpu.Maximum=1024;Place(cpu,749,217,216,31);
            internet.Text=L.T("Интернет");internet.Checked=true;Place(internet,274,263,204,31);
            switches.DropDownStyle=ComboBoxStyle.DropDownList;Place(switches,490,260,475,32);ModernTheme.Combo(switches);
            camera.Text=L.T("Камера");Place(camera,274,306,190,30);
            mic.Text=L.T("Микрофон");Place(mic,472,306,187,30);
            drag.Text=L.T("Файлы / буфер обмена");Place(drag,665,306,302,30);
            clean.Text=L.T("Сбрасывать изменения после выключения");clean.Checked=true;Place(clean,274,345,693,30);
            state.Font=new Font("Segoe UI Semibold",10);Place(state,274,405,694,42);
            diskInfo.ForeColor=Muted;Place(diskInfo,274,449,694,29);
            Place(downloadTrack,274,456,694,13);downloadTrack.Visible=false;
            error.ForeColor=Color.FromArgb(252,163,158);error.AutoEllipsis=true;Place(error,274,479,694,23);
            Btn(start,L.T("Запустить"),270,516,485,47,true);Btn(stop,L.T("Выключить VM"),762,516,208,47,false);
            Btn(autoWindows,L.T("Получить VHDX…"),270,573,284,39,true);Btn(import,L.T("Готовый VHDX…"),561,573,207,39,false);
            Btn(deploy,L.T("Из ISO/WIM/ESD…"),775,573,195,39,false);
            Btn(finish,L.T("Настройка завершена"),270,615,250,38,false);Btn(manager,L.T("Диспетчер Hyper-V"),527,615,262,38,false);
            Btn(refresh,L.T("Обновить"),796,615,174,38,false);
            Btn(optimize,L.T("Сжать базу VHDX"),270,658,240,33,false);Btn(dbi,"Dynamic Base Lab…",517,658,240,33,false);
            Btn(cancelDownload,L.T("Отменить загрузку"),764,658,206,33,false);cancelDownload.Visible=false;
            Btn(diskSettings,L.T("Диск и бюджет…"),764,658,206,33,false);diskSettings.Click+=(o,e)=>EditDiskOptions();
            Btn(appearanceButton,L.T("Оформление Sandbox…"),270,573,284,39,true);
            Btn(appearanceClean,L.T("Очистить копии обоев"),561,573,409,39,false);
            appearanceInfo.ForeColor=Muted;appearanceInfo.AutoEllipsis=true;Place(appearanceInfo,490,260,475,34);
            appearanceButton.Click+=(o,e)=>{
                using(var dlg=new AppearanceDialog(appearance)){
                    if(dlg.ShowDialog(this)==DialogResult.OK){appearance=dlg.Result;UpdateState();}
                }
            };
            appearanceClean.Click+=(o,e)=>{
                if(!Confirm(L.T("Закройте все окна Windows Sandbox. Удалить временные копии оформления? Исходные обои не удаляются.")))return;
                DoWork(()=>{int count=NativeAppearance.Cleanup(root);Invoke(new Action(()=>MessageBox.Show(this,L.T("Удалено временных наборов: ")+count)));});
            };
            labPage=new MalwareLabPage(LaunchLabSandbox,StartProtectedLab,EmergencySelected);Place(labPage,250,0,750,700);labPage.Visible=false;
            pageTimer.Interval=16;pageTimer.Tick+=(o,e)=>AnimateLabPage();
            modes.SelectedIndexChanged+=(o,e)=>{if(!switchingLanguage){ApplyMode();UpdateState();}};
            language.SelectedIndexChanged+=(o,e)=>{if(!switchingLanguage&&!applyingSettings&&language.SelectedIndex>=0){L.Set(language.SelectedIndex,root);ApplyLanguage();RefreshHost();UpdateState();}};
            autoWindows.Click+=(o,e)=>GetVhdx();
            cancelDownload.Click+=(o,e)=>{if(downloadCancel!=null)downloadCancel.Cancel();};
            internet.CheckedChanged+=(o,e)=>UpdateState();
            refresh.Click+=(o,e)=>{blockedReset="";RefreshHost();UpdateState();};
            deploy.Click+=(o,e)=>CreateIso();import.Click+=(o,e)=>ImportDisk();
            finish.Click+=(o,e)=>FinishSetup();
            optimize.Click+=(o,e)=>OptimizeSelected();dbi.Click+=(o,e)=>RunDbi();
            start.Click+=(o,e)=>StartSelected();
            stop.Click+=(o,e)=>{var p=Current;DoWork(()=>hv.Stop(p));};
            manager.Click+=(o,e)=>{try{Process.Start(new ProcessStartInfo(NativeTools.Sys("mmc.exe"),NativeTools.Arg(Path.Combine(Environment.SystemDirectory,"virtmgmt.msc"))){UseShellExecute=true});}catch(Exception ex){MessageBox.Show(ex.Message);}};
            FormClosing+=(o,e)=>{if(busy||emergencyBusy){e.Cancel=true;MessageBox.Show(L.T("Дождитесь завершения операции."));return;}if(ProtectedVmRunning()){e.Cancel=true;MessageBox.Show(L.T("Сначала выключите защищённую VM и дождитесь подтверждения отключения."));return;}if(store.Items.Any(p=>!String.IsNullOrEmpty(p.Snapshot))&&!Confirm(L.T("Есть сеанс с ожидающим сбросом. Сброс возобновится после следующего запуска лаунчера. Закрыть?")))e.Cancel=true;if(!e.Cancel)SaveLauncherPreferences();};
            timer.Interval=4000;timer.Tick+=(o,e)=>Monitor();switchingLanguage=true;language.SelectedIndex=L.Index;modes.SelectedIndex=initialIndex>=0?initialIndex:preferences.RememberSystem?preferences.SystemIndex:1;switchingLanguage=false;ApplyLanguage();ApplyTheme();RefreshHost();ApplyMode();UpdateState();layoutReady=true;ApplyResponsiveLayout();timer.Start();
        }
        object[] SystemTitles(){return new object[]{L.T("Оригинальный Sandbox"),"Windows 10 LTSC 2019","Windows 11", "Windows 11 21H2"};}
        string[] SystemSubtitles(){return new[]{L.T("Система хоста"),"2019 • Build 17763",L.T("Новые сборки"),"Build 22000"};}
        void UpdateSystemTiles(){
            var titles=SystemTitles();var subtitles=SystemSubtitles();
            for(int i=0;i<systemTiles.Length;i++)if(systemTiles[i]!=null){
                systemTiles[i].Text=i==0?"Windows Sandbox":i==1?"Windows 10 LTSC":titles[i].ToString();systemTiles[i].AccessibleName=titles[i].ToString()+" "+subtitles[i];
                systemTiles[i].Subtitle=subtitles[i];systemTiles[i].AnimateSelection=preferences.AnimateTabs;systemTiles[i].Active=!labVisible&&modes.SelectedIndex==i;systemTiles[i].Invalidate();
            }
            int idx=Math.Max(0,modes.SelectedIndex);
            selectedTitle.SetTitle(titles[idx].ToString(),preferences.AnimateTabs);
            tabRail.SelectTab(labVisible?4:idx,preferences.AnimateTabs);
        }
        void ShowLab(bool show){
            if(labPage==null||busy)return;
            if(labVisible==show)return;
            labVisible=show;RefreshLabTarget();((PolishedButton)labButton).Primary=show;labButton.Invalidate();UpdateSystemTiles();
            Rectangle rect=new LauncherLayout(ClientSize).Map(new Rectangle(250,0,750,700));
            if(!preferences.AnimateTabs||!Visible||WindowState==FormWindowState.Minimized){
                pageTimer.Stop();pageMotion.Finish();labPage.Bounds=rect;labPage.Visible=show;if(show)labPage.BringToFront();return;
            }
            pageTimer.Stop();pageFrom=labPage.Visible?labPage.Left:ClientSize.Width;pageTo=show?rect.X:ClientSize.Width;
            labPage.SetBounds(pageFrom,rect.Y,rect.Width,rect.Height);labPage.Visible=true;labPage.BringToFront();
            pageMotion.Begin();pageTimer.Start();
        }
        void AnimateLabPage(){
            double t=pageMotion.Step(),eased=FrameMotion.Ease(t);
            labPage.Left=(int)Math.Round(pageFrom+(pageTo-pageFrom)*eased);
            if(t>=1)FinishLabTransition();
        }
        void FinishLabTransition(){
            pageTimer.Stop();pageMotion.Finish();
            if(labPage==null)return;
            labPage.Visible=labVisible;
            labPage.Bounds=new LauncherLayout(ClientSize).Map(new Rectangle(250,0,750,700));
            if(labVisible)labPage.BringToFront();
        }
        void SnapAnimations(){
            if(IsDisposed||Disposing)return;
            if(pageTimer.Enabled)FinishLabTransition();
            tabRail.Snap();selectedTitle.Snap();
            foreach(var tile in systemTiles)if(tile!=null)tile.SnapSelection();
        }
        void LaunchLabSandbox(){
            if(busy)return;
            if(!Confirm(L.T("Будет открыт оригинальный Sandbox с отключёнными интернетом, буфером обмена, камерой и микрофоном. Только папка наблюдателя доступна для чтения. Сохранённые внутри Sandbox журналы исчезнут после закрытия. Продолжить?")))return;
            try{LabSandbox.Start(root,Math.Max(2048,(int)ram.Value));}
            catch(Exception ex){MessageBox.Show(this,ex.Message,"Malware LAB");}
        }
        void RefreshLabTarget(){
            if(labPage!=null)labPage.SetTarget(Current,busy,emergencyBusy);
        }
        bool ProtectedVmRunning(){
            if(!store.Items.Any(p=>p.LabSession))return false;
            try{return hv==null||store.Items.Any(p=>p.LabSession&&!hv.Off(p));}catch{return true;}
        }
        void GuardedStart(Profile p){
            lock(launchGuard){
                if(emergencyRequested)throw new OperationCanceledException(L.T("Запуск отменён аварийным отключением."));
                hv.Start(p);
            }
        }
        void StartProtectedLab(){
            if(busy||emergencyBusy)return;
            if(hv==null){MessageBox.Show(this,L.T("Hyper-V недоступен: включите компонент и перезагрузите Windows."),"Malware LAB");return;}
            Profile p=Current;int memory=(int)ram.Value,cores=(int)cpu.Value;
            if(p==null||!p.Ready||p.FixedDisk||!String.IsNullOrEmpty(p.Parent)||p.MaintenancePending){
                MessageBox.Show(this,L.T("Для защищённого запуска нужна готовая собственная динамическая база VHDX без незавершённого обслуживания."),"Malware LAB");return;
            }
            if(!Confirm(L.T("Запустить защищённую VM без сети и расширенного сеанса? Изменения будут записываться в отдельный слой и сброшены после выключения. Используйте только чистую базу; абсолютной защиты от выхода из VM нет.")))return;
            emergencyRequested=false;
            DoWork(()=>{
                if(!hv.Off(p))throw new InvalidOperationException(L.T("Сначала выключите VM."));
                if(p.LabSession&&String.IsNullOrEmpty(p.Snapshot))throw new InvalidOperationException(L.T("Защитная сессия не завершена. Проверьте контрольные точки в Диспетчере Hyper-V."));
                hv.Reset(p,store);
                Host.Read().Verify(p.Mode,memory,cores);
                hv.RequireTpm(p);hv.SetResources(p,memory,cores);
                hv.PrepareLab(p);
                if(p.HostLimitBytes>0)DiskBudget.CheckProfile(p);
                NativeTools.CheckFree(p.Folder,4L*NativeTools.GB);
                // Persist the fail-closed marker before creating the checkpoint.
                p.LabSession=true;store.Save();
                try{hv.BeginSnapshot(p,store);}catch{hv.CancelLabPreparation(p,store);throw;}
                hv.VerifyLabIsolation(p,true);
                if(p.HostLimitBytes>0)DiskBudget.CheckProfile(p);
                Report(L.T("Защищённый сеанс: сеть отключена, слой записи подтверждён."));
                budgetStopRequested.Remove(p.Id);GuardedStart(p);
            });
        }
        void EmergencySelected(){
            Profile p=Current;if(p==null||emergencyBusy)return;
            if(MessageBox.Show(this,L.T("Немедленно отключить питание выбранной VM? Несохранённые данные сеанса будут потеряны.")+"\n"+p.Name,
                L.T("Срочное выключение"),MessageBoxButtons.YesNo,MessageBoxIcon.Warning,MessageBoxDefaultButton.Button2)!=DialogResult.Yes)return;
            emergencyRequested=true;emergencyBusy=true;RefreshLabTarget();
            var worker=new BackgroundWorker();
            worker.DoWork+=(o,e)=>{lock(launchGuard){new HyperV().EmergencyOff(p);}};
            worker.RunWorkerCompleted+=(o,e)=>{
                emergencyBusy=false;worker.Dispose();RefreshLabTarget();
                if(e.Error!=null)MessageBox.Show(this,e.Error.Message,L.T("Срочное выключение"),MessageBoxButtons.OK,MessageBoxIcon.Error);
                else MessageBox.Show(this,L.T("Питание выбранной VM отключено. Если есть контрольная точка LAB, лаунчер восстановит базу."),"Malware LAB");
                UpdateState();
            };worker.RunWorkerAsync();
        }
        protected override void OnHandleCreated(EventArgs e){
            base.OnHandleCreated(e);if(layoutReady)RefreshNativeChrome();
        }
        protected override void WndProc(ref Message m){
            base.WndProc(ref m);
            if(layoutReady&&(m.Msg==0x031e||m.Msg==0x001a))RefreshNativeChrome();
        }
        void RefreshNativeChrome(){
            if(!IsHandleCreated||IsDisposed||Disposing)return;
            GlassBackdrop.ApplyOpaqueChrome(Handle,SystemInformation.HighContrast);
            sub.Text="v2.18  •  "+(ModernTheme.GlassEnabled?"Glass":"Hyper-V");
            DoubleBuffered=true;Invalidate(true);
        }
        protected override void OnPaintBackground(PaintEventArgs e){
            base.OnPaintBackground(e);
            if(ClientSize.Width<=0||ClientSize.Height<=0)return;
            var l=new LauncherLayout(ClientSize);var g=e.Graphics;var saved=g.Save();
            g.SmoothingMode=SmoothingMode.AntiAlias;
            // Every child HWND sits over its matching, fully opaque parent surface.
            using(var bg=new SolidBrush(ModernTheme.Background))g.FillRectangle(bg,ClientRectangle);
            using(var b=new SolidBrush(ModernTheme.Sidebar))g.FillRectangle(b,0,0,l.SideWidth,ClientSize.Height);
            using(var pen=new Pen(ModernTheme.Border))g.DrawLine(pen,l.SideWidth-1,0,l.SideWidth-1,ClientSize.Height);
            float radius=14*l.ScaleFor(false);
            ModernTheme.GlassFill(g,l.Map(new Rectangle(258,108,725,53)),radius,ModernTheme.Panel,ModernTheme.Border,true);
            ModernTheme.GlassFill(g,l.Map(new Rectangle(258,172,725,212)),radius,ModernTheme.Panel,ModernTheme.Border,true);
            ModernTheme.GlassFill(g,l.Map(new Rectangle(258,394,725,112)),radius,ModernTheme.Panel,ModernTheme.Border,true);
            g.Restore(saved);
        }
        void ApplyResponsiveLayout(){
            if(!layoutReady||changingWindow||WindowState==FormWindowState.Minimized||ClientSize.Width<10||ClientSize.Height<10)return;
            if(pageTimer.Enabled)FinishLabTransition();
            var layout=new LauncherLayout(ClientSize);
            SuspendLayout();
            try{
                foreach(var entry in designBounds){
                    Control c=entry.Key;Rectangle r=layout.Map(entry.Value);
                    Font basis=designFonts[c];float scale=layout.ScaleFor(entry.Value.X<246);
                    float pt=(float)Math.Round(basis.SizeInPoints*scale*4)/4f;
                    Font old;
                    if(Math.Abs(c.Font.SizeInPoints-pt)>.1f){
                        var font=new Font(basis.FontFamily,Math.Max(7,pt),basis.Style,GraphicsUnit.Point);
                        scaledFonts.TryGetValue(c,out old);c.Font=font;scaledFonts[c]=font;if(old!=null)old.Dispose();
                    }
                    var combo=c as ComboBox;if(combo!=null&&combo.DrawMode==DrawMode.OwnerDrawFixed)combo.ItemHeight=Math.Max(17,(int)Math.Round(25*scale));
                    c.SetBounds(r.X,r.Y,r.Width,r.Height);
                    if(c is ComboBox||c is NumericUpDown)c.Top=r.Y+Math.Max(0,(r.Height-c.Height)/2);
                }
            }finally{ResumeLayout(false);}
            Invalidate();
        }
        void UpdateFullScreenLabel(){
            fullScreenButton.Text=fullScreen?"Esc":"F11";
            fullScreenButton.AccessibleName=L.T(fullScreen?"Выйти из полного экрана":"Полный экран");
            tips.SetToolTip(fullScreenButton,fullScreenButton.AccessibleName);
        }
        protected override bool ProcessCmdKey(ref Message msg,Keys keyData){
            if(keyData==Keys.F11||(fullScreen&&keyData==Keys.Escape)){ToggleFullScreen();return true;}
            return base.ProcessCmdKey(ref msg,keyData);
        }
        void ToggleFullScreen(){
            if(changingWindow)return;
            changingWindow=true;SuspendLayout();
            try{
                if(!fullScreen){
                    var target=Screen.FromControl(this);
                    beforeFullScreenState=WindowState==FormWindowState.Maximized?FormWindowState.Maximized:FormWindowState.Normal;
                    beforeFullScreenBounds=WindowState==FormWindowState.Normal?Bounds:RestoreBounds;
                    beforeFullScreenMinimum=MinimumSize;MinimumSize=System.Drawing.Size.Empty;
                    fullScreen=true;WindowState=FormWindowState.Normal;FormBorderStyle=FormBorderStyle.None;
                    Bounds=target.Bounds;
                }else{
                    fullScreen=false;WindowState=FormWindowState.Normal;FormBorderStyle=FormBorderStyle.Sizable;
                    Rectangle area=Screen.FromRectangle(beforeFullScreenBounds).WorkingArea;
                    int w=Math.Max(1,Math.Min(area.Width,beforeFullScreenBounds.Width)),h=Math.Max(1,Math.Min(area.Height,beforeFullScreenBounds.Height));
                    MinimumSize=new Size(Math.Min(area.Width,beforeFullScreenMinimum.Width),Math.Min(area.Height,beforeFullScreenMinimum.Height));
                    Bounds=new Rectangle(Math.Max(area.Left,Math.Min(area.Right-w,beforeFullScreenBounds.X)),Math.Max(area.Top,Math.Min(area.Bottom-h,beforeFullScreenBounds.Y)),w,h);
                    WindowState=beforeFullScreenState;
                }
            }finally{changingWindow=false;ResumeLayout(false);}
            UpdateFullScreenLabel();ApplyResponsiveLayout();RefreshNativeChrome();UpdateSnowAnimation();
        }
        bool SaveLauncherPreferences(){
            preferences.SystemIndex=Math.Max(0,modes.SelectedIndex);
            Rectangle normal=fullScreen?beforeFullScreenBounds:WindowState==FormWindowState.Normal?Bounds:RestoreBounds;
            preferences.Width=normal.Width;preferences.Height=normal.Height;
            preferences.Maximized=fullScreen?beforeFullScreenState==FormWindowState.Maximized:WindowState==FormWindowState.Maximized;
            return preferences.Save(root);
        }
        void OpenSettings(){
            if(busy)return;
            using(var dlg=new LauncherSettingsDialog(preferences,OpenDataFolder,CopyDiagnostics)){
                if(dlg.ShowDialog(this)!=DialogResult.OK)return;
                applyingSettings=true;bool saved;
                try{
                    preferences.RememberWindow=dlg.RememberWindow;preferences.RememberSystem=dlg.RememberSystem;preferences.AnimateTabs=dlg.AnimateTabs;if(!preferences.AnimateTabs)SnapAnimations();
                    bool savedTheme=ModernTheme.Save(root,dlg.Winter),savedSnow=ModernTheme.SaveAnimation(root,dlg.Snow),savedGlass=ModernTheme.SaveGlass(root,dlg.GlassEnabled,dlg.GlassQuality),savedHover=ModernTheme.SaveHoverAnimation(root,dlg.HoverAnimation);
                    themeSwitch.Checked=dlg.Winter;snowSwitch.Checked=dlg.Snow;
                    L.Set(dlg.LanguageIndex,root);language.SelectedIndex=L.Index;
                    saved=SaveLauncherPreferences()&&savedTheme&&savedSnow&&savedGlass&&savedHover;
                }finally{applyingSettings=false;}
                ApplyLanguage();ApplyTheme();RefreshHost();UpdateState();ApplyResponsiveLayout();
                if(!saved)MessageBox.Show(this,L.T("Настройки применены, но сохранить их не удалось."),"Windows Sandbox Manager");
            }
        }
        void OpenDataFolder(){
            try{Directory.CreateDirectory(root);Process.Start(new ProcessStartInfo(root){UseShellExecute=true});}
            catch(Exception ex){MessageBox.Show(Form.ActiveForm??this,ex.Message);}
        }
        void CopyDiagnostics(){
            try{
                string report="Windows Sandbox Manager v2.18"+Environment.NewLine+Environment.OSVersion.VersionString+Environment.NewLine+hostInfo.Text+Environment.NewLine+
                    "Hyper-V: "+(hv!=null?L.T("Доступен"):L.T("Недоступен"))+Environment.NewLine+
                    "DWM: opaque client; simulated glass";
                Clipboard.SetText(report);MessageBox.Show(Form.ActiveForm??this,L.T("Диагностика скопирована."),"Windows Sandbox Manager");
            }catch(Exception ex){MessageBox.Show(Form.ActiveForm??this,ex.Message);}
        }
        protected override void Dispose(bool disposing){
            if(disposing){timer.Stop();timer.Dispose();pageTimer.Stop();pageTimer.Dispose();tips.Dispose();}
            base.Dispose(disposing);
            if(disposing){foreach(Font f in scaledFonts.Values)f.Dispose();scaledFonts.Clear();}
        }
        static Color SurfaceColor(int surface){return surface==0?ModernTheme.Sidebar:surface==1?ModernTheme.Panel:ModernTheme.Background;}
        void Place(Control c,int x,int y,int w,int h){
            c.Location=new Point(x,y);c.Size=new Size(w,h);
            int surface=x<246?0:((y>=108&&y<161)||(y>=172&&y<384)||(y>=394&&y<506))?1:2;
            surfaceRegions[c]=surface;
            c.BackColor=c is ComboBox||c is NumericUpDown?ModernTheme.Panel:SurfaceColor(surface);
            if(c is ComboBox||c is NumericUpDown)c.ForeColor=Ink;
            Controls.Add(c);designBounds[c]=new Rectangle(x,y,w,h);designFonts[c]=c.Font;
        }
        void ApplyTheme(){
            SuspendLayout();
            try{
                BackColor=Canvas;ForeColor=Ink;
                foreach(var entry in surfaceRegions){
                    Control c=entry.Key;
                    c.BackColor=c is ComboBox||c is NumericUpDown?ModernTheme.Panel:SurfaceColor(entry.Value);
                    if(c==error)c.ForeColor=Color.FromArgb(252,163,158);
                    else if(c==modeInfo&&Deployment.IsLegacy11(Mode))c.ForeColor=Color.FromArgb(255,196,115);
                    else if(c==sub||c==systemLabel||c==languageLabel||c==diskInfo||c==appearanceInfo||c==modeInfo)c.ForeColor=Muted;
                    else c.ForeColor=Ink;
                }
                for(int i=0;i<systemTiles.Length;i++)systemTiles[i].TileColor=ModernTheme.TileAccent(i);
                winterScene.Visible=ModernTheme.Winter;
                if(labPage!=null)labPage.ApplyPalette();
                snowSwitch.Enabled=ModernTheme.Winter&&!busy;
            }finally{ResumeLayout(false);}
            if(layoutReady)RefreshNativeChrome();UpdateSnowAnimation();Invalidate(true);
        }
        void UpdateSnowAnimation(){
            winterScene.SetAnimating(ModernTheme.Winter&&ModernTheme.SnowAnimation&&Visible&&WindowState!=FormWindowState.Minimized);
        }
        void Btn(Button b,string text,int x,int y,int w,int h,bool primary){
            b.Text=text;b.Font=new Font("Segoe UI Semibold",10,FontStyle.Regular);
            var polished=b as PolishedButton;if(polished!=null)polished.Primary=primary;
            b.ForeColor=Ink;b.Cursor=Cursors.Hand;Place(b,x,y,w,h);
        }
        void RefreshHost(){
            try{
                host=Host.Read();
                hostInfo.Text=String.Format(L.T("Хост: {0:0.0} ГБ ОЗУ • свободно {1:0.0} ГБ • {2} ядер / {3} лог. CPU"),host.Total/1024.0,host.Free/1024.0,host.Cores,host.CPUs);
                ram.Maximum=Host.Limit(host.Total);cpu.Maximum=Math.Max(1,host.CPUs);
                if(ram.Value==0)ram.Value=Math.Min(2048,ram.Maximum);
                if(cpu.Value<2)cpu.Value=Math.Min(2,cpu.Maximum);
            }catch(Exception e){host=null;hostInfo.Text=L.T("Не удалось получить ресурсы хоста: ")+e.Message;}
            try {
                hv=new HyperV();hyperError="";string current=switches.SelectedItem is SwitchChoice?((SwitchChoice)switches.SelectedItem).Id:null;
                switches.Items.Clear();foreach(var sw in hv.Switches())switches.Items.Add(new SwitchChoice{Id=Wmi.Text(sw,"Name"),Name=Wmi.Text(sw,"ElementName")});
                for(int i=0;i<switches.Items.Count;i++){var item=(SwitchChoice)switches.Items[i];if(item.Id==current||(current==null&&item.Name=="Default Switch")){switches.SelectedIndex=i;break;}}
                // Do not silently select an external switch when Default Switch is absent.
            }catch(Exception e){hv=null;hyperError=e.Message;switches.Items.Clear();}
        }
        void ApplyLanguage(){
            switchingLanguage=true;
            try {
                int sel=Math.Max(0,modes.SelectedIndex);
                sub.Text="v2.18  •  Hyper-V";settingsButton.Text=L.T("Настройки");UpdateFullScreenLabel();languageLabel.Text=L.T("Язык");themeSwitch.Text=L.T("Новогодняя тема");snowSwitch.Text=L.T("Анимация снега");
                systemLabel.Text=L.T("Системы");settingsTitle.Text=L.T("Настройки среды");ramLabel.Text=L.T("Оперативная память, МБ");
                modes.Items.Clear();modes.Items.AddRange(SystemTitles());modes.SelectedIndex=Math.Min(sel,modes.Items.Count-1);UpdateSystemTiles();
                internet.Text=L.T("Интернет");camera.Text=L.T("Камера");mic.Text=L.T("Микрофон");drag.Text=L.T("Файлы / буфер обмена");clean.Text=L.T("Сбрасывать изменения после выключения");
                deploy.Text=L.T("Из ISO/WIM/ESD…");import.Text=L.T("Готовый VHDX…");finish.Text=L.T("Настройка завершена");refresh.Text=L.T("Обновить");
                start.Text=L.T("Запустить");stop.Text=L.T("Выключить VM");manager.Text=L.T("Диспетчер Hyper-V");
                autoWindows.Text=L.T("Получить VHDX…");optimize.Text=L.T("Сжать базу VHDX");cancelDownload.Text=L.T("Отменить загрузку");diskSettings.Text=L.T("Диск и бюджет…");appearanceButton.Text=L.T("Оформление Sandbox…");appearanceClean.Text=L.T("Очистить копии обоев");error.Text="";
            }finally{switchingLanguage=false;}
            if(labPage!=null)labPage.ApplyPalette();ApplyMode();UpdateState();
        }
        void ApplyMode(){
            snowSwitch.Enabled=ModernTheme.Winter&&!busy;
            bool native=Mode=="native";bool legacy=Deployment.IsLegacy11(Mode);int min=Deployment.IsWindows11(Mode)?4096:2048;
            if(lastMode!=Mode){lastMode=Mode;if(legacy)internet.Checked=false;}
            UpdateSystemTiles();
            if(ram.Maximum>=min&&ram.Value<min)ram.Value=min;
            if(Deployment.IsWindows11(Mode)&&cpu.Maximum>=2&&cpu.Value<2)cpu.Value=2;
            modeInfo.Text=native?L.T("Версия гостевой Windows совпадает с хостом; vCPU и сброс управляются Sandbox."):legacy?L.T("Архивный выпуск без обновлений безопасности. Интернет при выборе выключен."):L.T("Реальная VM Hyper-V. Первичная настройка Windows выполняется один раз.");
            modeInfo.ForeColor=legacy?Color.FromArgb(255,196,115):Muted;
            deploy.Visible=import.Visible=finish.Visible=stop.Visible=manager.Visible=autoWindows.Visible=optimize.Visible=!native;
                        bool fixedMode=!native&&(Current!=null?Current.FixedDisk:CurrentDiskDraft().Fixed);
            clean.Enabled=!native&&!fixedMode;if(fixedMode)clean.Checked=false;cpu.Enabled=!native;switches.Visible=!native;dbi.Visible=!native&&downloadCancel==null;
            diskSettings.Visible=!native&&downloadCancel==null;
            appearanceButton.Visible=appearanceClean.Visible=appearanceInfo.Visible=native;
        }
        void UpdateState(){
            RefreshLabTarget();if(busy||emergencyBusy)return;bool native=Mode=="native";
            switches.Enabled=!native&&internet.Checked;Profile p=Current;bool off=true,ok=true;
            if(!native&&p!=null&&hv!=null){try{off=hv.Off(p);}catch(Exception e){ok=false;state.Text=e.Message;}}
            dbi.Enabled=!native;diskSettings.Enabled=!native&&(p==null||(hv!=null&&off&&ok));
            deploy.Enabled=import.Enabled=!native&&hv!=null&&p==null&&host!=null;
            autoWindows.Enabled=!native;
            finish.Enabled=!native&&hv!=null&&p!=null&&off&&!p.Ready&&ok;
            optimize.Enabled=!native&&hv!=null&&p!=null&&!p.LabSession&&p.Ready&&off&&ok&&!p.FixedDisk&&String.IsNullOrEmpty(p.Parent)&&String.IsNullOrEmpty(p.Snapshot);
            stop.Enabled=!native&&hv!=null&&p!=null&&!off&&ok;
            start.Enabled=host!=null&&(native||(hv!=null&&p!=null&&ok&&!p.LabSession));
            diskInfo.Text=native?L.T("Используются файлы хоста: отдельный базовый VHDX не нужен."):p!=null?DiskBreakdown(p):DraftSummary();
            if(native){state.Text=L.T("Оригинальный Windows Sandbox");start.Text=L.T("Запустить оригинальный Windows Sandbox");appearanceInfo.Text=NativeAppearance.Summary(appearance);}
            else if(hv==null){state.Text=L.T("Hyper-V недоступен: включите компонент и перезагрузите Windows.");start.Text=L.T("Запустить");if(hyperError!="")error.Text=hyperError;}
            else if(p!=null&&p.LabSession){state.Text=L.T("Защищённая сессия LAB • обычный запуск заблокирован.");start.Text=L.T("Malware LAB");}
            else if(ok){state.Text=p==null?L.T("Образ не подготовлен. Нажмите «Получить VHDX»."):(p.Ready?L.T("Система готова"):L.T("Первичная настройка Windows"))+ (off?L.T(" • выключена"):L.T(" • запущена"))+"\n"+p.Name;start.Text=p!=null&&!off?L.T("Открыть окно VM"):p!=null&&p.MaintenancePending?L.T("Проверить базу"):p!=null&&!p.Ready?L.T("Первый запуск"):L.T("Запустить песочницу");}
        }
        void Report(string message){if(IsDisposed)return;BeginInvoke(new Action(()=>state.Text=message));}
        void ReportProgress(double percent){
            if(IsDisposed)return;BeginInvoke(new Action(()=>{downloadTrack.Value=percent;diskInfo.Visible=false;downloadTrack.Visible=true;}));
        }
        void HideProgress(){downloadTrack.Visible=false;diskInfo.Visible=true;}
        void DoWork(Action task){
            if(busy||emergencyBusy)return;busy=true;error.Text="";UseWaitCursor=true;RefreshLabTarget();
            foreach(Control c in Controls)if(c!=fullScreenButton&&(c is Button||c is ComboBox||c is CheckBox||c is NumericUpDown))c.Enabled=false;
            var worker=new BackgroundWorker();
            worker.DoWork+=(o,e)=>task();
            worker.RunWorkerCompleted+=(o,e)=>{
                busy=false;UseWaitCursor=false;worker.Dispose();HideProgress();
                foreach(Control c in Controls)if(c is Button||c is ComboBox||c is CheckBox||c is NumericUpDown)c.Enabled=true;
                ApplyMode();
                if(e.Error!=null){error.Text=e.Error.Message;MessageBox.Show(e.Error.Message,"Windows Sandbox Manager",MessageBoxButtons.OK,MessageBoxIcon.Error);}
                UpdateState();
            };worker.RunWorkerAsync();
        }
        string PickFolder(){
            using(var f=new FolderBrowserDialog{Description=L.T("Папка VHDX и файлов VM (лучше D: или другой диск)"),ShowNewFolderButton=true}){
                var other=DriveInfo.GetDrives().Where(d=>d.IsReady&&d.DriveType==DriveType.Fixed&&!d.Name.Equals(Path.GetPathRoot(Environment.SystemDirectory),StringComparison.OrdinalIgnoreCase)).OrderByDescending(d=>d.AvailableFreeSpace).FirstOrDefault();
                f.SelectedPath=other!=null?other.RootDirectory.FullName:root;
                return f.ShowDialog(this)==DialogResult.OK?f.SelectedPath:null;
            }
        }
        bool Confirm(string text){return MessageBox.Show(this,text,L.T("Подтверждение"),MessageBoxButtons.YesNo,MessageBoxIcon.Question)==DialogResult.Yes;}
        ImageChoice PickImage(List<ImageChoice> items){
            if(items.Count==1)return items[0];
            return (ImageChoice)Invoke(new Func<ImageChoice>(()=>{
                using(var dlg=new Form{Text=L.T("Редакция Windows"),StartPosition=FormStartPosition.CenterParent,ClientSize=new Size(540,240),FormBorderStyle=FormBorderStyle.FixedDialog}){
                    var list=new ListBox{Location=new Point(15,15),Size=new Size(510,170)};
                    foreach(var item in items)list.Items.Add(item);list.SelectedIndex=0;dlg.Controls.Add(list);
                    var btn=new Button{Text=L.T("Выбрать"),Location=new Point(15,192),Size=new Size(510,34),DialogResult=DialogResult.OK};dlg.Controls.Add(btn);dlg.AcceptButton=btn;
                    return dlg.ShowDialog(this)==DialogResult.OK?(ImageChoice)list.SelectedItem:null;
                }
            }));
        }
        DiskOptions CurrentDiskDraft(){
            DiskOptions options;if(!diskDrafts.TryGetValue(Mode,out options)){options=DiskOptions.Default(Mode);diskDrafts[Mode]=options;}return options;
        }
        string LimitText(long bytes){return bytes>0?(bytes/(double)NativeTools.GB).ToString("0.##")+" "+L.T("ГиБ"):L.T("не задан");}
        string DraftSummary(){
            var d=CurrentDiskDraft();
            return String.Format(L.T("Ёмкость гостя: {0} ГиБ • бюджет хоста: {1}"),d.CapacityGiB,LimitText(d.HostLimitBytes))+(d.Fixed?" • "+L.T("фиксированный VHDX"):"");
        }
        void EditDiskOptions(){
            if(busy||Mode=="native")return;
            var p=Current;long cap=0;DiskOptions draft=CurrentDiskDraft().Copy();
            try{
                if(p!=null){
                    if(hv==null||!hv.Off(p))throw new InvalidOperationException(L.T("Выключите гостевую Windows."));
                    cap=hv.DiskCapacity(String.IsNullOrEmpty(p.Parent)?p.Disk:p.Parent);
                    p.CapacityBytes=cap;draft.Fixed=p.FixedDisk;draft.HostLimitGiB=(int)Math.Min(16384,p.HostLimitBytes/NativeTools.GB);
                }
                using(var dlg=new DiskOptionsDialog(Mode,draft,p!=null,cap,(int)ram.Value)){
                    if(dlg.ShowDialog(this)!=DialogResult.OK)return;
                    if(p!=null){p.HostLimitBytes=dlg.Result.HostLimitBytes;store.Save();}
                    else diskDrafts[Mode]=dlg.Result.Copy();
                    ApplyMode();UpdateState();
                }
            }catch(Exception e){MessageBox.Show(this,e.Message);}
        }
        string DiskBreakdown(Profile p){
            try{
                long disk=NativeTools.VirtualDiskBytes(p.Folder);
                long baseFile=File.Exists(p.Disk)?NativeTools.FileBytes(p.Disk):0;
                long imported=!String.IsNullOrEmpty(p.Parent)&&File.Exists(p.Parent)?NativeTools.FileBytes(p.Parent):0;
                long dir=NativeTools.FolderBytes(p.Folder,false);
                long total=dir+imported,delta=Math.Max(0,disk-baseFile);
                string capacity=p.CapacityBytes>0?(p.CapacityBytes/(double)NativeTools.GB).ToString("0.##")+" "+L.T("ГиБ"):L.T("уже создан");
                string result=String.Format(L.T("Занято: {0:0.00} ГиБ • ёмкость: {1} • бюджет: {2}"),total/(double)NativeTools.GB,capacity,LimitText(p.HostLimitBytes));
                if(p.FixedDisk)result+=" • "+L.T("фиксированный VHDX");
                if(DiskBudget.Near(total,p.HostLimitBytes))result+=" • "+L.T("близко к бюджету");
                return result;
            }catch{return L.T("Размер базы пока недоступен.");}
        }
        void FinishSetup(){
            var p=Current;if(p==null)return;
            bool compact=!p.FixedDisk&&String.IsNullOrEmpty(p.Parent)&&Confirm(L.T("Оптимизировать базовый VHDX сейчас? «Нет» — отметить систему готовой без оптимизации."));
            DoWork(()=>{
                if(!hv.Off(p))throw new InvalidOperationException(L.T("Выключите гостевую Windows."));
                p.Ready=true;store.Save();
                if(compact)Deployment.OptimizeBase(hv,p,store,false,Report);
            });
        }
        void OptimizeSelected(){
            var p=Current;if(p==null||!Confirm(L.T("Очистить устаревшие компоненты и уплотнить собственный VHDX? Виртуальная машина должна быть выключена. Операция может занять несколько минут.")))return;
            bool deep=MessageBox.Show(this,L.T("Дополнительно применить ResetBase? Это уменьшает хранилище компонентов, но делает невозможным удаление уже установленных обновлений. Выберите «Нет» для обычной оптимизации."),L.T("Глубокая очистка (необязательно)"),MessageBoxButtons.YesNo,MessageBoxIcon.Warning,MessageBoxDefaultButton.Button2)==DialogResult.Yes;
            DoWork(()=>Deployment.OptimizeBase(hv,p,store,deep,Report));
        }
        string DiskSizeText(Profile p){
            try {
                long bytes=NativeTools.VirtualDiskBytes(p.Folder);
                if(!String.IsNullOrEmpty(p.Parent)&&File.Exists(p.Parent))bytes+=NativeTools.FileBytes(p.Parent);
                return String.Format(L.T(" • VHDX: {0:0.0} ГБ"),bytes/(double)NativeTools.GB)+(bytes>10L*NativeTools.GB?L.T(" (более 10 ГБ)"):"");
            }catch{return "";}
        }
        void GetVhdx(){
            if(busy||Mode=="native")return;
            int choice=0;bool canCreate=hv!=null&&host!=null&&Current==null;
            using(var dialog=new Form{Text=L.T("Получить VHDX"),StartPosition=FormStartPosition.CenterParent,ClientSize=new Size(622,388),FormBorderStyle=FormBorderStyle.FixedDialog,MaximizeBox=false,MinimizeBox=false,BackColor=Canvas,ForeColor=Ink,Font=Font,Icon=Icon}){
                var title=new Label{Text=L.T("Источник Windows"),Location=new Point(18,15),Size=new Size(586,36),Font=new Font("Segoe UI Semibold",19),ForeColor=Ink};dialog.Controls.Add(title);
                string[] titles={L.T("Автоматически создать из Microsoft"),L.T("Создать из WIM/ESD без ISO"),L.T("Скачать готовый VHDX по ссылке"),L.T("Скачать WIM/ESD и создать VHDX")};
                string[] details={L.T("Временный ISO скачивается автоматически и удаляется после создания."),L.T("Использовать локальный install.wim или install.esd напрямую."),L.T("Укажите HTTPS-адрес образа. Файл не запускается автоматически."),L.T("Без ISO: прямая HTTPS-ссылка на WIM/ESD и SHA-256 издателя.")};
                for(int i=0;i<4;i++){
                    int value=i+1;var button=new PolishedButton{Primary=i==0,Text=titles[i],Location=new Point(18,56+i*72),Size=new Size(586,36),Font=new Font("Segoe UI Semibold",11),Enabled=i==2||canCreate};
                    button.FlatAppearance.BorderColor=i==0?Blue:Line;button.Click+=(o,e)=>{choice=value;dialog.DialogResult=DialogResult.OK;};
                    dialog.Controls.Add(button);dialog.Controls.Add(new Label{Text=details[i],ForeColor=Muted,Location=new Point(22,95+i*72),Size=new Size(580,29),Font=new Font("Segoe UI",9)});
                }
                var cancel=new PolishedButton{Text=L.T("Отмена"),Location=new Point(453,346),Size=new Size(151,32),DialogResult=DialogResult.Cancel};dialog.Controls.Add(cancel);dialog.CancelButton=cancel;
                if(dialog.ShowDialog(this)!=DialogResult.OK)return;
            }
            if(choice==1&&canCreate)AutoCreate();
            else if(choice==2&&canCreate)CreateMedia(true);
            else if(choice==3)DownloadByLink(false);
            else if(choice==4&&canCreate)DownloadByLink(true);
        }
        void DownloadByLink(bool deployImage){
            string mode=Mode,ext,hash,folder;Uri uri=null;int m=(int)ram.Value,c=(int)cpu.Value;var diskOptions=CurrentDiskDraft().Copy();
            if(deployImage&&(hv==null||host==null||Current!=null))return;
            using(var dlg=new Form{Text=deployImage?L.T("Скачать WIM/ESD"):L.T("Скачать VHDX"),StartPosition=FormStartPosition.CenterParent,ClientSize=new Size(650,315),FormBorderStyle=FormBorderStyle.FixedDialog,MaximizeBox=false,MinimizeBox=false,Font=Font,BackColor=Canvas,ForeColor=Ink,Icon=Icon}){
                var input=new TextBox{Location=new Point(18,67),Width=614,Font=Font,BackColor=ModernTheme.Panel,ForeColor=Ink};
                var digest=new TextBox{Location=new Point(18,133),Width=614,Font=Font,MaxLength=64,BackColor=ModernTheme.Panel,ForeColor=Ink};
                var format=new ComboBox{Location=new Point(131,184),Width=150,DropDownStyle=ComboBoxStyle.DropDownList};
                format.Items.AddRange(deployImage?new object[]{"WIM","ESD"}:new object[]{"VHDX"});format.SelectedIndex=0;ModernTheme.Combo(format);
                dlg.Controls.Add(new Label{Text=L.T("Прямая HTTPS-ссылка на файл"),Location=new Point(18,40),Size=new Size(614,24)});
                dlg.Controls.Add(input);
                dlg.Controls.Add(new Label{Text=deployImage?L.T("SHA-256 от доверенного издателя (обязательно)"):L.T("SHA-256 от издателя (необязательно)"),Location=new Point(18,106),Size=new Size(614,24)});
                dlg.Controls.Add(digest);
                dlg.Controls.Add(new Label{Text=L.T("Формат"),Location=new Point(18,188),Size=new Size(106,24)});dlg.Controls.Add(format);
                dlg.Controls.Add(new Label{Text=deployImage?L.T("Файл будет проверен по хешу, затем DISM развернёт его без ISO."):L.T("Загружайте только доверенные легальные образы. Без хеша файл не считается проверенным. Автозапуска нет."),ForeColor=Muted,Location=new Point(18,222),Size=new Size(614,45)});
                var ok=new PolishedButton{Primary=true,Text=L.T("Продолжить"),Location=new Point(18,270),Size=new Size(305,34)};
                var cancel=new PolishedButton{Text=L.T("Отмена"),Location=new Point(330,270),Size=new Size(302,34),DialogResult=DialogResult.Cancel};
                ok.Click+=(o,e)=>{
                    Uri u;string h=digest.Text.Trim();
                    if(!Uri.TryCreate(input.Text.Trim(),UriKind.Absolute,out u)||!ImageDownload.Allowed(u)||(deployImage&&!ImageDownload.ValidHash(h))||(!String.IsNullOrEmpty(h)&&!ImageDownload.ValidHash(h))){
                        MessageBox.Show(dlg,L.T("Проверьте HTTPS-ссылку, тип файла и SHA-256."));return;
                    }
                    uri=u;dlg.DialogResult=DialogResult.OK;
                };
                dlg.Controls.Add(ok);dlg.Controls.Add(cancel);dlg.AcceptButton=ok;dlg.CancelButton=cancel;
                if(dlg.ShowDialog(this)!=DialogResult.OK)return;
                ext="."+format.SelectedItem.ToString().ToLowerInvariant();hash=digest.Text.Trim();
            }
            folder=PickFolder();if(folder==null)return;
            var source=new CancellationTokenSource();downloadCancel=source;
            DoWork(()=>{
                DownloadedImage downloaded=null;
                try{
                    if(deployImage)Host.Read().Verify(mode,m,c);
                    downloaded=ImageDownload.Get(uri,ext,hash,mode,folder,Report,source.Token,ReportProgress);
                    source.Token.ThrowIfCancellationRequested();
                    if(deployImage){
                        Invoke(new Action(()=>{cancelDownload.Visible=false;HideProgress();}));
                        var p=Deployment.FromMedia(hv,mode,folder,downloaded.Path,m,c,PickImage,Report,diskOptions);
                        if(p==null){Invoke(new Action(()=>MessageBox.Show(this,L.T("Развёртывание отменено. Файл сохранён: ")+downloaded.Path)));return;}
                        store.Items.Add(p);store.Save();
                        try{File.Delete(downloaded.Path);}catch(Exception ex){Invoke(new Action(()=>MessageBox.Show(this,L.T("Не удалось удалить временный образ: ")+ex.Message)));}
                        Invoke(new Action(()=>MessageBox.Show(this,L.T("VHDX создан из WIM/ESD. Первый запуск доступен.")+DiskSizeText(p),"Windows Sandbox Manager",MessageBoxButtons.OK,MessageBoxIcon.Information)));
                    }else{
                        string result=L.T("VHDX скачан. Для запуска используйте импорт VHDX.")+"\n"+downloaded.Path+"\nSHA-256: "+downloaded.Hash+"\n"+(downloaded.Verified?L.T("Совпадает с указанным SHA-256."):L.T("Контрольный хеш не указан. Подлинность не подтверждена."));
                        Invoke(new Action(()=>{
                            if(MessageBox.Show(this,result+"\n\n"+L.T("Открыть папку?"),"Windows Sandbox Manager",MessageBoxButtons.YesNo,MessageBoxIcon.Information)==DialogResult.Yes)
                                Process.Start(new ProcessStartInfo(Path.GetDirectoryName(downloaded.Path)){UseShellExecute=true});
                        }));
                    }
                }catch(OperationCanceledException){
                    Invoke(new Action(()=>MessageBox.Show(this,L.T("Загрузка отменена.")+(downloaded!=null?"\n"+downloaded.Path:""))));
                }catch(Exception e){throw new InvalidOperationException(e.Message+(downloaded!=null?"\n"+downloaded.Path:""),e);}
                finally{Invoke(new Action(()=>{downloadCancel=null;cancelDownload.Visible=false;source.Dispose();}));}
            });
            dbi.Visible=false;diskSettings.Visible=false;cancelDownload.Text=L.T("Отменить загрузку");cancelDownload.Visible=true;cancelDownload.Enabled=true;
        }
        void AutoCreate(){
            string mode=Mode;int m=(int)ram.Value,c=(int)cpu.Value;var diskOptions=CurrentDiskDraft().Copy();
            string folder=PickFolder();if(folder==null)return;
            string info=mode=="win10"?L.T("Windows 10 LTSC 2019 Evaluation (английский). Архивная ссылка Microsoft может больше не работать."):Deployment.IsLegacy11(mode)?L.T("Windows 11 21H2 Enterprise Evaluation, build 22000.194 (английский). Архивная ссылка Microsoft может быть недоступна; выпуск больше не получает обновления безопасности."):L.T("Windows 11 Enterprise Evaluation (английский, 90 дней).");
            if(!Confirm(info+L.T("\nСкачать ISO с Microsoft и развернуть VHDX в ")+folder+L.T("?\nПотребуется интернет и несколько гигабайт свободного места для временного ISO. После успешного развёртывания ISO удалится. Размер VHDX до 10 ГБ не гарантирован.\nИспользуйте оценочную версию в соответствии с условиями Microsoft.")))return;
            var source=new CancellationTokenSource();downloadCancel=source;
            DoWork(()=>{
                string iso=null;
                try{
                    Host.Read().Verify(mode,m,c);
                    iso=OfficialDownload.Get(mode,folder,Report,source.Token,ReportProgress);
                    BeginInvoke(new Action(()=>{cancelDownload.Visible=false;HideProgress();}));
                    source.Token.ThrowIfCancellationRequested();
                    var p=Deployment.FromIso(hv,mode,folder,iso,m,c,PickImage,Report,diskOptions);
                    if(p==null){Report(L.T("Развёртывание отменено. ISO сохранён: ")+iso);return;}
                    store.Items.Add(p);store.Save();
                    try{OfficialDownload.RemoveOwnIso(iso);}catch(Exception ex){Report(L.T("VHDX создан. Не удалось удалить временный ISO: ")+ex.Message);}
                    Report(L.T("VHDX создан. Первый запуск доступен.")+DiskSizeText(p));
                }catch(OperationCanceledException){Report(L.T("Загрузка отменена.")+(iso!=null?L.T("\nЗагруженный ISO сохранён: ")+iso:""));}
                catch(Exception ex){throw new InvalidOperationException(ex.Message+(iso!=null?L.T("\nЗагруженный ISO сохранён: ")+iso:""),ex);}
                finally{BeginInvoke(new Action(()=>{downloadCancel=null;cancelDownload.Visible=false;source.Dispose();}));}
            });
            dbi.Visible=false;diskSettings.Visible=false;cancelDownload.Visible=true;cancelDownload.Enabled=true;
        }
        void RunDbi(){
            if(busy||Mode=="native")return;
            string mode=Mode;bool build;
            using(var dlg=new Form{Text="Dynamic Base Lab",StartPosition=FormStartPosition.CenterParent,ClientSize=new Size(600,210),FormBorderStyle=FormBorderStyle.FixedDialog,MaximizeBox=false,MinimizeBox=false}){
                dlg.Controls.Add(new Label{Location=new Point(16,16),Size=new Size(568,119),Text=L.T("Экспериментальная общая база файлов Windows: сравнение SHA-256, сжатие и повторное использование блоков. VHDX не создаётся. Запуск гостя пока не поддерживается. Можно рассчитать размер или создать базу с лимитом 3 ГиБ."),Font=Font});
                dlg.Controls.Add(new Button{Text=L.T("Рассчитать размер"),Location=new Point(16,150),Size=new Size(180,42),DialogResult=DialogResult.No});
                dlg.Controls.Add(new Button{Text=L.T("Создать базу ≤ 3 ГиБ"),Location=new Point(204,150),Size=new Size(200,42),DialogResult=DialogResult.Yes});
                var cancel=new Button{Text=L.T("Отмена"),Location=new Point(412,150),Size=new Size(172,42),DialogResult=DialogResult.Cancel};dlg.Controls.Add(cancel);dlg.CancelButton=cancel;
                var answer=dlg.ShowDialog(this);if(answer!=DialogResult.Yes&&answer!=DialogResult.No)return;build=answer==DialogResult.Yes;
            }
            string media,folder;
            using(var f=new OpenFileDialog{Filter=L.T("ISO или WIM (*.iso;*.wim)|*.iso;*.wim"),CheckFileExists=true}){if(f.ShowDialog(this)!=DialogResult.OK)return;media=f.FileName;}
            using(var f=new FolderBrowserDialog{Description=L.T("Папка отчёта и экспериментальной базы (локальный NTFS)"),ShowNewFolderButton=true}){if(f.ShowDialog(this)!=DialogResult.OK)return;folder=f.SelectedPath;}
            var source=new CancellationTokenSource();downloadCancel=source;
            DoWork(()=>{
                try{
                    string result=DynamicBase.FromMedia(mode,media,folder,build,PickImage,Report,source.Token);
                    Invoke(new Action(()=>MessageBox.Show(this,result,"Dynamic Base Lab",MessageBoxButtons.OK,MessageBoxIcon.Information)));
                }finally{
                    Invoke(new Action(()=>{downloadCancel=null;cancelDownload.Visible=false;cancelDownload.Text=L.T("Отменить загрузку");source.Dispose();}));
                }
            });
            dbi.Visible=false;diskSettings.Visible=false;cancelDownload.Text=L.T("Отмена");cancelDownload.Visible=true;cancelDownload.Enabled=true;
        }
        void CreateIso(){CreateMedia(false);}
        void CreateMedia(bool noIso){
            string iso,folder,mode=Mode;int m=(int)ram.Value,c=(int)cpu.Value;var diskOptions=CurrentDiskDraft().Copy();
            if(hv==null||host==null||Current!=null)return;
            string filter=noIso?L.T("Образ Windows (*.wim;*.esd)|*.wim;*.esd"):L.T("Образ Windows (*.iso;*.wim;*.esd)|*.iso;*.wim;*.esd");
            using(var file=new OpenFileDialog{Filter=filter,CheckFileExists=true}){if(file.ShowDialog(this)!=DialogResult.OK)return;iso=file.FileName;}
            if(noIso&&Path.GetExtension(iso).Equals(".iso",StringComparison.OrdinalIgnoreCase)){MessageBox.Show(L.T("Выберите WIM или ESD."));return;}
            folder=PickFolder();if(folder==null)return;
            if(!Confirm(L.T("Создать VHDX в ")+folder+"?\n"+String.Format(L.T("Ёмкость гостя: {0} ГиБ • бюджет хоста: {1}"),diskOptions.CapacityGiB,LimitText(diskOptions.HostLimitBytes))))return;
            DoWork(()=>{Host.Read().Verify(mode,m,c);var p=Deployment.FromMedia(hv,mode,folder,iso,m,c,PickImage,Report,diskOptions);if(p!=null){store.Items.Add(p);store.Save();Report(L.T("VHDX готов: ")+(new FileInfo(p.Disk).Length/(double)NativeTools.GB).ToString("0.0")+L.T(" ГБ. Выполните первичную настройку."));}});
        }
        void ImportDisk(){
            string source,folder,mode=Mode;int m=(int)ram.Value,c=(int)cpu.Value;var diskOptions=CurrentDiskDraft().Copy();
            using(var file=new OpenFileDialog{Filter=L.T("Готовый VHDX (*.vhdx)|*.vhdx"),CheckFileExists=true}){if(file.ShowDialog(this)!=DialogResult.OK)return;source=Path.GetFullPath(file.FileName);}
            folder=PickFolder();if(folder==null)return;
            if(!Confirm(L.T("Использовать готовый самостоятельный GPT/UEFI VHDX? Он должен быть отключён, не зашифрован и не иметь родительского диска. Лаунчер создаст разностный файл. Не перемещайте исходный диск.")))return;
            DoWork(()=>{Host.Read().Verify(mode,m,c);NativeTools.SafeFolder(Path.GetDirectoryName(source));if((File.GetAttributes(source)&FileAttributes.ReparsePoint)!=0)throw new InvalidOperationException(L.T("VHDX перенаправлен."));
                hv.ValidateImportBase(source);long actualCapacity=hv.DiskCapacity(source);DiskBudget.Check(NativeTools.FileBytes(source),diskOptions.HostLimitBytes);string dir=NativeTools.NewFolder(folder);NativeTools.CheckFree(dir,4*NativeTools.GB);string child=Path.Combine(dir,"system.vhdx");hv.NewDisk(child,0,source);
                var p=hv.Create(mode,dir,child,source,m,c,true);p.CapacityBytes=actualCapacity;p.HostLimitBytes=diskOptions.HostLimitBytes;store.Items.Add(p);store.Save();});
        }
        void StartSelected(){
            if(busy||emergencyBusy)return;
            emergencyRequested=false;
            string mode=Mode;int m=(int)ram.Value,c=(int)cpu.Value;bool net=internet.Checked,cam=camera.Checked,audio=mic.Checked,files=drag.Checked,reset=clean.Checked;
            var appearanceForLaunch=appearance.Copy();
            if(Deployment.IsLegacy11(mode)&&net&&!Confirm(L.T("Windows 11 21H2 не получает обновления безопасности. Подключить эту VM к сети всё равно?")))return;
            var sw=switches.SelectedItem as SwitchChoice;string id=sw!=null?sw.Id:null;
            var p=Current;
            bool recover=p!=null&&p.MaintenancePending;
            if(recover&&!Confirm(L.T("Оптимизация не завершилась. Проверьте журнал и убедитесь, что DISM/Hyper-V больше не работают с диском. Проверить базу и продолжить обычный запуск?")))return;
            if(mode!="native"&&p!=null&&!p.Ready){
                try{if(NativeTools.VirtualDiskBytes(p.Folder)>10L*NativeTools.GB&&!Confirm(L.T("Размер VHDX уже больше 10 ГБ. Продолжить запуск?")))return;}
                catch(Exception ex){MessageBox.Show(ex.Message);return;}
            }
            if(mode!="native"&&p!=null&&net&&id==null){MessageBox.Show(L.T("Выберите виртуальный коммутатор Hyper-V или выключите интернет."));return;}
            DoWork(()=>{
                if(mode=="native"){Host.Read().Verify(mode,m,c);NativeSandbox.Open(root,m,net,cam,audio,files,appearanceForLaunch);return;}
                if(p==null)throw new InvalidOperationException(L.T("Сначала подготовьте VHDX."));
                if(p.LabSession)throw new InvalidOperationException(L.T("Защищённая сессия ещё не сброшена. Выключите VM и дождитесь восстановления."));
                if(!hv.Off(p)){hv.Connect(p);return;}
                Host.Read().Verify(mode,m,c);
                if(p.CapacityBytes==0){p.CapacityBytes=hv.DiskCapacity(String.IsNullOrEmpty(p.Parent)?p.Disk:p.Parent);store.Save();}
                if(p.HostLimitBytes>0)DiskBudget.CheckProfile(p);
                if(recover){hv.VerifyMaintenanceFinished(p);p.MaintenancePending=false;store.Save();}
                hv.RequireTpm(p);hv.Reset(p,store);hv.VerifyFixed(p);
                if(p.HostLimitBytes>0)DiskBudget.CheckProfile(p);
                NativeTools.CheckFree(p.Folder,4L*NativeTools.GB);
                hv.SetResources(p,m,c);hv.Network(p,net,id);
                if(p.Ready&&reset&&!p.FixedDisk)hv.BeginSnapshot(p,store);
                // Do not launch if device restrictions could not be applied.
                Deployment.GuestPolicies(hv,p,cam,audio,files);
                if(p.HostLimitBytes>0)DiskBudget.CheckProfile(p);
                budgetStopRequested.Remove(p.Id);GuardedStart(p);
            });
        }
        void Monitor(){
            if(busy||emergencyBusy||hv==null)return;
            try {
                foreach(var activeLab in store.Items.Where(x=>x.LabSession)){
                    if(hv.Off(activeLab))continue;
                    try{hv.VerifyLabIsolation(activeLab,true);}
                    catch(Exception ex){
                        string message=L.T("Нарушены условия изоляции LAB. Запрошено аварийное отключение: ")+ex.Message;
                        DoWork(()=>{Report(message);lock(launchGuard){new HyperV().EmergencyOff(activeLab);}Invoke(new Action(()=>MessageBox.Show(this,message,"Malware LAB",MessageBoxButtons.OK,MessageBoxIcon.Warning)));});
                        return;
                    }
                }
                foreach(var limited in store.Items.Where(x=>x.HostLimitBytes>0)){
                    if(hv.Off(limited)){budgetStopRequested.Remove(limited.Id);continue;}
                    if(budgetStopRequested.Contains(limited.Id))continue;
                    long used=DiskBudget.Used(limited);
                    if(DiskBudget.Near(used,limited.HostLimitBytes)){
                        budgetStopRequested.Add(limited.Id);
                        string note=String.Format(L.T(limited.LabSession?"VM «{0}» приблизилась к бюджету: {1:0.00} / {2:0.00} ГиБ. Запрошено аварийное отключение.":"VM «{0}» приблизилась к бюджету: {1:0.00} / {2:0.00} ГиБ. Запрошено штатное выключение."),limited.Name,used/(double)NativeTools.GB,limited.HostLimitBytes/(double)NativeTools.GB);
                        DoWork(()=>{Report(note);if(limited.LabSession){lock(launchGuard){new HyperV().EmergencyOff(limited);}}else hv.Stop(limited);Invoke(new Action(()=>MessageBox.Show(this,note,"Windows Sandbox Manager",MessageBoxButtons.OK,MessageBoxIcon.Warning)));});return;
                    }
                }
                var p=store.Items.FirstOrDefault(x=>!String.IsNullOrEmpty(x.Snapshot)&&x.Id!=blockedReset&&hv.Off(x));
                if(p!=null){DoWork(()=>{try{hv.Reset(p,store);}catch{blockedReset=p.Id;throw;}});return;}
                UpdateState();
            }catch(Exception e){error.Text=e.Message;}
        }
    }
    internal static class SelfTest {
        public static int Run(){
            try{
                if(Host.Limit(8192)!=7168||Host.Limit(4096)!=3072||Host.Limit(1024)!=0)throw new Exception("RAM limit test");
                if(!Deployment.Eligible("win10","x64","10.0.17763","EnterpriseS","Client")||Deployment.Eligible("win10","x64","10.0.19044","EnterpriseS","Client")||!Deployment.Eligible("win11","x64","10.0.26100","Professional","Client")||Deployment.Eligible("win11","arm64","10.0.26100","Professional","Client"))throw new Exception("ISO edition test");
                if(Deployment.Required("win10",10*NativeTools.GB)!=20*NativeTools.GB||Deployment.Required("win11",35*NativeTools.GB)!=39*NativeTools.GB)throw new Exception("disk free-space test");
                foreach(bool n in new[]{false,true})foreach(bool v in new[]{false,true})foreach(bool a in new[]{false,true})foreach(bool f in new[]{false,true}){
                    var x=NativeSandbox.Configuration(2048,n,v,a,f).Root;
                    if(x.Element("Networking").Value!=(n?"Default":"Disable")||x.Element("VideoInput").Value!=(v?"Enable":"Disable")||x.Element("AudioInput").Value!=(a?"Enable":"Disable")||x.Element("ClipboardRedirection").Value!=(f?"Enable":"Disable"))throw new Exception("native XML test");
                }
                if(!OfficialDownload.Allowed(new Uri("https://software-download.microsoft.com/x.iso"))||OfficialDownload.Allowed(new Uri("https://microsoft.com.example.org/x.iso"))||OfficialDownload.Allowed(new Uri("http://microsoft.com/x.iso")))throw new Exception("download origin test");
                if(NativeTools.Arg("C:\\a b\\")!="\"C:\\a b\\\\\"")throw new Exception("argument quoting test");
                DynamicBase.SelfTest();ImageDownload.SelfTest();NativeAppearance.SelfTest();DownloadMeter.SelfTest();DiskBudget.SelfTest();ModernTheme.SelfTest();FrameMotion.SelfTest();GlassBackdrop.SelfTest();LauncherLayout.SelfTest();LauncherPreferences.SelfTest();Deployment.ImageParserSelfTest();LabLog.SelfTest();DistinctChangeWindow.SelfTest();
                if(!Deployment.Eligible("win11-21h2","x64","10.0.22000.194","EnterpriseEval","Client")||
                    Deployment.Eligible("win11-21h2","x64","10.0.22621","Professional","Client")||
                    Deployment.Eligible("win11-21h2","x64","10.0.21996","Professional","Client")||
                    Deployment.Eligible("win11","x64","10.0.22000","Enterprise","Client")||
                    !OfficialDownload.Allowed(OfficialDownload.Source("win11-21h2"))||OfficialDownload.ExpectedSize("win11-21h2")!=5004828672L||
                    !ImageDownload.ValidHash(OfficialDownload.ExpectedHash("win11-21h2")))throw new Exception("21H2 selection test");
                if(!Deployment.MediaSupported("install.WIM")||!Deployment.MediaSupported("install.esd")||!Deployment.MediaSupported("image.iso")||Deployment.MediaSupported("setup.exe"))throw new Exception("Media extension test failed.");
                return 0;
            }catch(Exception e){MessageBox.Show("Self-test failed: "+e.Message);return 1;}
        }
    }
}
