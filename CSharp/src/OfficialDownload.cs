using System;
using System.IO;
using System.Net;
using System.Threading;
using System.Security.Cryptography;
using System.Linq;
using System.Diagnostics;

namespace WindowsSandboxManager {
    internal static class OfficialDownload {
        // Current public Evaluation Center link; historical LTSC 2019 Microsoft CDN path.
        const string Win11="https://go.microsoft.com/fwlink/?LinkId=2382600&clcid=0x409&country=us&culture=en-us";
        // Historical Microsoft-hosted Enterprise Evaluation, build 22000.194.
        // URL reference: Lability legacy media catalog. Reachability is not verified.
        const string Win11Legacy="https://software-download.microsoft.com/download/sg/22000.194.210913-1444.co_release_svc_refresh_CLIENTENTERPRISEEVAL_OEMRET_x64FRE_en-us.iso";
        // Third-party archival catalog reference (not a current Microsoft hash publication).
        const string Win11LegacyReferenceSha256="e8b1d2a1a85a09b4bf6154084a8be8e3c814894a15a7bcf3e8e63fcfa9a528cb";
        const long Win11LegacyBytes=5004828672L;
        const string Win10="https://software-download.microsoft.com/download/sg/17763.107.101029-1455.rs5_release_svc_refresh_CLIENT_LTSC_EVAL_x64FRE_en-us.iso";
        // Historical ISO file reference, not a Microsoft-published current hash.
        const string Win10ReferenceSha256="668fe1af70c2f7416328aee3a0bb066b12dc6bbd2576f40f812b95741e18bc3a";
        const long Win10Bytes=4056193024L;
        const long MaxBytes=15L*NativeTools.GB;
        public const string EvalPage="https://www.microsoft.com/en-us/evalcenter/download-windows-11-enterprise";
        public static bool Allowed(Uri url){
            return url!=null&&url.IsAbsoluteUri&&url.Scheme==Uri.UriSchemeHttps&&url.IsDefaultPort&&String.IsNullOrEmpty(url.UserInfo)&&
             (url.IdnHost.Equals("microsoft.com",StringComparison.OrdinalIgnoreCase)||url.IdnHost.EndsWith(".microsoft.com",StringComparison.OrdinalIgnoreCase));
        }
        internal static Uri Source(string mode){
            if(mode=="win10")return new Uri(Win10);
            if(mode=="win11-21h2")return new Uri(Win11Legacy);
            if(mode=="win11")return new Uri(Win11);
            throw new ArgumentException("Unsupported download mode");
        }
        internal static long ExpectedSize(string mode){return mode=="win10"?Win10Bytes:mode=="win11-21h2"?Win11LegacyBytes:0;}
        internal static string ExpectedHash(string mode){return mode=="win10"?Win10ReferenceSha256:mode=="win11-21h2"?Win11LegacyReferenceSha256:null;}
        static HttpWebResponse Response(string mode,CancellationToken token){
            Uri uri=Source(mode);
            for(int hop=0;hop<8;hop++){
                token.ThrowIfCancellationRequested();
                if(!Allowed(uri))throw new IOException(L.T("Загрузка остановлена: перенаправление не на HTTPS-сервер Microsoft."));
                var request=(HttpWebRequest)WebRequest.Create(uri);
                request.AllowAutoRedirect=false;request.Method="GET";request.Timeout=60000;request.ReadWriteTimeout=60000;
                request.UserAgent="WindowsSandboxManager/2.7 (Windows; ISO download)";request.AutomaticDecompression=DecompressionMethods.None;
                HttpWebResponse response;
                using(token.Register(()=>request.Abort())){
                    try{response=(HttpWebResponse)request.GetResponse();}
                    catch(WebException){token.ThrowIfCancellationRequested();throw;}
                }
                int code=(int)response.StatusCode;
                if(code>=300&&code<400){
                    string location=response.Headers["Location"];response.Close();
                    if(String.IsNullOrWhiteSpace(location))throw new IOException(L.T("Сервер вернул пустое перенаправление."));
                    uri=new Uri(uri,location);continue;
                }
                if(code!=200){response.Close();throw new IOException(L.T("Microsoft вернул HTTP ")+code);}
                return response;
            }
            throw new IOException(L.T("Слишком много перенаправлений Microsoft."));
        }
        public static string Get(string mode,string parent,Action<string> report,CancellationToken token,Action<double> percent=null){
            string dir=NativeTools.NewFolder(parent),part=Path.Combine(dir,"image.iso.part"),iso=Path.Combine(dir,"image.iso");
            try{
                report(L.T("Подключение к официальному серверу Microsoft…"));
                // TLS 1.2 is supported on Windows 10/11 and older .NET Framework defaults.
                ServicePointManager.SecurityProtocol|=SecurityProtocolType.Tls12;
                using(var response=Response(mode,token))
                using(token.Register(()=>{try{response.Close();}catch{}})){
                    long size=response.ContentLength;
                    string content=(response.ContentType??"").ToLowerInvariant();
                    if(size<2L*NativeTools.GB||size>MaxBytes||content.Contains("text/")||content.Contains("html")||content.Contains("json"))
                        throw new IOException(L.T("Сервер не вернул допустимый ISO с известным размером. Возможно, ссылка устарела или требуется регистрация."));
                    if(ExpectedSize(mode)>0&&size!=ExpectedSize(mode))throw new IOException(L.T("Размер архивного ISO не соответствует ожидаемому."));
                    NativeTools.CheckFree(dir,Deployment.Required(mode,0)+size);
                    using(var input=response.GetResponseStream())
                    using(var output=new FileStream(part,FileMode.CreateNew,FileAccess.Write,FileShare.None,1024*1024))
                    using(var sha=SHA256.Create()){
                        byte[] buffer=new byte[1024*1024];long received=0;var meter=new DownloadMeter(size);
                        while(true){
                            token.ThrowIfCancellationRequested();
                            int n=input.Read(buffer,0,buffer.Length);
                            if(n==0)break;
                            received+=n;if(received>size||received>MaxBytes)throw new IOException(L.T("Размер загружаемого ISO превысил ожидаемый."));
                            output.Write(buffer,0,n);sha.TransformBlock(buffer,0,n,buffer,0);
                            meter.Report("ISO",received,report,false,percent);
                        }
                        if(received!=size)throw new IOException(L.T("Загрузка ISO прервалась."));
                        meter.Report("ISO",received,report,true,percent);
                        sha.TransformFinalBlock(new byte[0],0,0);
                        string digest=BitConverter.ToString(sha.Hash).Replace("-","").ToLowerInvariant();
                        if(ExpectedHash(mode)!=null&&!digest.Equals(ExpectedHash(mode),StringComparison.OrdinalIgnoreCase))throw new IOException(L.T("SHA-256 архивного ISO не совпал. Развёртывание отменено."));
                        File.WriteAllText(Path.Combine(dir,"source.txt"),"Source: "+response.ResponseUri.GetLeftPart(UriPartial.Path)+"\r\nBytes: "+size+"\r\nSHA-256: "+digest+"\r\n");
                    }
                }
                token.ThrowIfCancellationRequested();
                File.Move(part,iso);
                return iso;
            }catch(Exception e){
                try{if(File.Exists(part))File.Delete(part);}catch{}
                if(token.IsCancellationRequested)throw new OperationCanceledException(L.T("Загрузка отменена."));
                throw new IOException(((mode=="win10"||Deployment.IsLegacy11(mode))?L.T("Архивная ссылка Microsoft может быть недоступна. Используйте свой оригинальный ISO выбранной сборки. "):L.T("Не удалось получить Windows 11 Evaluation. При необходимости скачайте ISO в Evaluation Center. "))+e.Message,e);
            }
        }
        public static void RemoveOwnIso(string path){
            // Only called for the unique file created by Get(), after DISM and
            // virtual disk attachment have completed. The user's ISO is never removed.
            if(!String.Equals(Path.GetFileName(path),"image.iso",StringComparison.OrdinalIgnoreCase)||
                !Path.GetFileName(Path.GetDirectoryName(path)).StartsWith("WSM-CS-",StringComparison.Ordinal))return;
            if(File.Exists(path))File.Delete(path);
        }
    }
}
