using System;
using System.Diagnostics;

namespace WindowsSandboxManager {
    // Shared throughput meter for ISO, WIM/ESD and VHDX downloads.
    // Uses a monotonic clock and bytes actually read, not advertised link speed.
    internal sealed class DownloadMeter {
        readonly Stopwatch clock=Stopwatch.StartNew();
        readonly long total;
        long previousBytes;
        double previousTime,smoothed;
        bool sampled;
        internal DownloadMeter(long totalBytes,long alreadyRead=0){
            if(totalBytes<=0||alreadyRead<0||alreadyRead>totalBytes)throw new ArgumentOutOfRangeException("totalBytes");
            total=totalBytes;previousBytes=alreadyRead;
        }
        internal bool Measure(long received,double elapsed,bool force,out double bytesPerSecond,out double secondsLeft){
            bytesPerSecond=smoothed;secondsLeft=Double.PositiveInfinity;
            if(received<previousBytes||received>total||Double.IsNaN(elapsed)||Double.IsInfinity(elapsed)||elapsed<previousTime)
                throw new ArgumentOutOfRangeException("received");
            double interval=elapsed-previousTime;
            if(interval<0.5&&!force)return false;
            if(interval>0){
                double current=(received-previousBytes)/interval;
                // Time-aware exponential smoothing; about a 2-second response.
                double weight=1.0-Math.Exp(-interval/2.0);
                smoothed=sampled?smoothed+(current-smoothed)*weight:current;
                sampled=true;
                previousBytes=received;previousTime=elapsed;
            }
            bytesPerSecond=smoothed;
            if(received==total)secondsLeft=0;
            else if(smoothed>=1)secondsLeft=(total-received)/smoothed;
            return true;
        }
        internal static string Eta(double seconds){
            if(Double.IsNaN(seconds)||Double.IsInfinity(seconds)||seconds<0)return "—";
            if(seconds>359999)return L.T("более 99 ч");
            long rounded=(long)Math.Ceiling(seconds);
            return String.Format("{0:00}:{1:00}:{2:00}",rounded/3600,(rounded/60)%60,rounded%60);
        }
        public void Report(string format,long received,Action<string> result,bool force=false,Action<double> percent=null){
            double rate,eta;
            if(!Measure(received,clock.Elapsed.TotalSeconds,force,out rate,out eta))return;
            result(String.Format(L.T("{0}: {1:0.0}% • {2:0.00} / {3:0.00} ГиБ\nСкорость: {4:0.00} МБ/с • Осталось ≈ {5}"),
                format,100.0*received/total,received/(double)NativeTools.GB,total/(double)NativeTools.GB,rate/1000000.0,Eta(eta)));
            if(percent!=null)percent(100.0*received/total);
        }
        internal static void SelfTest(){
            double speed,eta;
            var meter=new DownloadMeter(10000000);
            if(meter.Measure(200000,0.1,false,out speed,out eta))throw new Exception("Download meter throttle");
            if(!meter.Measure(1000000,1,false,out speed,out eta)||Math.Abs(speed-1000000)>0.01||Math.Abs(eta-9)>0.01)
                throw new Exception("Download meter speed/ETA");
            if(!meter.Measure(2000000,2,false,out speed,out eta)||Math.Abs(speed-1000000)>0.01||Math.Abs(eta-8)>0.01)
                throw new Exception("Download meter constant rate");
            if(!meter.Measure(2000000,4,false,out speed,out eta)||speed<=0||speed>=1000000)throw new Exception("Download meter slowdown");
            if(!meter.Measure(10000000,5,true,out speed,out eta)||eta!=0)throw new Exception("Download meter completion");
            if(Eta(3661)!="01:01:01"||Eta(Double.PositiveInfinity)!="—")throw new Exception("Download meter ETA format");
            var idle=new DownloadMeter(1000);
            if(!idle.Measure(0,1,false,out speed,out eta)||speed!=0||!Double.IsPositiveInfinity(eta))throw new Exception("Download meter idle");
        }
    }
}
