/// `map` and `keep` with loops in their body, on all processors when that pays.
/// Results and traps are those of a single thread. `--ai-view` sets this to false.
const SPL_PARALLEL:bool=true;
type SplTrap=(String,usize,usize,usize);
type SplNews=(usize,Option<SplTrap>);
thread_local!{
    /// In a worker: the part of the list it works on, and where to report.
    static SPL_WORKER:std::cell::RefCell<Option<(usize,std::sync::mpsc::Sender<SplNews>)>>=const{std::cell::RefCell::new(None)};
}
/// The first act of `trap`. A worker hands its trap to the thread that waits for
/// the list, which knows whether an earlier item traps too, and stops for good.
fn spl_worker_trap(k:&str,f:usize,l:usize,c:usize){
    let sent=SPL_WORKER.with(|w|w.borrow().as_ref().is_some_and(|(part,to)|to.send((*part,Some((k.to_owned(),f,l,c)))).is_ok()));
    while sent{std::thread::park()}
}
/// Processors, or fewer if the environment variable SPL_THREADS says so.
fn spl_threads()->usize{
    static COUNT:std::sync::OnceLock<usize>=std::sync::OnceLock::new();
    *COUNT.get_or_init(||{
        let all=std::thread::available_parallelism().map_or(1,|n|n.get());
        std::env::var("SPL_THREADS").ok().and_then(|n|n.parse().ok()).map_or(all,|n:usize|n.clamp(1,all.max(1)))
    })
}
/// What one place in the program has seen: lists up to `quick` items took so
/// little time that only every 64th of them is still measured.
struct SplPlace{quick:std::sync::atomic::AtomicUsize,calls:std::sync::atomic::AtomicUsize}
impl SplPlace{
    const fn new()->Self{Self{quick:std::sync::atomic::AtomicUsize::new(0),calls:std::sync::atomic::AtomicUsize::new(0)}}
    fn is_quick(&self,items:usize)->bool{
        use std::sync::atomic::Ordering::Relaxed;
        if items>self.quick.load(Relaxed){return false}
        let calls=self.calls.load(Relaxed).wrapping_add(1);self.calls.store(calls,Relaxed);
        calls%64!=0
    }
}
/// `run` adds the results of some items, in order. The list starts here, and once
/// the time for the rest is known to be worth it, threads take over.
fn spl_parallel<T:Sync,R:Send>(place:&SplPlace,items:&[T],run:impl Fn(&[T],&mut Vec<R>)+Sync)->Vec<R>{
    /// Nanoseconds: least time to save, work per thread, time between two looks.
    const WORTH:u128=1_000_000;const SHARE:u128=200_000;const LOOK:u128=250_000;const QUICK:u128=20_000;
    let mut out=Vec::new();let mut done=0;
    if SPL_PARALLEL&&items.len()>1&&SPL_WORKER.with(|w|w.borrow().is_none())&&!place.is_quick(items.len())&&spl_threads()>1{
        let start=std::time::Instant::now();let mut step=1;
        while done<items.len(){
            let end=items.len().min(done+step);
            run(&items[done..end],&mut out);done=end;
            let time=start.elapsed().as_nanos();let each=(time/done as u128).max(1);
            if done==items.len()&&(time<QUICK)==(done>place.quick.load(std::sync::atomic::Ordering::Relaxed)){
                place.quick.store(if time<QUICK{done}else{0},std::sync::atomic::Ordering::Relaxed);
            }
            let left=each*(items.len()-done) as u128;
            if left>WORTH&&items.len()-done>1{
                let threads=spl_threads().min(items.len()-done).min(usize::try_from(left/SHARE).unwrap_or(usize::MAX));
                spl_spread(&items[done..],threads,&run,&mut out);
                return out;
            }
            step=done.min(usize::try_from(LOOK/each).unwrap_or(usize::MAX)).max(1);
        }
    }else{run(items,&mut out)}
    out
}
fn spl_spread<T:Sync,R:Send>(items:&[T],threads:usize,run:&(impl Fn(&[T],&mut Vec<R>)+Sync),out:&mut Vec<R>){
    use std::sync::atomic::{AtomicUsize,Ordering::Relaxed};
    // Several parts per thread, as some take longer than others.
    let size=items.len().div_ceil(threads*8);let parts=items.len().div_ceil(size);
    let depth=spl_depth();let next=AtomicUsize::new(0);let (to,news)=std::sync::mpsc::channel::<SplNews>();
    std::thread::scope(|scope|{
        let workers:Vec<_>=(0..threads).filter_map(|_|{
            let (to,next)=(to.clone(),&next);
            std::thread::Builder::new().stack_size(SPL_WORKER_STACK).spawn_scoped(scope,move||{
                spl_start_at(depth);
                let mut made=Vec::new();
                loop{
                    let part=next.fetch_add(1,Relaxed);
                    if part>=parts{return made}
                    SPL_WORKER.with(|w|*w.borrow_mut()=Some((part,to.clone())));
                    let from=part*size;let mut results=Vec::new();
                    run(&items[from..items.len().min(from+size)],&mut results);
                    made.push((part,results));let _=to.send((part,None));
                }
            }).ok()
        }).collect();
        if workers.is_empty(){run(items,out);return}
        drop(to); // `news` ends with the last worker
        let mut finished=vec![false;parts];let mut first:Option<(usize,SplTrap)>=None;
        while finished.contains(&false){
            let Ok((part,trapped))=news.recv() else{break};
            match trapped{
                None=>finished[part]=true,
                Some(found)=>{
                    // Parts start in order: all before this one are done or running.
                    next.store(parts,Relaxed);
                    if first.as_ref().is_none_or(|(at,_)|part<*at){first=Some((part,found))}
                }
            }
            if let Some((at,(k,f,l,c)))=&first&&!finished[..*at].contains(&false){trap(k,*f,*l,*c)}
        }
        let mut made:Vec<_>=workers.into_iter().flat_map(|w|w.join().unwrap_or_else(|e|std::panic::resume_unwind(e))).collect();
        made.sort_by_key(|(part,_)|*part);
        for (_,mut results) in made{out.append(&mut results)}
    });
}
