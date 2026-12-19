using System;
using System.Drawing;
using System.Runtime.InteropServices;

namespace WindowsSandboxManager {
    // Keep the WinForms client opaque. DWM's extended glass frame can
    // composite GDI child HWNDs with zero alpha, producing gray labels/edits.
    // Only the ordinary non-client caption and border are styled.
    internal static class GlassBackdrop {
        const int BackdropType=38,DarkMode=20,BorderColor=34,CaptionColor=35,TextColor=36;
        const int NoBackdrop=1,DefaultColor=-1;
        [StructLayout(LayoutKind.Sequential)] struct Margins{public int Left,Right,Top,Bottom;}
        [DllImport("dwmapi.dll")] static extern int DwmSetWindowAttribute(IntPtr window,int attribute,ref int value,int size);
        [DllImport("dwmapi.dll")] static extern int DwmExtendFrameIntoClientArea(IntPtr window,ref Margins margins);
        static void Attribute(IntPtr handle,int attribute,int value){
            DwmSetWindowAttribute(handle,attribute,ref value,4);
        }
        static int ColorRef(Color color){return color.R|(color.G<<8)|(color.B<<16);}
        public static void ApplyOpaqueChrome(IntPtr handle,bool highContrast){
            if(handle==IntPtr.Zero)return;
            try{
                // Always undo frame extension, regardless of the glass level.
                var margins=new Margins();
                DwmExtendFrameIntoClientArea(handle,ref margins);
                Attribute(handle,BackdropType,NoBackdrop);
                Attribute(handle,DarkMode,highContrast?0:1);
                Attribute(handle,CaptionColor,highContrast?DefaultColor:ColorRef(ModernTheme.Sidebar));
                Attribute(handle,TextColor,highContrast?DefaultColor:ColorRef(ModernTheme.Text));
                Attribute(handle,BorderColor,highContrast?DefaultColor:ColorRef(ModernTheme.Border));
                // Older versions of Windows simply reject unsupported attributes.
            }catch(DllNotFoundException){}catch(EntryPointNotFoundException){}
        }
        public static void SelfTest(){
            if(ColorRef(Color.FromArgb(12,34,56))!=0x38220c||NoBackdrop!=1)throw new Exception("Opaque chrome color");
        }
    }
}
