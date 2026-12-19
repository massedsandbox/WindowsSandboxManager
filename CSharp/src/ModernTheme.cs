using System;
using System.Drawing;
using System.Drawing.Drawing2D;
using System.Diagnostics;
using System.IO;
using System.Windows.Forms;

namespace WindowsSandboxManager {
    internal static class ModernTheme {
        public static bool Winter{get;private set;}
        public static bool SnowAnimation{get;private set;}
        public static bool GlassEnabled{get;private set;}
        public static bool HoverAnimation{get;private set;}
        public static int GlassLevel{get;private set;}
        static Color Choose(int normal,int festive){return Color.FromArgb(unchecked((int)0xff000000)|(Winter?festive:normal));}
        public static Color Background{get{return Choose(0x0f1727,0x0b1925);}}
        public static Color Sidebar{get{return Choose(0x0c1320,0x0d2329);}}
        public static Color Panel{get{return Choose(0x182439,0x162d37);}}
        public static Color PanelHover{get{return Choose(0x22324d,0x20414b);}}
        public static Color Border{get{return Choose(0x2d3e59,0x365b62);}}
        public static Color Text{get{return Choose(0xebf3ff,0xf2faf8);}}
        public static Color Muted{get{return Choose(0x9fb4d1,0xa5c5c8);}}
        public static Color Accent{get{return Choose(0x2975ee,0x18775f);}}
        public static Color Cyan{get{return Choose(0x64d9f4,0xf4d88c);}}
        public static Color Disabled{get{return Choose(0x6d7f99,0x7e9699);}}
        public static Color ButtonDisabled{get{return Choose(0x172131,0x16292e);}}
        public static Color PrimaryDown{get{return Choose(0x1755b9,0x105b4d);}}
        public static Color PrimaryHover{get{return Choose(0x3c90f9,0x23846e);}}
        public static Color SecondaryDown{get{return Choose(0x283f65,0x25464e);}}
        public static Color TileActive{get{return Choose(0x20375b,0x214a47);}}
        public static Color TileIdle{get{return Choose(0x141e30,0x162e35);}}
        public static Color TileAccent(int index){
            switch(index){case 0:return Choose(0x2b8c9e,0x307a85);case 1:return Choose(0x3176c1,0x1d896b);case 2:return Choose(0x4c62e1,0x9b5155);default:return Choose(0xa87437,0x9b723b);}
        }
        public static void Load(string root){
            GlassEnabled=true;GlassLevel=1;HoverAnimation=true;
            try{
                string file=Path.Combine(root,"hover-animation.txt");
                if(File.Exists(file))HoverAnimation=File.ReadAllText(file).Trim()!="off";
            }catch(IOException){}catch(UnauthorizedAccessException){}
            try{
                string[] parts=File.ReadAllText(Path.Combine(root,"glass.txt")).Trim().Split(':');int n;
                if(parts.Length==2&&(parts[0]=="on"||parts[0]=="off")&&Int32.TryParse(parts[1],out n)&&n>=0&&n<=2){GlassEnabled=parts[0]=="on";GlassLevel=n;}
            }catch(IOException){}catch(UnauthorizedAccessException){}
            Winter=true;
            try{
                string path=Path.Combine(root,"theme.txt");
                if(File.Exists(path))Winter=!String.Equals(File.ReadAllText(path).Trim(),"dark",StringComparison.OrdinalIgnoreCase);
            }catch(IOException){}catch(UnauthorizedAccessException){}
            SnowAnimation=true;
            try{
                string path=Path.Combine(root,"snow-animation.txt");
                if(File.Exists(path))SnowAnimation=!String.Equals(File.ReadAllText(path).Trim(),"off",StringComparison.OrdinalIgnoreCase);
            }catch(IOException){}catch(UnauthorizedAccessException){}
        }
        public static bool Save(string root,bool winter){
            Winter=winter;
            try{Directory.CreateDirectory(root);File.WriteAllText(Path.Combine(root,"theme.txt"),winter?"winter":"dark");return true;}
            catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }
        public static bool SaveAnimation(string root,bool enabled){
            SnowAnimation=enabled;
            try{Directory.CreateDirectory(root);File.WriteAllText(Path.Combine(root,"snow-animation.txt"),enabled?"on":"off");return true;}
            catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }
        public static bool SaveGlass(string root,bool enabled,int level){
            GlassEnabled=enabled;GlassLevel=Math.Max(0,Math.Min(2,level));
            try{Directory.CreateDirectory(root);File.WriteAllText(Path.Combine(root,"glass.txt"),(enabled?"on:":"off:")+GlassLevel);return true;}
            catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }
        public static bool SaveHoverAnimation(string root,bool enabled){
            HoverAnimation=enabled;
            try{Directory.CreateDirectory(root);File.WriteAllText(Path.Combine(root,"hover-animation.txt"),enabled?"on":"off");return true;}
            catch(IOException){return false;}catch(UnauthorizedAccessException){return false;}
        }
        public static void SelfTest(){
            bool previous=Winter,previousAnimation=SnowAnimation,previousGlass=GlassEnabled,previousHover=HoverAnimation;int previousLevel=GlassLevel;
            string temp=Path.Combine(Path.GetTempPath(),"WSM-theme-test-"+Guid.NewGuid().ToString("N"));
            try{
                Load(temp);if(!HoverAnimation)throw new Exception("Hover default");
                if(!SaveHoverAnimation(temp,false))throw new Exception("Hover save");Load(temp);if(HoverAnimation)throw new Exception("Hover reload");
                if(!GlassEnabled||GlassLevel!=1)throw new Exception("Default glass preference");
                if(!SaveGlass(temp,false,2))throw new Exception("Glass preference write");
                Load(temp);if(GlassEnabled||GlassLevel!=2)throw new Exception("Glass preference roundtrip");
                if(!Winter||!SnowAnimation)throw new Exception("Default winter theme");
                Color festive=Background;Color festiveAccent=Accent;
                if(!Save(temp,false))throw new Exception("Theme preference write");
                Load(temp);if(Winter||festive==Background||festiveAccent==Accent||Text.A!=255||Sidebar.A!=255)throw new Exception("Dark palette and preference");
                if(!Save(temp,true))throw new Exception("Theme preference write");
                Load(temp);if(!Winter)throw new Exception("Winter preference");
                if(!SaveAnimation(temp,false))throw new Exception("Animation preference write");
                Load(temp);if(!Winter||SnowAnimation)throw new Exception("Animation preference off");
                if(!SaveAnimation(temp,true))throw new Exception("Animation preference write");
                Load(temp);if(!SnowAnimation)throw new Exception("Animation preference on");
            }finally{Winter=previous;SnowAnimation=previousAnimation;GlassEnabled=previousGlass;GlassLevel=previousLevel;HoverAnimation=previousHover;if(Directory.Exists(temp))Directory.Delete(temp,true);}
        }

        public static GraphicsPath Round(RectangleF r,float radius){
            float d=Math.Min(radius*2,Math.Min(r.Width,r.Height));var path=new GraphicsPath();
            if(d<=0){path.AddRectangle(r);return path;}
            path.AddArc(r.X,r.Y,d,d,180,90);path.AddArc(r.Right-d,r.Y,d,d,270,90);path.AddArc(r.Right-d,r.Bottom-d,d,d,0,90);path.AddArc(r.X,r.Bottom-d,d,d,90,90);path.CloseFigure();return path;
        }
        public static void Fill(Graphics g,RectangleF r,float radius,Color color,Color edge){
            using(var path=Round(r,radius)){
                using(var b=new SolidBrush(color))g.FillPath(b,path);
                if(edge!=Color.Transparent)using(var pen=new Pen(edge))g.DrawPath(pen,path);
            }
        }
        public static Color Blend(Color a,Color b,float t){
            t=Math.Max(0,Math.Min(1,t));
            return Color.FromArgb((int)(a.R+(b.R-a.R)*t),(int)(a.G+(b.G-a.G)*t),(int)(a.B+(b.B-a.B)*t));
        }
        public static void GlassFill(Graphics g,RectangleF r,float radius,Color fill,Color edge,bool surface=false){
            PaintGlass(g,r,radius,fill,edge,GlassEnabled,GlassLevel,surface);
        }
        public static void PaintGlass(Graphics g,RectangleF r,float radius,Color fill,Color edge,bool enabled,int level,bool surface){
            if(r.Width<4||r.Height<4)return;
            if(!enabled){Fill(g,r,radius,fill,edge);return;}
            Color rim=Blend(edge==Color.Transparent?fill:edge,Color.White,level==2?.28f:.13f);
            using(var path=Round(r,radius)){
                if(surface||level==0){using(var brush=new SolidBrush(fill))g.FillPath(brush,path);}
                else using(var brush=new LinearGradientBrush(r,Blend(fill,Color.White,level==2?.19f:.09f),Blend(fill,Color.Black,level==2?.17f:.08f),90f))g.FillPath(brush,path);
                using(var pen=new Pen(rim))g.DrawPath(pen,path);
            }
            if(level>0&&r.Width>2*radius+6){
                using(var pen=new Pen(Blend(fill,Color.White,level==2?.51f:.25f)))g.DrawLine(pen,r.Left+radius,r.Top+1,r.Right-radius,r.Top+1);
            }
            if(level==2&&r.Width>12&&r.Height>12){
                RectangleF inner=RectangleF.Inflate(r,-3,-3);
                using(var path=Round(inner,Math.Max(2,radius-2)))using(var pen=new Pen(Blend(fill,Cyan,.23f)))g.DrawPath(pen,path);
            }
        }
        // Simulated optical highlight on an opaque, readable control.
        // Real desktop material is provided separately by the native DWM backdrop.
        public static void GlassLens(Graphics g,RectangleF r,float radius,Point location,float alpha){
            if(!GlassEnabled||GlassLevel==0||alpha<=.005f||r.Width<5||r.Height<5)return;
            float x=Math.Max(r.Left,Math.Min(r.Right,location.X)),y=Math.Max(r.Top,Math.Min(r.Bottom,location.Y));
            float rx=Math.Max(35,Math.Min(180,r.Width*.75f)),ry=Math.Max(22,r.Height*.85f);
            var state=g.Save();
            try{
                using(var clip=Round(r,radius))g.SetClip(clip,CombineMode.Intersect);
                using(var ellipse=new GraphicsPath()){
                    ellipse.AddEllipse(x-rx,y-ry,rx*2,ry*2);
                    using(var lens=new PathGradientBrush(ellipse)){
                        lens.CenterPoint=new PointF(x,y);
                        lens.CenterColor=Color.FromArgb((int)(Math.Min(1,alpha)*(GlassLevel==2?98:49)),Color.White);
                        lens.SurroundColors=new[]{Color.FromArgb(0,Color.White)};
                        g.FillPath(lens,ellipse);
                    }
                }
            }finally{g.Restore(state);}
        }
        public static void Combo(ComboBox c){
            c.DrawMode=DrawMode.OwnerDrawFixed;c.ItemHeight=25;c.BackColor=Panel;c.ForeColor=Text;c.FlatStyle=FlatStyle.Flat;
            c.DrawItem+=(o,e)=>{
                if(e.Index<0)return;
                bool selected=(e.State&DrawItemState.Selected)!=0;
                using(var b=new SolidBrush(selected?PanelHover:Panel))e.Graphics.FillRectangle(b,e.Bounds);
                TextRenderer.DrawText(e.Graphics,Convert.ToString(c.Items[e.Index]),c.Font,e.Bounds,Text,
                    TextFormatFlags.Left|TextFormatFlags.VerticalCenter|TextFormatFlags.EndEllipsis|TextFormatFlags.NoPrefix);
                if((e.State&DrawItemState.Focus)!=0)e.DrawFocusRectangle();
            };
        }
    }
    // UI-thread animation time is bounded per tick. A slow WMI call cannot
    // consume the entire animation before WinForms has a chance to repaint.
    internal sealed class FrameMotion {
        readonly Stopwatch clock=new Stopwatch();
        double elapsed;
        public const double Duration=340;
        public void Begin(){elapsed=0;clock.Restart();}
        public void Finish(){elapsed=Duration;clock.Stop();}
        public static double AddFrame(double elapsed,double delta){
            return Math.Min(Duration,Math.Max(0,elapsed)+Math.Max(0,Math.Min(delta,40)));
        }
        public double Step(){
            // Use at least a small step if the platform timer fires early.
            elapsed=AddFrame(elapsed,Math.Max(8,clock.Elapsed.TotalMilliseconds));
            clock.Restart();double t=elapsed/Duration;
            if(t>=1)clock.Stop();
            return t;
        }
        public static double Ease(double t){return t*t*(3-2*t);}
        public static void SelfTest(){
            double value=AddFrame(0,1500);
            if(value!=40||Ease(0)!=0||Ease(1)!=1||Ease(.5)!=.5)throw new Exception("Animation frame cap");
            for(int i=0;i<20;i++)value=AddFrame(value,20);
            if(value!=Duration||AddFrame(320,200)!=Duration)throw new Exception("Animation completion");
        }
    }
    // A narrow, opaque sidebar surface: the active marker travels between
    // all four Windows cards and the LAB button, without moving other controls.
    internal sealed class TabRail:Control {
        readonly Timer timer=new Timer();
        readonly FrameMotion motion=new FrameMotion();
        static readonly float[] centers={36,115,194,273,332};
        float position,from,target;
        int chosen=-1;
        public TabRail(){
            SetStyle(ControlStyles.UserPaint|ControlStyles.AllPaintingInWmPaint|ControlStyles.OptimizedDoubleBuffer|ControlStyles.Opaque,true);
            BackColor=ModernTheme.Sidebar;TabStop=false;AccessibleRole=AccessibleRole.Graphic;
            timer.Interval=16;timer.Tick+=(o,e)=>{
                double t=motion.Step();position=from+(target-from)*(float)FrameMotion.Ease(t);
                if(t>=1)Snap();else Invalidate();
            };
        }
        public void SelectTab(int index,bool animate){
            index=Math.Max(0,Math.Min(centers.Length-1,index));
            if(chosen==index){if(!animate)Snap();return;}
            bool first=chosen<0;chosen=index;target=centers[index];
            if(first||!animate||!Visible){Snap();return;}
            from=position;motion.Begin();timer.Start();Invalidate();
        }
        public void Snap(){if(timer==null||IsDisposed||Disposing)return;timer.Stop();motion.Finish();position=target;Invalidate();}
        protected override void OnVisibleChanged(EventArgs e){base.OnVisibleChanged(e);if(!Visible)Snap();}
        protected override void Dispose(bool disposing){if(disposing){timer.Stop();timer.Dispose();}base.Dispose(disposing);}
        protected override void OnPaint(PaintEventArgs e){
            var g=e.Graphics;g.Clear(BackColor);g.SmoothingMode=SmoothingMode.AntiAlias;
            if(chosen<0||Width<3||Height<3)return;
            float scale=Height/349f,markerHeight=Math.Max(10,30*scale),x=1,y=position*scale-markerHeight/2;
            ModernTheme.Fill(g,new RectangleF(x,y,Math.Max(2,Width-2),markerHeight),4,ModernTheme.Cyan,Color.Transparent);
        }
    }
    internal sealed class AnimatedTitle:Label {
        readonly Timer timer=new Timer();
        readonly FrameMotion motion=new FrameMotion();
        double progress=1;
        bool animate=true;
        public AnimatedTitle(){
            SetStyle(ControlStyles.UserPaint|ControlStyles.AllPaintingInWmPaint|ControlStyles.OptimizedDoubleBuffer|ControlStyles.Opaque,true);
            timer.Interval=16;timer.Tick+=(o,e)=>{
                progress=motion.Step();if(progress>=1)Snap();else Invalidate();
            };
        }
        public void SetTitle(string title,bool enabled){
            animate=enabled;
            if(Text==title){if(!animate)Snap();return;}
            bool hadTitle=!String.IsNullOrEmpty(Text);Text=title;
            if(!hadTitle||!animate||!Visible){Snap();return;}
            progress=0;motion.Begin();timer.Start();Invalidate();
        }
        public void Snap(){if(timer==null||IsDisposed||Disposing)return;timer.Stop();motion.Finish();progress=1;Invalidate();}
        protected override void OnVisibleChanged(EventArgs e){base.OnVisibleChanged(e);if(!Visible)Snap();}
        protected override void Dispose(bool disposing){if(disposing){timer.Stop();timer.Dispose();}base.Dispose(disposing);}
        protected override void OnPaint(PaintEventArgs e){
            var g=e.Graphics;g.Clear(BackColor);
            float t=(float)FrameMotion.Ease(progress);
            int offset=(int)Math.Round((1-t)*18);
            Color a=ModernTheme.Muted,b=ForeColor;
            Color color=Color.FromArgb((int)(a.R+(b.R-a.R)*t),(int)(a.G+(b.G-a.G)*t),(int)(a.B+(b.B-a.B)*t));
            TextRenderer.DrawText(g,Text,Font,new Rectangle(offset,0,Math.Max(0,Width-offset),Height),color,
                TextFormatFlags.Left|TextFormatFlags.VerticalCenter|TextFormatFlags.EndEllipsis|TextFormatFlags.NoPrefix|TextFormatFlags.SingleLine);
        }
    }
    // Finite, local hover animation, even if the UI timer was delayed.
    internal sealed class HoverEffect:IDisposable{
        readonly Control owner;readonly Timer timer=new Timer();readonly Stopwatch clock=new Stopwatch();
        float value,from,target;double elapsed;bool disposed;
        Point location;
        public HoverEffect(Control control){
            owner=control;timer.Interval=16;timer.Tick+=(o,e)=>Tick();
        }
        public float Value{get{return ModernTheme.HoverAnimation?value:target;}}
        public Point Location{get{return location;}}
        public void Move(Point p){
            if(disposed)return;
            if(Math.Abs(p.X-location.X)+Math.Abs(p.Y-location.Y)<2)return;
            location=p;
            if(ModernTheme.GlassEnabled&&ModernTheme.GlassLevel>0&&Value>.005f)owner.Invalidate();
        }
        public void Set(bool inside){
            if(disposed||owner.IsDisposed||owner.Disposing)return;
            float next=inside&&owner.Enabled&&owner.Visible?1:0;
            if(!ModernTheme.HoverAnimation||!owner.Visible||!owner.Enabled){target=next;Snap();return;}
            if(target==next)return;
            from=value;target=next;elapsed=0;clock.Restart();timer.Start();owner.Invalidate();
        }
        void Snap(){timer.Stop();clock.Stop();value=target;owner.Invalidate();}
        void Tick(){
            if(disposed||owner.IsDisposed||owner.Disposing)return;
            if(!ModernTheme.HoverAnimation||!owner.Visible||!owner.Enabled){if(!owner.Visible||!owner.Enabled)target=0;Snap();return;}
            elapsed=Math.Min(210,FrameMotion.AddFrame(elapsed,Math.Max(8,clock.Elapsed.TotalMilliseconds)));clock.Restart();
            float t=(float)FrameMotion.Ease(elapsed/210);
            value=from+(target-from)*t;
            if(elapsed>=210)Snap();else owner.Invalidate();
        }
        public void Dispose(){if(disposed)return;disposed=true;timer.Stop();timer.Dispose();clock.Stop();}
    }
    // Standard Button semantics/accessibility, custom paint only.
    internal class PolishedButton:Button {
        public bool Primary,Danger;
        bool down;
        readonly HoverEffect hover;
        public PolishedButton(){
            SetStyle(ControlStyles.UserPaint|ControlStyles.AllPaintingInWmPaint|ControlStyles.OptimizedDoubleBuffer|ControlStyles.Opaque,true);
            FlatStyle=FlatStyle.Flat;FlatAppearance.BorderSize=0;BackColor=ModernTheme.Background;ForeColor=ModernTheme.Text;Cursor=Cursors.Hand;
            hover=new HoverEffect(this);
        }
        protected override void OnMouseEnter(EventArgs e){base.OnMouseEnter(e);if(hover!=null){hover.Move(PointToClient(System.Windows.Forms.Cursor.Position));hover.Set(true);}}
        protected override void OnMouseMove(MouseEventArgs e){base.OnMouseMove(e);if(hover!=null)hover.Move(e.Location);}
        protected override void OnMouseLeave(EventArgs e){base.OnMouseLeave(e);down=false;if(hover!=null)hover.Set(false);Invalidate();}
        protected override void OnMouseDown(MouseEventArgs e){base.OnMouseDown(e);down=e.Button==MouseButtons.Left;Invalidate();}
        protected override void OnMouseUp(MouseEventArgs e){base.OnMouseUp(e);down=false;Invalidate();}
        protected override void OnMouseCaptureChanged(EventArgs e){base.OnMouseCaptureChanged(e);if(!Capture){down=false;Invalidate();}}
        protected override void OnEnabledChanged(EventArgs e){base.OnEnabledChanged(e);down=false;if(hover!=null&&!Enabled)hover.Set(false);Invalidate();}
        protected override void OnVisibleChanged(EventArgs e){base.OnVisibleChanged(e);if(hover!=null&&!Visible)hover.Set(false);}
        protected override void Dispose(bool disposing){if(disposing&&hover!=null)hover.Dispose();base.Dispose(disposing);}
        protected override void OnPaint(PaintEventArgs e){
            e.Graphics.Clear(BackColor);e.Graphics.SmoothingMode=SmoothingMode.AntiAlias;
            if(Width<7||Height<7)return;
            var r=new RectangleF(1,1,Width-3,Height-3);
            float h=Enabled&&hover!=null?hover.Value:0;
            Color normal=Danger?Color.FromArgb(158,43,53):Primary?ModernTheme.Accent:ModernTheme.Panel;
            Color bright=Danger?Color.FromArgb(190,53,65):Primary?ModernTheme.PrimaryHover:ModernTheme.PanelHover;
            Color pressed=Danger?Color.FromArgb(139,38,46):Primary?ModernTheme.PrimaryDown:ModernTheme.SecondaryDown;
            Color fill=!Enabled?ModernTheme.ButtonDisabled:down?pressed:ModernTheme.Blend(normal,bright,h);
            Color border=Primary&&Enabled&&h<.01f?Color.Transparent:ModernTheme.Blend(ModernTheme.Border,ModernTheme.Cyan,h*.74f);
            ModernTheme.GlassFill(e.Graphics,r,10,fill,border);
            if(hover!=null)ModernTheme.GlassLens(e.Graphics,r,10,hover.Location,h);
            var textBounds=new Rectangle(8,0,Math.Max(0,Width-16),Height);
            TextRenderer.DrawText(e.Graphics,Text,Font,textBounds,Enabled?ModernTheme.Text:ModernTheme.Disabled,
                TextFormatFlags.HorizontalCenter|TextFormatFlags.VerticalCenter|TextFormatFlags.EndEllipsis|TextFormatFlags.NoPrefix);
            if(Focused&&Enabled)using(var path=ModernTheme.Round(new RectangleF(3,3,Width-7,Height-7),8))
                using(var pen=new Pen(ModernTheme.Cyan,1.5f))e.Graphics.DrawPath(pen,path);
        }
    }
    internal sealed class SystemTile:Button {
        public string Subtitle="",Glyph="";
        public Color TileColor=ModernTheme.Accent;
        bool active,animateSelection=true;
        readonly HoverEffect hover;
        float selection,selectionFrom;
        readonly FrameMotion selectionMotion=new FrameMotion();
        readonly Timer selectionTimer=new Timer();
        public bool AnimateSelection{
            get{return animateSelection;}
            set{animateSelection=value;if(!value)SnapSelection();}
        }
        public bool Active{
            get{return active;}
            set{
                if(active==value)return;
                active=value;
                if(animateSelection&&Visible){selectionFrom=selection;selectionMotion.Begin();selectionTimer.Start();}
                else{SnapSelection();}
                Invalidate();
            }
        }
        static Color Mix(Color a,Color b,float t){
            return Color.FromArgb((int)(a.R+(b.R-a.R)*t),(int)(a.G+(b.G-a.G)*t),(int)(a.B+(b.B-a.B)*t));
        }
        public SystemTile(){
            SetStyle(ControlStyles.UserPaint|ControlStyles.AllPaintingInWmPaint|ControlStyles.OptimizedDoubleBuffer|ControlStyles.Opaque,true);
            FlatStyle=FlatStyle.Flat;FlatAppearance.BorderSize=0;BackColor=ModernTheme.Sidebar;Cursor=Cursors.Hand;
            Font=new Font("Segoe UI Semibold",9,FontStyle.Regular);ForeColor=ModernTheme.Text;
            hover=new HoverEffect(this);
            selectionTimer.Interval=16;selectionTimer.Tick+=(o,e)=>{
                float t=(float)selectionMotion.Step();float eased=(float)FrameMotion.Ease(t);
                selection=selectionFrom+((active?1f:0f)-selectionFrom)*eased;
                if(t>=1)SnapSelection();else Invalidate();
            };
        }
        public void SnapSelection(){if(selectionTimer==null||IsDisposed||Disposing)return;selectionTimer.Stop();selectionMotion.Finish();selection=active?1f:0f;Invalidate();}
        protected override void OnVisibleChanged(EventArgs e){base.OnVisibleChanged(e);if(!Visible){SnapSelection();if(hover!=null)hover.Set(false);}}
        protected override void Dispose(bool disposing){if(disposing){selectionTimer.Stop();selectionTimer.Dispose();if(hover!=null)hover.Dispose();}base.Dispose(disposing);}
        protected override void OnMouseEnter(EventArgs e){base.OnMouseEnter(e);if(hover!=null){hover.Move(PointToClient(System.Windows.Forms.Cursor.Position));hover.Set(true);}}
        protected override void OnMouseMove(MouseEventArgs e){base.OnMouseMove(e);if(hover!=null)hover.Move(e.Location);}
        protected override void OnMouseLeave(EventArgs e){base.OnMouseLeave(e);if(hover!=null)hover.Set(false);}
        protected override void OnEnabledChanged(EventArgs e){base.OnEnabledChanged(e);if(hover!=null&&!Enabled)hover.Set(false);Invalidate();}
        protected override void OnPaint(PaintEventArgs e){
            var g=e.Graphics;g.Clear(BackColor);g.SmoothingMode=SmoothingMode.AntiAlias;
            if(Width<7||Height<7)return;
            var rect=new RectangleF(1,1,Width-3,Height-3);
            float h=Enabled&&hover!=null?hover.Value:0;
            Color fill=Mix(Mix(ModernTheme.TileIdle,ModernTheme.PanelHover,h),ModernTheme.TileActive,selection);
            ModernTheme.GlassFill(g,rect,12,fill,Mix(ModernTheme.Border,ModernTheme.Winter?ModernTheme.Cyan:ModernTheme.Accent,Math.Max(selection,h*.65f)));
            if(hover!=null)ModernTheme.GlassLens(g,rect,12,hover.Location,h);
            float scale=Math.Min(1.55f,Math.Max(.72f,Math.Min(Height/72f,Width/222f)));
            int marker=Math.Max(2,(int)Math.Round(3*scale)),margin=(int)Math.Round(14*scale),glyph=(int)Math.Round(42*scale);
            int glyphY=(Height-glyph)/2,tx=margin+glyph+(int)Math.Round(9*scale),tw=Math.Max(1,Width-tx-(int)Math.Round(9*scale));
            int row=Math.Max(16,(int)Math.Round(25*scale)),top=(Height-2*row)/2;
            if(selection>.01f){float markerHeight=glyph*selection;ModernTheme.Fill(g,new RectangleF(4,glyphY+(glyph-markerHeight)/2,marker,markerHeight),2,ModernTheme.Cyan,Color.Transparent);}
            ModernTheme.GlassFill(g,new RectangleF(margin,glyphY,glyph,glyph),10*scale,Enabled?TileColor:ModernTheme.Border,Color.Transparent);
            using(var glyphFont=new Font("Segoe UI Semibold",13*scale))TextRenderer.DrawText(g,Glyph,glyphFont,new Rectangle(margin,glyphY,glyph,glyph),Color.White,
                TextFormatFlags.HorizontalCenter|TextFormatFlags.VerticalCenter|TextFormatFlags.NoPrefix);
            TextRenderer.DrawText(g,Text,Font,new Rectangle(tx,top,tw,row),Enabled?ModernTheme.Text:ModernTheme.Disabled,
                TextFormatFlags.Left|TextFormatFlags.VerticalCenter|TextFormatFlags.EndEllipsis|TextFormatFlags.NoPrefix);
            using(var smaller=new Font("Segoe UI",Math.Max(7,9*scale)))TextRenderer.DrawText(g,Subtitle,smaller,new Rectangle(tx,top+row,tw,row),ModernTheme.Muted,
                TextFormatFlags.Left|TextFormatFlags.VerticalCenter|TextFormatFlags.EndEllipsis|TextFormatFlags.NoPrefix);
            if(Focused&&Enabled)using(var path=ModernTheme.Round(new RectangleF(4,4,Width-9,Height-9),9))
                using(var pen=new Pen(ModernTheme.Cyan))g.DrawPath(pen,path);
        }
    }
    internal sealed class SwitchCheckBox:CheckBox {
        public SwitchCheckBox(){
            SetStyle(ControlStyles.UserPaint|ControlStyles.AllPaintingInWmPaint|ControlStyles.OptimizedDoubleBuffer|ControlStyles.Opaque,true);
            AutoSize=false;BackColor=ModernTheme.Panel;ForeColor=ModernTheme.Text;Cursor=Cursors.Hand;
        }
        protected override void OnCheckedChanged(EventArgs e){base.OnCheckedChanged(e);Invalidate();}
        protected override void OnEnabledChanged(EventArgs e){base.OnEnabledChanged(e);Invalidate();}
        protected override void OnPaint(PaintEventArgs e){
            var g=e.Graphics;g.Clear(BackColor);g.SmoothingMode=SmoothingMode.AntiAlias;
            float top=(Height-19)/2f;
            ModernTheme.GlassFill(g,new RectangleF(1,top,36,19),10,Checked&&Enabled?ModernTheme.Accent:ModernTheme.Border,Color.Transparent);
            using(var b=new SolidBrush(Enabled?Color.White:ModernTheme.Disabled))g.FillEllipse(b,Checked?21:4,top+3,13,13);
            TextRenderer.DrawText(g,Text,Font,new Rectangle(44,0,Math.Max(0,Width-44),Height),Enabled?ModernTheme.Text:ModernTheme.Disabled,
                TextFormatFlags.Left|TextFormatFlags.VerticalCenter|TextFormatFlags.EndEllipsis|TextFormatFlags.NoPrefix);
            if(Focused&&Enabled)ControlPaint.DrawFocusRectangle(g,new Rectangle(42,2,Math.Max(0,Width-45),Height-4),ModernTheme.Text,ModernTheme.Panel);
        }
    }
    // Snow stays in the opaque winter scene. No transparent overlays over other controls.
    internal sealed class WinterDecoration:Control {
        struct Flake {public float X,Y,Radius,Speed,Drift;public int Tone;}
        readonly Flake[] flakes=new Flake[32];
        readonly Random random=new Random();
        readonly Timer animationTimer=new Timer();
        readonly Stopwatch clock=new Stopwatch();
        Bitmap scene;
        public WinterDecoration(){
            SetStyle(ControlStyles.UserPaint|ControlStyles.AllPaintingInWmPaint|ControlStyles.OptimizedDoubleBuffer|ControlStyles.Opaque,true);
            BackColor=ModernTheme.Sidebar;TabStop=false;AccessibleRole=AccessibleRole.Graphic;
            for(int i=0;i<flakes.Length;i++)flakes[i]=NewFlake(true);
            animationTimer.Interval=33;animationTimer.Tick+=(o,e)=>AdvanceSnow();
        }
        Flake NewFlake(bool anywhere){
            int tone=random.Next(3);
            return new Flake{X=(float)(random.NextDouble()*222),Y=anywhere?(float)(random.NextDouble()*156):-3f,
                Radius=1.5f+tone*.75f,Speed=28f+(float)random.NextDouble()*32f,Drift=(float)(random.NextDouble()*10-5),Tone=tone};
        }
        public void SetAnimating(bool enabled){
            if(IsDisposed||Disposing)return;
            enabled=enabled&&ModernTheme.Winter&&Visible;
            if(animationTimer.Enabled==enabled)return;
            if(enabled){clock.Restart();animationTimer.Start();}
            else{animationTimer.Stop();clock.Stop();}
            Invalidate();
        }
        void AdvanceSnow(){
            float dt=(float)Math.Max(.016,Math.Min(.075,clock.Elapsed.TotalSeconds));clock.Restart();
            for(int i=0;i<flakes.Length;i++){
                Flake flake=flakes[i];flake.Y+=flake.Speed*dt;flake.X+=flake.Drift*dt;
                if(flake.Y>160)flake=NewFlake(false);
                else if(flake.X<-4)flake.X=224;else if(flake.X>226)flake.X=-2;
                flakes[i]=flake;
            }
            Invalidate(); // Only this small panel repaints, not the whole window.
        }
        void ClearScene(){if(scene!=null){scene.Dispose();scene=null;}}
        protected override void OnVisibleChanged(EventArgs e){base.OnVisibleChanged(e);if(animationTimer!=null&&!Visible)SetAnimating(false);}
        protected override void OnSizeChanged(EventArgs e){ClearScene();base.OnSizeChanged(e);Invalidate();}
        protected override void OnBackColorChanged(EventArgs e){ClearScene();base.OnBackColorChanged(e);Invalidate();}
        protected override void Dispose(bool disposing){
            if(disposing){animationTimer.Stop();animationTimer.Dispose();clock.Stop();ClearScene();}
            base.Dispose(disposing);
        }
        static void Snowflake(Graphics g,float x,float y,float radius,Color color){
            using(var pen=new Pen(color,1f)){
                for(int i=0;i<6;i++){
                    double angle=Math.PI*i/3;
                    float dx=(float)Math.Cos(angle),dy=(float)Math.Sin(angle);
                    g.DrawLine(pen,x,y,x+dx*radius,y+dy*radius);
                    float bx=x+dx*radius*.65f,by=y+dy*radius*.65f;
                    g.DrawLine(pen,bx,by,bx-dx*radius*.23f-dy*radius*.22f,by-dy*radius*.23f+dx*radius*.22f);
                    g.DrawLine(pen,bx,by,bx-dx*radius*.23f+dy*radius*.22f,by-dy*radius*.23f-dx*radius*.22f);
                }
            }
        }
        static void Pine(Graphics g,float x,float y,float w,float h,bool lights){
            using(var trunk=new SolidBrush(Color.FromArgb(102,79,64)))g.FillRectangle(trunk,x-w*.065f,y+h*.77f,w*.13f,h*.23f);
            for(int i=2;i>=0;i--){
                float top=y+i*h*.20f,hw=w*(.28f+i*.11f),bottom=top+h*.43f;
                using(var b=new SolidBrush(Color.FromArgb(20+i*6,90+i*6,77+i*6)))
                    g.FillPolygon(b,new[]{new PointF(x,top),new PointF(x-hw,bottom),new PointF(x+hw,bottom)});
                using(var b=new SolidBrush(Color.FromArgb(76,208,220,224)))
                    g.FillPolygon(b,new[]{new PointF(x,top),new PointF(x-hw*.53f,top+h*.23f),new PointF(x+hw*.53f,top+h*.23f)});
            }
            if(!lights)return;
            using(var gold=new SolidBrush(Color.FromArgb(255,224,145))){
                g.FillEllipse(gold,x-3,y-4,6,6);
                g.FillEllipse(gold,x-w*.12f,y+h*.37f,4,4);
                g.FillEllipse(gold,x+w*.18f,y+h*.54f,4,4);
                g.FillEllipse(gold,x-w*.26f,y+h*.69f,4,4);
                g.FillEllipse(gold,x+w*.29f,y+h*.78f,4,4);
            }
            using(var red=new SolidBrush(Color.FromArgb(224,115,117))){
                g.FillEllipse(red,x+w*.06f,y+h*.28f,4,4);
                g.FillEllipse(red,x-w*.06f,y+h*.52f,4,4);
                g.FillEllipse(red,x+w*.09f,y+h*.70f,4,4);
            }
        }
        void DrawScene(Graphics g){
            g.Clear(BackColor);
            var saved=g.Save();
            try{
                g.ScaleTransform(Width/222f,Height/156f);g.SmoothingMode=SmoothingMode.AntiAlias;
                var rect=new RectangleF(1,1,220,154);
                using(var clip=ModernTheme.Round(rect,12)){
                    g.SetClip(clip,CombineMode.Intersect);
                    using(var sky=new LinearGradientBrush(rect,Color.FromArgb(12,37,48),Color.FromArgb(28,66,76),90f))g.FillRectangle(sky,rect);
                    using(var moon=new SolidBrush(Color.FromArgb(239,235,206)))g.FillEllipse(moon,169,13,24,24);
                    // A few static distant snow points remain when animation is off.
                    for(int i=0;i<18;i++){
                        float x=5+(i*53+17)%211,y=5+(i*31+11)%119;float size=i%6==0?2.4f:1.3f;
                        using(var snow=new SolidBrush(Color.FromArgb(i%3==0?195:95,219,244,250)))g.FillEllipse(snow,x,y,size,size);
                    }
                    Snowflake(g,35,22,7,Color.FromArgb(155,208,238,250));
                    Snowflake(g,126,16,5,Color.FromArgb(145,208,238,250));
                    Snowflake(g,204,56,7,Color.FromArgb(155,208,238,250));
                    using(var ground=new SolidBrush(Color.FromArgb(111,158,172)))g.FillEllipse(ground,-47,117,315,90);
                    Pine(g,41,69,53,67,false);Pine(g,180,73,53,64,false);
                    using(var ground=new SolidBrush(Color.FromArgb(202,223,229)))g.FillEllipse(ground,-22,133,266,62);
                    Pine(g,110,39,100,105,true);
                    using(var box=new SolidBrush(Color.FromArgb(156,74,79)))g.FillRectangle(box,137,137,23,14);
                    using(var ribbon=new SolidBrush(Color.FromArgb(247,215,145))){g.FillRectangle(ribbon,146,137,4,14);g.FillRectangle(ribbon,137,142,23,3);}
                    using(var box=new SolidBrush(Color.FromArgb(38,122,120)))g.FillRectangle(box,65,142,18,12);
                    using(var ribbon=new SolidBrush(Color.FromArgb(248,223,157)))g.FillRectangle(ribbon,72,142,3,12);
                }
                using(var outline=ModernTheme.Round(rect,12))
                    using(var pen=new Pen(ModernTheme.Border))g.DrawPath(pen,outline);
            }finally{g.Restore(saved);}
        }
        protected override void OnPaint(PaintEventArgs e){
            var g=e.Graphics;g.Clear(BackColor);
            if(!ModernTheme.Winter||Width<4||Height<4)return;
            if(scene==null){
                scene=new Bitmap(Width,Height);
                using(var graphics=Graphics.FromImage(scene))DrawScene(graphics);
            }
            g.DrawImageUnscaled(scene,0,0);
            if(!animationTimer.Enabled)return;
            var saved=g.Save();
            try{
                g.ScaleTransform(Width/222f,Height/156f);g.SmoothingMode=SmoothingMode.AntiAlias;
                using(var clip=ModernTheme.Round(new RectangleF(1,1,220,154),12)){
                    g.SetClip(clip,CombineMode.Intersect);
                    using(var dim=new SolidBrush(Color.FromArgb(125,226,244,252)))
                    using(var mid=new SolidBrush(Color.FromArgb(195,236,250,255)))
                    using(var bright=new SolidBrush(Color.FromArgb(237,255,255,255))){
                        foreach(Flake f in flakes){
                            Brush brush=f.Tone==0?dim:f.Tone==1?mid:bright;
                            g.FillEllipse(brush,f.X-f.Radius,f.Y-f.Radius,2*f.Radius,2*f.Radius);
                        }
                    }
                }
            }finally{g.Restore(saved);}
        }
    }
    internal sealed class DownloadTrack:Control {
        double value;
        public DownloadTrack(){
            SetStyle(ControlStyles.UserPaint|ControlStyles.AllPaintingInWmPaint|ControlStyles.OptimizedDoubleBuffer|ControlStyles.Opaque,true);
            BackColor=ModernTheme.Panel;AccessibleRole=AccessibleRole.ProgressBar;TabStop=false;
        }
        public double Value{
            get{return value;}
            set{this.value=Math.Max(0,Math.Min(100,value));AccessibleName="Download "+this.value.ToString("0")+"%";Invalidate();}
        }
        protected override void OnPaint(PaintEventArgs e){
            if(Width<4||Height<4)return;
            e.Graphics.Clear(BackColor);e.Graphics.SmoothingMode=SmoothingMode.AntiAlias;
            var rect=new RectangleF(1,1,Width-3,Height-3);
            ModernTheme.Fill(e.Graphics,rect,5,ModernTheme.Border,Color.Transparent);
            float w=(float)(rect.Width*value/100.0);
            if(w>1)ModernTheme.Fill(e.Graphics,new RectangleF(rect.X,rect.Y,w,rect.Height),5,ModernTheme.Cyan,Color.Transparent);
        }
    }
}
