using System;
using System.IO;
using System.Net;
using System.Diagnostics;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;

namespace WindowsSandboxManager {
    internal sealed class DownloadedImage {
        public string Path,Hash;
        public bool Verified;
    }
    // Downloads only image files. Never executes the response or opens it automatically.
    internal static class ImageDownload {
        public static bool Allowed(Uri uri){
            return uri!=null&&uri.IsAbsoluteUri&&uri.Scheme==Uri.UriSchemeHttps&&
                uri.IsDefaultPort&&!uri.IsLoopback&&uri.HostNameType==UriHostNameType.Dns&&
                uri.IdnHost.Contains(".")&&String.IsNullOrEmpty(uri.UserInfo);
        }
        public static bool ValidHash(string hash){
            return hash!=null&&Regex.IsMatch(hash,@"\A[0-9a-fA-F]{64}\z");
        }
        public static bool ValidExtension(string ext){return ext==".vhdx"||ext==".wim"||ext==".esd";}
        public static bool Signature(string ext,byte[] prefix){
            if(!ValidExtension(ext)||prefix==null||prefix.Length<8)return false;
            byte[] signature=ext==".vhdx"?Encoding.ASCII.GetBytes("vhdxfile"):new byte[]{77,83,87,73,77,0,0,0};
            for(int i=0;i<8;i++)if(prefix[i]!=signature[i])return false;
            return true;
        }
        static HttpWebResponse Open(Uri initial,CancellationToken token){
            Uri current=initial;
            for(int i=0;i<8;i++){
                token.ThrowIfCancellationRequested();
                if(!Allowed(current))throw new IOException(L.T("Разрешены только публичные HTTPS-ссылки без логина и пароля."));
                var req=(HttpWebRequest)WebRequest.Create(current);
                req.AllowAutoRedirect=false;req.Method="GET";req.Timeout=60000;req.ReadWriteTimeout=60000;
                req.UserAgent="WindowsSandboxManager/2.7";req.AutomaticDecompression=DecompressionMethods.None;
                HttpWebResponse result;
                using(token.Register(()=>req.Abort())){
                    try{result=(HttpWebResponse)req.GetResponse();}
                    catch(WebException){token.ThrowIfCancellationRequested();throw;}
                }
                int code=(int)result.StatusCode;
                if(code>=300&&code<400){
                    string location=result.Headers["Location"];result.Close();
                    if(String.IsNullOrWhiteSpace(location))throw new IOException(L.T("Сервер не предоставил файл."));
                    current=new Uri(current,location);continue;
                }
                if(code!=200){result.Close();throw new IOException("HTTP "+code);}
                return result;
            }
            throw new IOException(L.T("Слишком много перенаправлений."));
        }
        public static DownloadedImage Get(Uri url,string ext,string expected,string mode,string parent,Action<string> progress,CancellationToken token,Action<double> percent=null){
            if(!Allowed(url)||!ValidExtension(ext)||(!String.IsNullOrEmpty(expected)&&!ValidHash(expected))||
                (ext!=".vhdx"&&!ValidHash(expected)))throw new ArgumentException(L.T("Проверьте HTTPS-ссылку, тип файла и SHA-256."));
            string dir=NativeTools.NewFolder(parent),path=Path.Combine(dir,"download"+ext),part=path+".part";
            long max=(ext==".vhdx"?100L:15L)*NativeTools.GB;
            bool complete=false;
            try {
                progress(L.T("Подключение к серверу образа…"));
                ServicePointManager.SecurityProtocol|=SecurityProtocolType.Tls12;
                string digest,host;long length;
                using(var response=Open(url,token))
                using(token.Register(()=>{try{response.Close();}catch{}})){
                    length=response.ContentLength;host=response.ResponseUri.IdnHost;
                    string type=(response.ContentType??"").ToLowerInvariant();
                    if(length<8||length>max||type.Contains("text/html")||type.Contains("application/json"))
                        throw new IOException(L.T("Сервер не вернул файл поддерживаемого размера. Нужна прямая ссылка с известным размером."));
                    long reserve=ext==".vhdx"?4L*NativeTools.GB:Deployment.Required(mode,0);
                    NativeTools.CheckFree(dir,checked(length+reserve));
                    using(var stream=response.GetResponseStream())
                    using(var output=new FileStream(part,FileMode.CreateNew,FileAccess.Write,FileShare.None,1024*1024))
                    using(var sha=SHA256.Create()){
                        byte[] first=new byte[8];int got=0;
                        while(got<first.Length){token.ThrowIfCancellationRequested();int n=stream.Read(first,got,first.Length-got);if(n==0)throw new EndOfStreamException();got+=n;}
                        if(!Signature(ext,first))throw new IOException(L.T("Содержимое не соответствует выбранному формату образа."));
                        output.Write(first,0,first.Length);sha.TransformBlock(first,0,first.Length,first,0);
                        long total=first.Length;var meter=new DownloadMeter(length,total);byte[] buffer=new byte[1024*1024];
                        while(true){
                            token.ThrowIfCancellationRequested();int n=stream.Read(buffer,0,buffer.Length);if(n==0)break;
                            total+=n;if(total>length||total>max)throw new IOException(L.T("Сервер превысил объявленный размер файла."));
                            output.Write(buffer,0,n);sha.TransformBlock(buffer,0,n,buffer,0);
                            meter.Report(ext.TrimStart('.').ToUpperInvariant(),total,progress,false,percent);
                        }
                        if(total!=length)throw new EndOfStreamException(L.T("Загрузка прервана."));
                        meter.Report(ext.TrimStart('.').ToUpperInvariant(),total,progress,true,percent);
                        sha.TransformFinalBlock(new byte[0],0,0);digest=BitConverter.ToString(sha.Hash).Replace("-","").ToLowerInvariant();
                    }
                }
                token.ThrowIfCancellationRequested();
                bool verified=!String.IsNullOrEmpty(expected)&&digest.Equals(expected,StringComparison.OrdinalIgnoreCase);
                if(!String.IsNullOrEmpty(expected)&&!verified)throw new IOException(L.T("SHA-256 не совпал. Загруженный файл будет удалён."));
                // Do not record the full URL: query tokens may be private.
                File.WriteAllText(Path.Combine(dir,"source.txt"),"Host: "+host+"\r\nBytes: "+length+"\r\nSHA-256: "+digest+"\r\nMatched supplied hash: "+verified+"\r\n",Encoding.UTF8);
                File.Move(part,path);complete=true;
                return new DownloadedImage{Path=path,Hash=digest,Verified=verified};
            }catch(Exception e){
                if(token.IsCancellationRequested)throw new OperationCanceledException();
                // HTTP errors can contain private signed URL data: do not log the URL.
                if(e is WebException)throw new IOException(L.T("Не удалось скачать файл. Проверьте ссылку и доступность сервера."));
                throw;
            }finally{
                if(!complete&&File.Exists(part))File.Delete(part);
            }
        }
        public static void SelfTest(){
            if(!Allowed(new Uri("https://example.org/file.vhdx"))||Allowed(new Uri("http://example.org/file.vhdx"))||
                Allowed(new Uri("https://user:pass@example.org/file.vhdx"))||Allowed(new Uri("https://127.0.0.1/file"))||
                !ValidHash(new string('a',64))||ValidHash(new string('g',64))||ValidHash(new string('0',63))||
                !Signature(".vhdx",Encoding.ASCII.GetBytes("vhdxfile"))||Signature(".wim",Encoding.ASCII.GetBytes("vhdxfile"))||
                !Signature(".esd",new byte[]{77,83,87,73,77,0,0,0}))throw new Exception("Image download validation test failed.");
        }
    }
}
