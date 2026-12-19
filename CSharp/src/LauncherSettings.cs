using System;
using System.Drawing;
using System.IO;
using System.Windows.Forms;

namespace WindowsSandboxManager {
    // Maps the original 1000 x 700 design to a resizable client area.
    internal sealed class LauncherLayout {
        readonly int width,height,sidebar;
        public LauncherLayout(Size client){
            width=Math.Max(1,client.Width);height=Math.Max(1,client.Height);
            sidebar=Math.Max(1,Math.Min(width-1,(int)Math.Round(Math.Min(340,width*.246))));
        }
        public int SideWidth{get{return sidebar;}}
        public float ScaleFor(bool side){
            double sx=side?sidebar/246.0:(width-sidebar)/754.0;
            return (float)Math.Max(.72,Math.Min(1.55,Math.Min(sx,height/700.0)));
        }
        int X(int value){
            return value<=246?(int)Math.Round(value*sidebar/246.0):
                sidebar+(int)Math.Round((value-246)*(width-sidebar)/754.0);
        }
        int Y(int value){return (int)Math.Round(value*height/700.0);}
        public Rectangle Map(Rectangle r){
            int x=X(r.Left),y=Y(r.Top);
            return new Rectangle(x,y,Math.Max(1,X(r.Right)-x),Math.Max(1,Y(r.Bottom)-y));
        }
        public static void SelfTest(){
            foreach(Size size in new[]{new Size(1000,700),new Size(1920,1080),new Size(860,620),new Size(1366,768)}){
                var l=new LauncherLayout(size);
                Rectangle a=l.Map(new Rectangle(14,655,126,34)),b=l.Map(new Rectangle(146,655,90,34));
                Rectangle ram=l.Map(new Rectangle(490,217,145,31)),cpu=l.Map(new Rectangle(749,217,216,31));
                if(a.Right>=b.Left||b.Right>l.SideWidth||ram.Right>=cpu.Left||cpu.Right>size.Width||b.Bottom>size.Height)
                    throw new Exception("Responsive layout overlap");
                if(l.Map(new Rectangle(0,0,1000,700)).Size!=size)throw new Exception("Responsive layout bounds");
            }
        }
    }
    internal sealed class LauncherPreferences {
        public bool RememberWindow=true,RememberSystem=false,Maximized=false,AnimateTabs=true;
        public int Width=0,Height=0,SystemIndex=1;
        public static LauncherPreferences Load(string root){
            var p=new LauncherPreferences();
            try{
                string file=Path.Combine(root,"launcher-settings.txt");
                if(!File.Exists(file))return p;
                foreach(string line in File.ReadAllLines(file)){
                    int eq=line.IndexOf('=');if(eq<0)continue;
                    string key=line.Substring(0,eq),value=line.Substring(eq+1);bool b;int n;
                    if(key=="rememberWindow"&&Boolean.TryParse(value,out b))p.RememberWindow=b;
                    else if(key=="rememberSystem"&&Boolean.TryParse(value,out b))p.RememberSystem=b;
                    else if(key=="maximized"&&Boolean.TryParse(value,out b))p.Maximized=b;
                    else if(key=="animateTabs"&&Boolean.TryParse(value,out b))p.AnimateTabs=b;
                    else if(key=="width"&&Int32.TryParse(value,out n))p.Width=Math.Max(0,Math.Min(16384,n));
                    else if(key=="height"&&Int32.TryParse(value,out n))p.Height=Math.Max(0,Math.Min(16384,n));
                    else if(key=="system"&&Int32.TryParse(value,out n))p.SystemIndex=Math.Max(0,Math.Min(3,n));
                }
            }catch(IOException){}catch(UnauthorizedAccessException){}
            return p;
        }
        public bool Save(string root){
            try{
                Directory.CreateDirectory(root);
                File.WriteAllLines(Path.Combine(root,"launcher-settings.txt"),new[]{
                    "rememberWindow="+RememberWindow,"rememberSystem="+RememberSystem,"maximized="+Maximized,"animateTabs="+AnimateTabs,
                    "width="+Width,"height="+Height,"system="+SystemIndex});
                return true;
            }catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }
        public static void SelfTest(){
            string path=Path.Combine(Path.GetTempPath(),"WSM-launcher-test-"+Guid.NewGuid().ToString("N"));
            try{
                var p=Load(path);if(!p.RememberWindow||p.RememberSystem||p.SystemIndex!=1)throw new Exception("Default preferences");
                p.RememberSystem=true;p.AnimateTabs=false;p.SystemIndex=3;p.Width=1366;p.Height=768;p.Maximized=true;
                if(!p.Save(path))throw new Exception("Preference save");
                var q=Load(path);
                if(!q.RememberSystem||q.AnimateTabs||q.SystemIndex!=3||q.Width!=1366||q.Height!=768||!q.Maximized)throw new Exception("Preference roundtrip");
            }finally{if(Directory.Exists(path))Directory.Delete(path,true);}
        }
    }

    internal sealed class GlassPreview:Control{
        public bool GlassOn=true;public int Level=1;
        public GlassPreview(){
            SetStyle(ControlStyles.UserPaint|ControlStyles.AllPaintingInWmPaint|ControlStyles.OptimizedDoubleBuffer|ControlStyles.Opaque,true);
            TabStop=false;AccessibleRole=AccessibleRole.Graphic;AccessibleName=L.T("Предпросмотр");
        }
        protected override void OnPaint(PaintEventArgs e){
            var g=e.Graphics;g.Clear(BackColor);g.SmoothingMode=System.Drawing.Drawing2D.SmoothingMode.AntiAlias;
            ModernTheme.PaintGlass(g,new RectangleF(1,1,Width-3,Height-3),13,ModernTheme.TileActive,ModernTheme.Border,GlassOn,Level,false);
            ModernTheme.PaintGlass(g,new RectangleF(12,12,48,48),12,ModernTheme.Accent,ModernTheme.Cyan,GlassOn,Level,false);
            TextRenderer.DrawText(g,"WS",Font,new Rectangle(12,12,48,48),Color.White,TextFormatFlags.HorizontalCenter|TextFormatFlags.VerticalCenter);
            TextRenderer.DrawText(g,GlassOn?"Liquid Glass":L.T("Обычный стиль"),Font,new Rectangle(71,8,Width-79,24),ModernTheme.Text,TextFormatFlags.Left|TextFormatFlags.VerticalCenter|TextFormatFlags.EndEllipsis);
            string quality=GlassOn?L.T(new[]{"Лёгкий","Нормальный","Красивый"}[Level]):L.T("Отключено");
            TextRenderer.DrawText(g,quality,Font,new Rectangle(71,34,Width-79,24),ModernTheme.Muted,TextFormatFlags.Left|TextFormatFlags.VerticalCenter|TextFormatFlags.EndEllipsis);
        }
    }
    internal sealed class LauncherSettingsDialog:Form {
        readonly CheckBox winter=new SwitchCheckBox(),snow=new SwitchCheckBox(),rememberWindow=new SwitchCheckBox(),rememberSystem=new SwitchCheckBox(),animateTabs=new SwitchCheckBox(),glass=new SwitchCheckBox(),hover=new SwitchCheckBox();
        readonly ComboBox language=new ComboBox(),quality=new ComboBox();
        readonly GlassPreview preview=new GlassPreview();
        public bool Winter{get{return winter.Checked;}}
        public bool Snow{get{return snow.Checked;}}
        public bool RememberWindow{get{return rememberWindow.Checked;}}
        public bool RememberSystem{get{return rememberSystem.Checked;}}
        public bool AnimateTabs{get{return animateTabs.Checked;}}
        public int LanguageIndex{get{return language.SelectedIndex;}}
        public bool GlassEnabled{get{return glass.Checked;}}
        public bool HoverAnimation{get{return hover.Checked;}}
        public int GlassQuality{get{return Math.Max(0,quality.SelectedIndex);}}
        public LauncherSettingsDialog(LauncherPreferences p,Action openData,Action copyDiagnostics){
            Text=L.T("Настройки лаунчера");ClientSize=new Size(790,526);
            StartPosition=FormStartPosition.CenterParent;FormBorderStyle=FormBorderStyle.FixedDialog;
            MaximizeBox=false;MinimizeBox=false;ShowInTaskbar=false;
            AutoScaleMode=AutoScaleMode.Dpi;BackColor=ModernTheme.Background;ForeColor=ModernTheme.Text;Font=new Font("Segoe UI",10);
            Put(this,new Label{Text=L.T("Настройки лаунчера"),Font=new Font("Segoe UI Semibold",21)},22,13,746,42);
            var appearance=new Panel{BackColor=ModernTheme.Panel};appearance.Bounds=new Rectangle(18,67,376,390);Controls.Add(appearance);
            var system=new Panel{BackColor=ModernTheme.Panel};system.Bounds=new Rectangle(406,67,366,390);Controls.Add(system);
            Put(appearance,Heading("Оформление"),16,13,344,31);
            Put(appearance,new Label{Text=L.T("Язык")},16,56,104,27);
            language.DropDownStyle=ComboBoxStyle.DropDownList;language.Items.AddRange(new object[]{"Русский","Українська","English"});language.SelectedIndex=L.Index;ModernTheme.Combo(language);
            Put(appearance,language,125,53,234,31);
            glass.Text=L.T("Стиль Liquid Glass");glass.Checked=ModernTheme.GlassEnabled;Put(appearance,glass,16,94,344,30);
            Put(appearance,new Label{Text=L.T("Качество стекла")},16,133,344,24);
            quality.DropDownStyle=ComboBoxStyle.DropDownList;quality.Items.AddRange(new object[]{L.T("Лёгкий"),L.T("Нормальный"),L.T("Красивый")});quality.SelectedIndex=ModernTheme.GlassLevel;ModernTheme.Combo(quality);
            Put(appearance,quality,16,159,344,30);
            Put(appearance,new Label{Text=L.T("Предпросмотр кнопок"),ForeColor=ModernTheme.Muted},16,201,344,23);
            Put(appearance,preview,16,227,344,73);
            glass.CheckedChanged+=(o,e)=>UpdatePreview();quality.SelectedIndexChanged+=(o,e)=>UpdatePreview();UpdatePreview();
            winter.Text=L.T("Новогодняя тема");winter.Checked=ModernTheme.Winter;Put(appearance,winter,16,311,344,30);
            snow.Text=L.T("Анимация снега");snow.Checked=ModernTheme.SnowAnimation;snow.Enabled=winter.Checked;Put(appearance,snow,16,345,344,30);
            winter.CheckedChanged+=(o,e)=>snow.Enabled=winter.Checked;
            Put(system,Heading("Запуск лаунчера"),16,13,334,31);
            rememberWindow.Text=L.T("Запоминать размер и состояние окна");rememberWindow.Checked=p.RememberWindow;Put(system,rememberWindow,12,56,342,32);
            rememberSystem.Text=L.T("Запоминать выбранную систему");rememberSystem.Checked=p.RememberSystem;Put(system,rememberSystem,12,96,342,32);
            animateTabs.Text=L.T("Анимации вкладок");animateTabs.Checked=p.AnimateTabs;Put(system,animateTabs,12,136,342,32);
            hover.Text=L.T("Анимация наведения");hover.Checked=ModernTheme.HoverAnimation;Put(system,hover,12,172,342,32);
            Put(system,new Label{Text=L.T("F11 — полный экран · Esc — выход из полного экрана"),ForeColor=ModernTheme.Muted},16,213,334,52);
            var folder=ButtonAt(system,L.T("Открыть папку данных"),16,270,334,44,false);
            var diagnostics=ButtonAt(system,L.T("Скопировать диагностику"),16,322,334,44,false);
            folder.Click+=(o,e)=>openData();diagnostics.Click+=(o,e)=>copyDiagnostics();
            var ok=ButtonAt(this,L.T("Применить"),406,471,233,41,true);
            var cancel=ButtonAt(this,L.T("Отмена"),647,471,125,41,false);
            ok.DialogResult=DialogResult.OK;cancel.DialogResult=DialogResult.Cancel;AcceptButton=ok;CancelButton=cancel;
        }
        void UpdatePreview(){quality.Enabled=glass.Checked;preview.GlassOn=glass.Checked;preview.Level=GlassQuality;preview.Invalidate();}
        Label Heading(string key){return new Label{Text=L.T(key),Font=new Font("Segoe UI Semibold",13),ForeColor=ModernTheme.Cyan};}
        void Put(Control parent,Control c,int x,int y,int w,int h){
            c.Bounds=new Rectangle(x,y,w,h);c.BackColor=c is ComboBox?ModernTheme.Panel:parent.BackColor;parent.Controls.Add(c);
        }
        Button ButtonAt(Control parent,string text,int x,int y,int w,int h,bool primary){
            var b=new PolishedButton{Text=text,Primary=primary,Font=new Font("Segoe UI Semibold",10)};Put(parent,b,x,y,w,h);return b;
        }
    }
}
