using System;
using System.Collections.Generic;
using System.ComponentModel;
using System.Diagnostics;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Drawing.Imaging;
using System.IO;
using System.Linq;
using System.Runtime.InteropServices;
using System.Threading;
using System.Windows.Forms;
using System.Xml;
using System.Xml.Linq;
using Microsoft.Win32;

namespace WindowsSandboxManager {
    internal sealed class AppearanceOptions {
        public string Wallpaper="",Label="";
        public bool HasChanges{get{return !String.IsNullOrEmpty(Wallpaper)||!String.IsNullOrEmpty(Label);}}
        public AppearanceOptions Copy(){return new AppearanceOptions{Wallpaper=Wallpaper,Label=Label};}
    }
    internal static class NativeAppearance {
        const string StageDirectory="NativeAppearance",GuestDir=@"C:\WSM-Appearance";
        const string ExeName="WindowsSandboxManager.exe",ConfigName="appearance.xml",ImageName="wallpaper.bmp";
        const string GuestExe=GuestDir+@"\"+ExeName;
        public static bool ValidLabel(string value){
            if(String.IsNullOrWhiteSpace(value)||value.Length>32)return false;
            return value.All(c=>!Char.IsControl(c)&&"\\/:*?\"<>|".IndexOf(c)<0);
        }
        public static bool SupportedWallpaper(string path){
            if(String.IsNullOrWhiteSpace(path))return false;
            string ext=Path.GetExtension(path).ToLowerInvariant();
            return ext==".jpg"||ext==".jpeg"||ext==".png"||ext==".bmp";
        }
        public static string Summary(AppearanceOptions options){
            string wallpaper=String.IsNullOrEmpty(options.Wallpaper)?L.T("стандартные"):Path.GetFileName(options.Wallpaper);
            string label=String.IsNullOrEmpty(options.Label)?L.T("стандартная"):options.Label;
            return L.T("Обои: ")+wallpaper+"  •  "+L.T("Метка C: ")+label;
        }
        // Copy only the selected picture; never map its parent directory. Re-encode
        // at a reasonable size to remove private EXIF metadata and limit staging size.
        public static Bitmap LoadWallpaper(string path,int maxSide){
            if(!SupportedWallpaper(path)||!File.Exists(path))throw new IOException(L.T("Выберите существующий файл JPG, PNG или BMP."));
            if(new FileInfo(path).Length>25L*1024*1024)throw new IOException(L.T("Файл обоев слишком большой (максимум 25 МБ)."));
            using(var stream=new FileStream(path,FileMode.Open,FileAccess.Read,FileShare.Read))
            using(var image=Image.FromStream(stream,true,true)){
                if(image.Width<=0||image.Height<=0||(long)image.Width*image.Height>50000000L)
                    throw new IOException(L.T("Слишком большое разрешение изображения."));
                double scale=Math.Min(1.0,Math.Min(maxSide/(double)image.Width,maxSide/(double)image.Height));
                int w=Math.Max(1,(int)Math.Round(image.Width*scale)),h=Math.Max(1,(int)Math.Round(image.Height*scale));
                var bitmap=new Bitmap(w,h,PixelFormat.Format24bppRgb);
                try{
                    using(var g=Graphics.FromImage(bitmap)){
                        g.Clear(Color.Black);g.InterpolationMode=InterpolationMode.HighQualityBicubic;
                        g.DrawImage(image,new Rectangle(0,0,w,h));
                    }
                    return bitmap;
                }catch{bitmap.Dispose();throw;}
            }
        }
        internal static void AddMapping(XDocument wsb,string hostFolder){
            if(wsb.Root==null||wsb.Root.Name!="Configuration"||wsb.Root.Element("MappedFolders")!=null||wsb.Root.Element("LogonCommand")!=null)
                throw new ArgumentException("Unexpected .wsb structure");
            wsb.Root.Add(new XElement("MappedFolders",
                new XElement("MappedFolder",new XElement("HostFolder",hostFolder),
                    new XElement("SandboxFolder",GuestDir),new XElement("ReadOnly","true"))));
            // Constant command path. No user input is interpolated into a shell.
            wsb.Root.Add(new XElement("LogonCommand",new XElement("Command",GuestExe+" --guest-appearance")));
        }
        public static string Prepare(string root,XDocument wsb,AppearanceOptions options){
            if(!options.HasChanges)throw new ArgumentException("No customization");
            if(!String.IsNullOrEmpty(options.Label)&&!ValidLabel(options.Label))throw new ArgumentException(L.T("Введите корректную метку диска (от 1 до 32 символов)."));
            string stages=Path.Combine(NativeTools.SafeFolder(root),StageDirectory);
            Directory.CreateDirectory(stages);NativeTools.SafeFolder(stages);
            string dir=Path.Combine(stages,Guid.NewGuid().ToString("N"));
            Directory.CreateDirectory(dir);NativeTools.SafeFolder(dir);
            string payload=Path.Combine(dir,"payload");Directory.CreateDirectory(payload);NativeTools.SafeFolder(payload);
            try{
                File.Copy(Application.ExecutablePath,Path.Combine(payload,ExeName),false);
                bool wallpaper=!String.IsNullOrEmpty(options.Wallpaper);
                if(wallpaper)using(var bitmap=LoadWallpaper(options.Wallpaper,1920))bitmap.Save(Path.Combine(payload,ImageName),ImageFormat.Bmp);
                new XDocument(new XElement("Appearance",new XElement("Language",L.Index),
                    new XElement("Wallpaper",wallpaper),new XElement("Label",options.Label??""))).Save(Path.Combine(payload,ConfigName));
                string file=Path.Combine(dir,"OriginalSandbox.wsb");
                // Only this payload folder is visible inside the guest, read-only.
                AddMapping(wsb,payload);wsb.Save(file);return file;
            }catch{
                // Remove only our newly created, known files, never a user folder.
                try{RemoveStage(dir);}catch{}
                throw;
            }
        }
        static bool OrdinaryDirectory(string path){
            return Directory.Exists(path)&&(File.GetAttributes(path)&FileAttributes.ReparsePoint)==0;
        }
        static void DeleteKnown(string folder,string name){
            string path=Path.Combine(folder,name);
            if(!File.Exists(path))return;
            if((File.GetAttributes(path)&FileAttributes.ReparsePoint)!=0)throw new IOException("Unexpected reparse point");
            File.Delete(path);
        }
        static void RemoveStage(string dir){
            Guid id;if(!Guid.TryParseExact(Path.GetFileName(dir),"N",out id)||!OrdinaryDirectory(dir))throw new IOException("Unexpected session folder");
            string payload=Path.Combine(dir,"payload");
            if(Directory.Exists(payload)){
                if(!OrdinaryDirectory(payload))throw new IOException("Unexpected payload folder");
                // Refuse if anything besides our own expected files is present.
                var permitted=new HashSet<string>(new[]{ExeName,ConfigName,ImageName},StringComparer.OrdinalIgnoreCase);
                if(Directory.GetFileSystemEntries(payload).Any(f=>!permitted.Contains(Path.GetFileName(f))))throw new IOException("Unexpected payload file");
                DeleteKnown(payload,ExeName);DeleteKnown(payload,ConfigName);DeleteKnown(payload,ImageName);
                Directory.Delete(payload,false);
            }
            DeleteKnown(dir,"OriginalSandbox.wsb");Directory.Delete(dir,false);
        }
        public static int Cleanup(string root){
            string stages=Path.Combine(root,StageDirectory);if(!Directory.Exists(stages))return 0;
            NativeTools.SafeFolder(stages);
            // Extra guard, plus explicit confirmation in UI. Never terminate sandbox.
            foreach(string name in new[]{"WindowsSandbox","WindowsSandboxClient","WindowsSandboxRemoteSession"}){
                var processes=Process.GetProcessesByName(name);int count=processes.Length;
                foreach(var process in processes)process.Dispose();
                if(count>0)throw new IOException(L.T("Закройте все окна Windows Sandbox перед очисткой."));
            }
            int removed=0;var errors=new List<string>();
            foreach(string dir in Directory.GetDirectories(stages)){
                Guid id;if(!Guid.TryParseExact(Path.GetFileName(dir),"N",out id))continue;
                try{RemoveStage(dir);removed++;}catch(Exception e){errors.Add(Path.GetFileName(dir)+": "+e.Message);}
            }
            if(errors.Count>0)throw new IOException(L.T("Некоторые временные файлы не удалены: ")+String.Join("; ",errors));
            return removed;
        }
        [DllImport("user32.dll",CharSet=CharSet.Unicode,SetLastError=true,ExactSpelling=true)]
        [return:MarshalAs(UnmanagedType.Bool)]
        static extern bool SystemParametersInfoW(uint action,uint param,string value,uint flags);
        [DllImport("kernel32.dll",CharSet=CharSet.Unicode,SetLastError=true,ExactSpelling=true)]
        [return:MarshalAs(UnmanagedType.Bool)]
        static extern bool SetVolumeLabelW(string root,string name);
        static string Text(int lang,string ru,string uk,string en){return lang==1?uk:lang==2?en:ru;}
        internal static bool GuestContext(string username,string exe,string systemRoot){
            return String.Equals(username,"WDAGUtilityAccount",StringComparison.OrdinalIgnoreCase)&&
                String.Equals(exe,GuestExe,StringComparison.OrdinalIgnoreCase)&&
                String.Equals(systemRoot,@"C:\",StringComparison.OrdinalIgnoreCase);
        }
        // The only entry point that writes personalization data. It refuses to run
        // outside the documented Sandbox account AND exact mapped executable path.
        public static int GuestRun(){
            if(!GuestContext(Environment.UserName,Application.ExecutablePath,Path.GetPathRoot(Environment.SystemDirectory))){
                MessageBox.Show("Appearance command refused: not the expected Windows Sandbox context.","Windows Sandbox Manager",MessageBoxButtons.OK,MessageBoxIcon.Warning);
                return 1;
            }
            int lang=0;var errors=new List<string>();
            try{
                XDocument settings;
                var readerSettings=new XmlReaderSettings{DtdProcessing=DtdProcessing.Prohibit,XmlResolver=null,MaxCharactersInDocument=4096};
                using(var reader=XmlReader.Create(Path.Combine(GuestDir,ConfigName),readerSettings))settings=XDocument.Load(reader);
                if(settings.Root==null||settings.Root.Name!="Appearance")throw new IOException("Invalid appearance settings");
                int parsed;if(Int32.TryParse((string)settings.Root.Element("Language"),out parsed)&&parsed>=0&&parsed<=2)lang=parsed;
                bool wallpaper=String.Equals((string)settings.Root.Element("Wallpaper"),"true",StringComparison.OrdinalIgnoreCase);
                string label=(string)settings.Root.Element("Label")??"";
                if(wallpaper){
                    try{
                        string local=Path.Combine(Environment.GetFolderPath(Environment.SpecialFolder.LocalApplicationData),"WSM-Appearance");
                        Directory.CreateDirectory(local);
                        string image=Path.Combine(local,ImageName);
                        File.Copy(Path.Combine(GuestDir,ImageName),image,true);
                        using(var desktop=Registry.CurrentUser.OpenSubKey(@"Control Panel\Desktop",true)){
                            if(desktop==null)throw new IOException("Desktop registry unavailable");
                            desktop.SetValue("WallpaperStyle","10",RegistryValueKind.String);
                            desktop.SetValue("TileWallpaper","0",RegistryValueKind.String);
                        }
                        // Fill wallpaper; update HKCU and notify the guest shell.
                        if(!SystemParametersInfoW(20,0,image,3))throw new Win32Exception(Marshal.GetLastWin32Error());
                        Thread.Sleep(1500);
                        if(!SystemParametersInfoW(20,0,image,3))throw new Win32Exception(Marshal.GetLastWin32Error());
                    }catch(Exception e){errors.Add(Text(lang,"Обои: ","Шпалери: ","Wallpaper: ")+e.Message);}
                }
                if(label.Length>0){
                    try{
                        if(!ValidLabel(label))throw new ArgumentException("Invalid volume label");
                        if(!SetVolumeLabelW(@"C:\",label))throw new Win32Exception(Marshal.GetLastWin32Error());
                    }catch(Exception e){errors.Add(Text(lang,"Метка диска C: ","Мітка диска C: ","C: volume label: ")+e.Message);}
                }
            }catch(Exception e){errors.Add(e.Message);}
            if(errors.Count>0){
                MessageBox.Show(Text(lang,"Не все настройки удалось применить в песочнице:","Не всі налаштування вдалося застосувати в пісочниці:","Some Sandbox appearance settings could not be applied:")+"\n"+String.Join("\n",errors),
                    "Windows Sandbox Manager",MessageBoxButtons.OK,MessageBoxIcon.Warning);return 1;
            }
            return 0;
        }
        public static void SelfTest(){
            if(!ValidLabel("Моя песочница")||!ValidLabel(new string('a',32))||ValidLabel(new string('a',33))||
                ValidLabel("C:\\")||ValidLabel("a:b")||ValidLabel("bad\nname")||ValidLabel(" ")||
                !SupportedWallpaper("wallpaper.JPG")||SupportedWallpaper("program.exe"))throw new Exception("Appearance option validation");
            if(!GuestContext("WDAGUtilityAccount",GuestExe,@"C:\")||
                GuestContext(Environment.UserName,@"C:\Users\example\WindowsSandboxManager.exe",@"C:\")||
                GuestContext("WDAGUtilityAccount",GuestExe,@"D:\"))throw new Exception("Appearance guest guard");
            var doc=NativeSandbox.Configuration(2048,false,false,false,false);
            if(doc.Root.Element("MappedFolders")!=null||doc.Root.Element("LogonCommand")!=null)throw new Exception("Default Sandbox isolation");
            string host=@"C:\Test & preview\payload";AddMapping(doc,host);
            var map=doc.Root.Element("MappedFolders").Element("MappedFolder");
            if(map.Element("HostFolder").Value!=host||map.Element("ReadOnly").Value!="true"||
                map.Element("SandboxFolder").Value!=GuestDir||doc.Root.Element("LogonCommand").Element("Command").Value!=GuestExe+" --guest-appearance"||
                doc.Root.Element("ClipboardRedirection").Value!="Disable"||doc.Root.Element("Networking").Value!="Disable")throw new Exception("Appearance mapping test");
            var roundtrip=XDocument.Parse(doc.ToString());
            if(roundtrip.Root.Element("MappedFolders").Element("MappedFolder").Element("HostFolder").Value!=host)throw new Exception("Appearance XML escaping");
        }
    }
}

namespace WindowsSandboxManager {
    internal sealed class AppearanceDialog:Form {
        readonly PictureBox preview=new PictureBox();
        readonly Label photoName=new Label();
        readonly TextBox diskLabel=new TextBox();
        string photo;
        public AppearanceOptions Result{get;private set;}
        readonly Color ink=Color.FromArgb(24,39,63),muted=Color.FromArgb(82,101,125),blue=Color.FromArgb(27,104,206);
        public AppearanceDialog(AppearanceOptions current){
            Text=L.T("Оформление Sandbox");StartPosition=FormStartPosition.CenterParent;ClientSize=new Size(660,370);
            FormBorderStyle=FormBorderStyle.FixedDialog;MaximizeBox=false;MinimizeBox=false;AutoScaleMode=AutoScaleMode.Dpi;
            Font=new Font("Segoe UI",10);BackColor=Color.FromArgb(235,241,248);ForeColor=ink;
            try{Icon=System.Drawing.Icon.ExtractAssociatedIcon(Application.ExecutablePath);}catch{}
            Controls.Add(new Label{Text=L.T("Оформление оригинального Sandbox"),Font=new Font("Segoe UI Semibold",17),Location=new Point(18,11),Size=new Size(624,37)});
            preview.Location=new Point(18,59);preview.Size=new Size(228,135);preview.SizeMode=PictureBoxSizeMode.Zoom;preview.BackColor=Color.FromArgb(25,46,78);preview.BorderStyle=BorderStyle.FixedSingle;Controls.Add(preview);
            Controls.Add(new Label{Text=L.T("Обои рабочего стола"),Font=new Font("Segoe UI Semibold",11),Location=new Point(258,59),Size=new Size(385,25)});
            photoName.Location=new Point(258,89);photoName.Size=new Size(385,34);photoName.ForeColor=muted;photoName.AutoEllipsis=true;Controls.Add(photoName);
            var choose=MakeButton(L.T("Выбрать изображение…"),258,128,385,35,false);
            var clear=MakeButton(L.T("Стандартные обои"),258,168,385,30,false);
            choose.Click+=(o,e)=>{
                using(var file=new OpenFileDialog{Filter=L.T("Изображения (*.jpg;*.jpeg;*.png;*.bmp)|*.jpg;*.jpeg;*.png;*.bmp"),CheckFileExists=true}){
                    if(file.ShowDialog(this)!=DialogResult.OK)return;
                    try{SetPhoto(file.FileName,true);}catch(Exception ex){MessageBox.Show(this,ex.Message,Text,MessageBoxButtons.OK,MessageBoxIcon.Warning);}
                }
            };
            clear.Click+=(o,e)=>SetPhoto("",false);
            Controls.Add(new Label{Text=L.T("Название диска C:"),Font=new Font("Segoe UI Semibold",11),Location=new Point(18,211),Size=new Size(624,26)});
            diskLabel.Location=new Point(18,241);diskLabel.Size=new Size(624,29);diskLabel.MaxLength=32;diskLabel.Text=current.Label??"";Controls.Add(diskLabel);
            Controls.Add(new Label{Text=L.T("Оставьте поле пустым, чтобы сохранить исходную метку. Буква C: не меняется."),ForeColor=muted,Location=new Point(18,277),Size=new Size(624,43)});
            var save=MakeButton(L.T("Применить"),18,324,307,36,true);
            var cancel=MakeButton(L.T("Отмена"),335,324,307,36,false);cancel.DialogResult=DialogResult.Cancel;CancelButton=cancel;AcceptButton=save;
            save.Click+=(o,e)=>{
                string label=diskLabel.Text.Trim();
                if(label.Length>0&&!NativeAppearance.ValidLabel(label)){MessageBox.Show(this,L.T("Введите корректную метку диска (от 1 до 32 символов)."));return;}
                if(!String.IsNullOrEmpty(photo)&&!File.Exists(photo)){MessageBox.Show(this,L.T("Выберите существующий файл JPG, PNG или BMP."));return;}
                Result=new AppearanceOptions{Label=label,Wallpaper=photo??""};DialogResult=DialogResult.OK;
            };
            try{SetPhoto(current.Wallpaper??"",true);}
            catch{photo=current.Wallpaper??"";photoName.Text=String.IsNullOrEmpty(photo)?L.T("стандартные"):Path.GetFileName(photo);}
        }
        Button MakeButton(string title,int x,int y,int w,int h,bool primary){
            var b=new Button{Text=title,Location=new Point(x,y),Size=new Size(w,h),Font=new Font("Segoe UI Semibold",10),BackColor=primary?blue:Color.White,ForeColor=primary?Color.White:ink,FlatStyle=FlatStyle.Flat};
            b.FlatAppearance.BorderColor=primary?blue:Color.FromArgb(211,223,236);Controls.Add(b);return b;
        }
        void SetPhoto(string path,bool load){
            Bitmap image=null;if(load&&!String.IsNullOrEmpty(path))image=NativeAppearance.LoadWallpaper(path,360);
            var old=preview.Image;preview.Image=image;if(old!=null)old.Dispose();
            photo=path;photoName.Text=String.IsNullOrEmpty(path)?L.T("стандартные"):Path.GetFileName(path);
        }
        protected override void Dispose(bool disposing){
            if(disposing&&preview.Image!=null){var image=preview.Image;preview.Image=null;image.Dispose();}
            base.Dispose(disposing);
        }
    }
}
