// Per-control hover fades. A rapid cursor sweep must not drop a button's
// pending final repaint when the pointer enters another control.
use std::{collections::HashMap,time::{Duration,Instant}};

const DURATION:Duration=Duration::from_millis(210);
#[derive(Clone,Copy)]
struct Fade{from:f64,to:f64,start:Instant}
impl Fade{
 fn level(self,now:Instant)->f64{
  let t=(now.saturating_duration_since(self.start).as_secs_f64()/DURATION.as_secs_f64()).clamp(0.0,1.0);
  self.from+(self.to-self.from)*(t*t*(3.0-2.0*t))
 }
 fn done(self,now:Instant)->bool{now.saturating_duration_since(self.start)>=DURATION}
}
#[derive(Default)]
pub struct Hover{pub current:usize,fades:HashMap<usize,Fade>}
impl Hover{
 pub fn level(&self,id:usize,now:Instant)->f64{self.fades.get(&id).map(|f|f.level(now)).unwrap_or(if self.current==id{1.0}else{0.0})}
 pub fn active(&self)->bool{!self.fades.is_empty()}
 // Return all affected IDs, including any discarded fades in instant mode.
 pub fn change(&mut self,next:usize,now:Instant,animate:bool)->Vec<usize>{
  let old=self.current;
  if old==next{return Vec::new()}
  let old_level=self.level(old,now);
  let next_level=self.level(next,now);
  self.current=next;
  let mut dirty=Vec::with_capacity(2);
  if !animate{dirty.extend(self.fades.keys().copied());self.fades.clear();}
  for (id,from,to) in [(old,old_level,0.0),(next,next_level,1.0)]{
   if id==0{continue}
   dirty.push(id);
   if animate&&(from-to).abs()>f64::EPSILON{self.fades.insert(id,Fade{from,to,start:now});}else{self.fades.remove(&id);}
  }
  dirty
 }
 pub fn tick(&mut self,now:Instant)->Vec<usize>{
  // Completed entries still get one final invalidation before removal.
  let dirty=self.fades.keys().copied().collect();
  self.fades.retain(|_,f|!f.done(now));
  dirty
 }
 pub fn clear(&mut self)->Vec<usize>{
  let mut dirty=self.fades.keys().copied().collect::<Vec<_>>();
  if self.current!=0{dirty.push(self.current)}
  self.current=0;self.fades.clear();dirty
 }
}
pub fn self_test()->bool{
 let t=Instant::now();let dt=|ms|t+Duration::from_millis(ms);
 let mut h=Hover::default();
 h.change(1,t,true);if h.level(1,dt(50))<=0.0{return false}
 let first=h.level(1,dt(50));h.change(0,dt(50),true);
 // No jump to full brightness when leaving early.
 if (h.level(1,dt(50))-first).abs()>1e-9{return false}
 h.change(2,dt(51),true);h.change(3,dt(90),true);
 h.change(4,dt(125),true);h.change(0,dt(165),true);
 let dirty=h.tick(dt(400));
 if ![1,2,3,4].iter().all(|id|dirty.contains(id)&&h.level(*id,dt(400))==0.0)||h.active(){return false}
 h.change(5,dt(401),false);if h.level(5,dt(401))!=1.0{return false}
 h.change(6,dt(402),false);if h.level(5,dt(402))!=0.0||h.level(6,dt(402))!=1.0||h.active(){return false}
 h.change(7,dt(403),true);let cleared=h.clear();
 cleared.contains(&6)&&cleared.contains(&7)&&!h.active()&&h.current==0&&h.level(7,dt(404))==0.0
}
