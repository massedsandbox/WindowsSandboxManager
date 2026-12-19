using System;
using System.Collections.Generic;
using System.Diagnostics;
using System.IO;
using System.IO.Compression;
using System.Linq;
using System.Security.Cryptography;
using System.Text;
using System.Text.RegularExpressions;
using System.Threading;

namespace WindowsSandboxManager {
    // Experimental file-content store. NOT a disk image or a boot provider.
    // It does not preserve NTFS metadata, ADS, junctions, ACLs, partition/EFI data.
    internal static class DynamicBase {
        const int Block=1024*1024;
        public const long Limit=3L*1024*1024*1024;
        const string Manifest="base.dbi", Payload="chunks.dat";
        static readonly byte[] Magic=Encoding.ASCII.GetBytes("WSMDBI01");
        static readonly HashSet<string> ShareExtensions=new HashSet<string>(
            new[]{".dll",".exe",".sys",".mui",".cat",".manifest",".ocx",".cpl",".drv",".ttf",".otf"},StringComparer.OrdinalIgnoreCase);
        internal sealed class Result {
            public long Logical,Shared,Duplicate,Packed,Files,Matches,Skipped;
            public bool Saved;
            public string Describe(){
                return String.Format(L.T("Файлы: {0:N0}; пропущено объектов: {1:N0}\nЛогический размер: {2:0.00} ГиБ\nСовпадает с хостом: {3:0.00} ГиБ ({4:N0} файлов)\nПовторяющиеся блоки: {5:0.00} ГиБ\nСжатая база (расчёт): {6:0.00} ГиБ\nЦель 3 ГиБ: {7}\nСохранена база: {8}\nТолько обычные файлы. Это НЕ загрузочный диск и не размер работающей VM."),
                    Files,Skipped,Logical/(double)NativeTools.GB,Shared/(double)NativeTools.GB,Matches,Duplicate/(double)NativeTools.GB,Packed/(double)NativeTools.GB,Packed<=Limit?L.T("достигнута для учтённых файлов"):L.T("превышена"),Saved?L.T("да"):L.T("нет"));
            }
        }
        sealed class Budget {
            internal long Size,Cap;internal bool Writing;
            internal Budget(bool write,long cap){Writing=write;Cap=cap;}
            internal bool Add(int n){Size=checked(Size+n);if(Size>Cap)Writing=false;return Writing;}
        }
        // Counts the exact serialized bytes even without output. When the combined
        // cap is exceeded, permanently stops writing; caller removes partial files.
        sealed class Sink:Stream {
            readonly Budget budget;readonly Stream target;long position;
            public Sink(Budget b,string path){budget=b;if(path!=null)target=new FileStream(path,FileMode.CreateNew,FileAccess.Write,FileShare.None,65536);}
            public override bool CanRead{get{return false;}} public override bool CanSeek{get{return false;}} public override bool CanWrite{get{return true;}}
            public override long Length{get{return position;}} public override long Position{get{return position;}set{throw new NotSupportedException();}}
            public override void Write(byte[] data,int offset,int count){if(budget.Add(count)&&target!=null)target.Write(data,offset,count);position=checked(position+count);}
            public override void Flush(){if(target!=null)target.Flush();}
            public override int Read(byte[] a,int b,int c){throw new NotSupportedException();}
            public override long Seek(long a,SeekOrigin b){throw new NotSupportedException();}
            public override void SetLength(long a){throw new NotSupportedException();}
            protected override void Dispose(bool disposing){if(disposing&&target!=null)target.Dispose();base.Dispose(disposing);}
        }
        sealed class Chunk {public long Offset;public int Stored,Size;public bool Deflated;}
        static string Hex(byte[] h){return BitConverter.ToString(h).Replace("-","");}
        static bool Same(byte[] x,byte[] y){return x.SequenceEqual(y);}
        static byte[] Hash(Stream f){using(var sha=SHA256.Create())return sha.ComputeHash(f);}
        static Stream OpenRead(string path){return new FileStream(path,FileMode.Open,FileAccess.Read,FileShare.Read,65536,FileOptions.SequentialScan);}
        static bool Reparse(string p){return (File.GetAttributes(p)&FileAttributes.ReparsePoint)!=0;}
        static string HostFile(string host,string relative){
            string normalized=relative.Replace('\\','/');
            // Only normal Windows binaries/resources, never user files or registry hives.
            if(!ShareExtensions.Contains(Path.GetExtension(normalized))||
               !(normalized.StartsWith("Windows/System32/",StringComparison.OrdinalIgnoreCase)||
                 normalized.StartsWith("Windows/SysWOW64/",StringComparison.OrdinalIgnoreCase)||
                 normalized.StartsWith("Windows/WinSxS/",StringComparison.OrdinalIgnoreCase)))return null;
            return SafeRelative(host,relative);
        }
        static string SafeRelative(string root,string relative){
            string p=Path.GetFullPath(root);
            foreach(string name in relative.Replace('\\','/').Split('/')){
                if(name.Length==0||name=="."||name==".."||name.IndexOf(':')>=0||name.IndexOfAny(Path.GetInvalidFileNameChars())>=0)return null;
                p=Path.Combine(p,name);
                if(Reparse(p))return null;
            }
            return p;
        }
        static byte[] TryShared(Stream guest,string host,string relative,long length){
            try {
                string p=HostFile(host,relative);
                if(p==null||!File.Exists(p))return null;
                using(var h=OpenRead(p)){
                    if(h.Length!=length)return null;
                    guest.Position=0;byte[] gh=Hash(guest);guest.Position=0;
                    return Same(gh,Hash(h))?gh:null;
                }
            }catch(IOException){return null;}catch(UnauthorizedAccessException){return null;}
            finally{guest.Position=0;}
        }
        static IEnumerable<string> Files(string root,Result result,CancellationToken token){
            var todo=new Stack<string>();todo.Push(root);
            while(todo.Count!=0){
                token.ThrowIfCancellationRequested();
                string dir=todo.Pop();string[] files,dirs;
                try{files=Directory.GetFiles(dir);dirs=Directory.GetDirectories(dir);}
                catch(IOException){result.Skipped++;continue;}catch(UnauthorizedAccessException){result.Skipped++;continue;}
                foreach(string child in dirs){
                    bool skip;try{skip=Reparse(child);}catch(IOException){skip=true;}catch(UnauthorizedAccessException){skip=true;}
                    if(skip)result.Skipped++;else todo.Push(child);
                }
                foreach(string f in files){
                    bool skip;try{skip=Reparse(f);}catch(IOException){skip=true;}catch(UnauthorizedAccessException){skip=true;}
                    if(skip)result.Skipped++;else yield return f;
                }
            }
        }
        static int ReadBlock(Stream s,byte[] block){
            int n=0;while(n<block.Length){int got=s.Read(block,n,block.Length-n);if(got==0)break;n+=got;}return n;
        }
        static byte[] Compress(byte[] block,int n){
            using(var ms=new MemoryStream()){
                using(var zip=new DeflateStream(ms,CompressionMode.Compress,true))zip.Write(block,0,n);
                return ms.ToArray();
            }
        }
        internal static Result Scan(string guestRoot,string hostRoot,string output,bool build,long cap,Action<string> status,CancellationToken token){
            string root=Path.GetFullPath(guestRoot).TrimEnd(Path.DirectorySeparatorChar,Path.AltDirectorySeparatorChar)+Path.DirectorySeparatorChar;
            string index=Path.Combine(output,Manifest),payload=Path.Combine(output,Payload);
            var budget=new Budget(build,cap);var r=new Result();
            var chunks=new Dictionary<string,Chunk>(StringComparer.Ordinal);
            byte[] buffer=new byte[Block];var clock=Stopwatch.StartNew();bool done=false;
            // Fresh output directory is supplied by the caller. Never overwrite.
            if(File.Exists(index)||File.Exists(payload))throw new IOException("DBI output already exists.");
            bool ownIndex=false,ownPayload=false;
            try{
                using(var idx=new Sink(budget,build?index:null)){
                    ownIndex=build;
                    using(var data=new Sink(budget,build?payload:null)){
                        ownPayload=build;
                        using(var writer=new BinaryWriter(idx,Encoding.UTF8)){
                            writer.Write(Magic);writer.Write(Block);
                            using(var sha=SHA256.Create()){
                                foreach(string f in Files(root,r,token)){
                                    token.ThrowIfCancellationRequested();
                                    string relative=f.Substring(root.Length);
                                    // Mount is intentionally read-only. Skip non-regular objects.
                                    Stream source;
                                    try{source=OpenRead(f);}catch(IOException){r.Skipped++;continue;}catch(UnauthorizedAccessException){r.Skipped++;continue;}
                                    using(source){
                                        long len=source.Length;
                                        byte[] shared=TryShared(source,hostRoot,relative,len);
                                        writer.Write((byte)1);writer.Write(relative);writer.Write(len);writer.Write(shared!=null);
                                        if(shared!=null){
                                            writer.Write(shared);r.Shared+=len;r.Matches++;
                                        }else{
                                            long remaining=len;
                                            while(remaining>0){
                                                token.ThrowIfCancellationRequested();
                                                int n=ReadBlock(source,buffer);
                                                if(n<=0||n>remaining)throw new IOException("Source file changed during scan: "+relative);
                                                remaining-=n;
                                                byte[] hash=sha.ComputeHash(buffer,0,n);string key=Hex(hash);
                                                Chunk c;
                                                if(chunks.TryGetValue(key,out c)){if(c.Size!=n)throw new IOException("DBI hash collision.");r.Duplicate+=n;}
                                                else{
                                                    byte[] packed=Compress(buffer,n);bool compressed=packed.Length<n;
                                                    c=new Chunk{Offset=data.Position,Stored=compressed?packed.Length:n,Size=n,Deflated=compressed};
                                                    if(compressed)data.Write(packed,0,packed.Length);else data.Write(buffer,0,n);
                                                    chunks.Add(key,c);
                                                }
                                                writer.Write(c.Offset);writer.Write(c.Stored);writer.Write(c.Size);writer.Write(c.Deflated);writer.Write(hash);
                                            }
                                            if(source.ReadByte()!=-1)throw new IOException("Source file grew during scan: "+relative);
                                        }
                                        r.Logical=checked(r.Logical+len);r.Files++;
                                    }
                                    if(clock.ElapsedMilliseconds>=700){
                                        status(String.Format(L.T("Dynamic Base: {0:N0} файлов • {1:0.00} ГиБ базы"),r.Files,budget.Size/(double)NativeTools.GB));clock.Restart();
                                    }
                                }
                            }
                            if(r.Files==0)throw new IOException(L.T("Ни одного доступного файла. Расчёт не выполнен."));
                            token.ThrowIfCancellationRequested();writer.Write((byte)0);writer.Flush();data.Flush();
                        }
                    }
                }
                r.Packed=budget.Size;r.Saved=build&&budget.Writing;done=true;
                return r;
            }finally{
                // Failed, cancelled, or over budget: discard our two files only.
                if(!done||!r.Saved){
                    if(ownIndex)File.Delete(index);
                    if(ownPayload)File.Delete(payload);
                }
            }
        }
        static byte[] Exact(BinaryReader r,int count){byte[] b=r.ReadBytes(count);if(b.Length!=count)throw new EndOfStreamException();return b;}
        // Reference resolver for the lab, never mounts a disk or writes host files.
        // Only used on packages produced by this engine; not a parser for untrusted DBIs.
        internal static void ReadFile(string directory,string host,string wanted,Stream output){
            using(var idx=new BinaryReader(File.OpenRead(Path.Combine(directory,Manifest)),Encoding.UTF8))
            using(var data=File.OpenRead(Path.Combine(directory,Payload))){
                if(!Same(Exact(idx,Magic.Length),Magic)||idx.ReadInt32()!=Block)throw new IOException("Unknown DBI format.");
                while(true){
                    byte tag=idx.ReadByte();if(tag==0)break;if(tag!=1)throw new IOException("Invalid DBI record.");
                    string relative=idx.ReadString();long length=idx.ReadInt64();if(length<0)throw new IOException("Invalid DBI size.");
                    bool match=String.Equals(relative,wanted,StringComparison.OrdinalIgnoreCase);bool shared=idx.ReadBoolean();
                    if(shared){
                        byte[] digest=Exact(idx,32);
                        if(match){
                            string p=HostFile(host,relative);if(p==null)throw new IOException("Host reference unavailable.");
                            using(var f=OpenRead(p)){
                                // Stable read handle denies new writes and deletion; fail on changed host.
                                if(f.Length!=length||!Same(Hash(f),digest))throw new IOException("Host base changed; rebuild DBI.");
                                f.Position=0;f.CopyTo(output);return;
                            }
                        }
                    }else{
                        long left=length;
                        while(left>0){
                            long offset=idx.ReadInt64();int stored=idx.ReadInt32(),size=idx.ReadInt32();bool deflated=idx.ReadBoolean();
                            byte[] digest=Exact(idx,32);
                            if(size<=0||size>Block||size>left||stored<=0||stored>Block||offset<0||offset>data.Length-stored||(!deflated&&stored!=size))throw new IOException("Invalid DBI block.");
                            left-=size;
                            if(!match)continue;
                            data.Position=offset;byte[] bytes;
                            bytes=new byte[stored];int gotBytes=0;
                            while(gotBytes<stored){int got=data.Read(bytes,gotBytes,stored-gotBytes);if(got==0)throw new EndOfStreamException();gotBytes+=got;}
                            if(deflated){
                                using(var ms=new MemoryStream(bytes))
                                using(var zip=new DeflateStream(ms,CompressionMode.Decompress)){
                                    byte[] uncompressed=new byte[size];int pos=0;
                                    while(pos<size){int got=zip.Read(uncompressed,pos,size-pos);if(got==0)throw new IOException("Truncated DBI block.");pos+=got;}
                                    if(zip.ReadByte()!=-1)throw new IOException("Oversized DBI block.");bytes=uncompressed;
                                }
                            }
                            using(var sha=SHA256.Create())if(!Same(sha.ComputeHash(bytes),digest))throw new IOException("Corrupt DBI block.");
                            output.Write(bytes,0,bytes.Length);
                        }
                        if(match)return;
                    }
                }
                throw new FileNotFoundException("File not in DBI.",wanted);
            }
        }
        // DISM reads the chosen WIM in a fresh mount folder. No VHDX, no guest VM.
        public static string FromMedia(string mode,string media,string parent,bool build,Func<List<ImageChoice>,ImageChoice> select,Action<string> status,CancellationToken token){
            parent=NativeTools.SafeFolder(parent);
            if(!new DriveInfo(Path.GetPathRoot(parent)).DriveFormat.Equals("NTFS",StringComparison.OrdinalIgnoreCase))throw new IOException(L.T("Для лаборатории выберите локальную папку NTFS."));
            NativeTools.CheckFree(parent,(build?5L:2L)*NativeTools.GB);
            string folder=Path.Combine(parent,"WSM-DBI-"+Guid.NewGuid().ToString("N"));
            Directory.CreateDirectory(folder);
            string mount=Path.Combine(folder,"mount"),scratch=Path.Combine(folder,"scratch"),log=Path.Combine(folder,"dism-command.txt");
            Directory.CreateDirectory(mount);Directory.CreateDirectory(scratch);
            string dism=Deployment.DismPath();
            var common=new[]{"/English","/ScratchDir:"+scratch,"/LogPath:"+Path.Combine(folder,"dism.log")};
            Func<string[],string> run=args=>NativeTools.Run(dism,log,common.Concat(args).ToArray());
            try{
                using(var iso=media.EndsWith(".iso",StringComparison.OrdinalIgnoreCase)?new AttachedDisk(media,true):null){
                    string wim=iso==null?media:Path.Combine(iso.IsoRoot(),@"sources\install.wim");
                    if(!wim.EndsWith(".wim",StringComparison.OrdinalIgnoreCase)||!File.Exists(wim))throw new IOException(L.T("Для лаборатории нужен install.wim (в ISO или отдельно). ESD пока не поддерживается."));
                    token.ThrowIfCancellationRequested();
                    string overview=run(new[]{"/Get-ImageInfo","/ImageFile:"+wim});var choices=new List<ImageChoice>();
                    foreach(Match m in Regex.Matches(overview,@"(?im)^\s*Index\s*:\s*(\d+)\s*$")){
                        int i=Int32.Parse(m.Groups[1].Value);token.ThrowIfCancellationRequested();
                        string details=run(new[]{"/Get-ImageInfo","/ImageFile:"+wim,"/Index:"+i});
                        var image=Deployment.ParseChoice(mode,i,details);if(image!=null)choices.Add(image);
                    }
                    if(choices.Count==0)throw new IOException(L.T("Нет подходящего образа для выбранной Windows."));
                    var choice=select(choices);if(choice==null)return L.T("Операция отменена.");
                    if(FileVersionInfo.GetVersionInfo(dism).FileBuildPart<new Version(choice.Version).Build)throw new IOException(L.T("DISM старее образа. Установите подходящий Windows ADK Deployment Tools."));
                    token.ThrowIfCancellationRequested();status(L.T("Dynamic Base: подключение WIM только для чтения…"));
                    run(new[]{"/Mount-Image","/ImageFile:"+wim,"/Index:"+choice.Index,"/MountDir:"+mount,"/ReadOnly","/CheckIntegrity"});
                    Result result;
                    try{
                        string windows=Environment.GetFolderPath(Environment.SpecialFolder.Windows);
                        string host=Path.GetDirectoryName(windows.TrimEnd('\\'));
                        if(String.IsNullOrEmpty(host))throw new IOException("Host Windows path is unavailable.");
                        result=Scan(mount,host,folder,build,Limit,status,token);
                    }finally{
                        status(L.T("Dynamic Base: отключение WIM…"));
                        run(new[]{"/Unmount-Image","/MountDir:"+mount,"/Discard"});
                    }
                    string report=choice.Name+" ("+choice.Version+")\r\n"+result.Describe()+"\r\n"+L.T("ISO/WIM, журналы и будущие изменения VM не входят в размер базы.");
                    File.WriteAllText(Path.Combine(folder,"report.txt"),report,Encoding.UTF8);
                    return report+"\r\n\r\n"+folder;
                }
            }catch(OperationCanceledException){
                return L.T("Операция отменена.")+"\r\n"+folder;
            }catch(Exception e){throw new IOException(e.Message+"\r\n"+folder,e);}
        }
        internal static void SelfTest(){
            string root=Path.Combine(Path.GetTempPath(),"WSM-DBI-test-"+Guid.NewGuid().ToString("N"));
            Directory.CreateDirectory(root);
            try{
                string guest=Path.Combine(root,"guest"),host=Path.Combine(root,"host"),outDir=Path.Combine(root,"out");
                Directory.CreateDirectory(Path.Combine(guest,"Windows","System32"));Directory.CreateDirectory(Path.Combine(host,"Windows","System32"));Directory.CreateDirectory(outDir);
                string rel=Path.Combine("Windows","System32","test.dll");
                byte[] shared=Encoding.UTF8.GetBytes("identical binary");
                File.WriteAllBytes(Path.Combine(guest,rel),shared);File.WriteAllBytes(Path.Combine(host,rel),shared);
                byte[] large=new byte[Block+77];for(int i=0;i<large.Length;i++)large[i]=(byte)(i%13);
                File.WriteAllBytes(Path.Combine(guest,"one.bin"),large);File.WriteAllBytes(Path.Combine(guest,"two.bin"),large);
                var result=Scan(guest,host,outDir,true,Limit,s=>{},CancellationToken.None);
                if(!result.Saved||result.Matches!=1||result.Shared!=shared.Length||result.Duplicate!=large.Length||
                    result.Packed!=new FileInfo(Path.Combine(outDir,Manifest)).Length+new FileInfo(Path.Combine(outDir,Payload)).Length)throw new Exception("DBI accounting test");
                using(var ms=new MemoryStream()){ReadFile(outDir,host,"one.bin",ms);if(!Same(large,ms.ToArray()))throw new Exception("DBI data resolution test");}
                using(var ms=new MemoryStream()){ReadFile(outDir,host,rel,ms);if(!Same(shared,ms.ToArray()))throw new Exception("DBI host resolution test");}
                File.WriteAllBytes(Path.Combine(host,rel),Encoding.UTF8.GetBytes("changedxx binary"));
                bool rejected=false;try{using(var ms=new MemoryStream())ReadFile(outDir,host,rel,ms);}catch(IOException){rejected=true;}
                if(!rejected)throw new Exception("DBI must reject stale host references");
                File.WriteAllBytes(Path.Combine(host,rel),shared);
                File.Delete(Path.Combine(outDir,Manifest));File.Delete(Path.Combine(outDir,Payload));
                var small=Scan(guest,host,outDir,true,64,s=>{},CancellationToken.None);
                if(small.Saved||small.Packed!=result.Packed||File.Exists(Path.Combine(outDir,Manifest))||File.Exists(Path.Combine(outDir,Payload)))throw new Exception("DBI cap test");
                var analysis=Scan(guest,host,outDir,false,Limit,s=>{},CancellationToken.None);
                if(analysis.Saved||analysis.Packed!=result.Packed)throw new Exception("DBI analysis test");
            }finally{Directory.Delete(root,true);}
        }
    }
}
