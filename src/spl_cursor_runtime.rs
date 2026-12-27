struct SplCursor{at:std::cell::Cell<(usize,usize)>,len:std::cell::Cell<Option<i64>>}
impl SplCursor{
    fn new()->Self{Self{at:std::cell::Cell::new((0,0)),len:std::cell::Cell::new(None)}}
    fn seek(&self,s:&str,i:usize)->Option<usize>{
        let (mut n,mut b)=self.at.get();
        if i<n&&i<n-i{(n,b)=(0,0)}
        while n<i{let Some(c)=s.get(b..).and_then(|t|t.chars().next()) else{break};b+=c.len_utf8();n+=1}
        while n>i{let Some(c)=s.get(..b).and_then(|t|t.chars().next_back()) else{break};b-=c.len_utf8();n-=1}
        self.at.set((n,b));
        (n==i).then_some(b)
    }
    fn len(&self,s:&str)->i64{
        self.len.get().unwrap_or_else(||{let n=s.chars().count() as i64;self.len.set(Some(n));n})
    }
    fn at(&self,s:&str,i:i64)->Result<i64,SplError>{
        let b=usize::try_from(i).ok().and_then(|i|self.seek(s,i));
        b.and_then(|b|s.get(b..)?.chars().next()).map(|c|i64::from(u32::from(c))).ok_or(SplError::Index)
    }
    fn slice(&self,s:&str,start:i64,count:i64)->Result<String,SplError>{
        let start=usize::try_from(start).map_err(|_|SplError::Index)?;
        let count=usize::try_from(count).map_err(|_|SplError::Index)?;
        let lo=self.seek(s,start).ok_or(SplError::Index)?;
        let hi=start.checked_add(count).and_then(|end|self.seek(s,end)).ok_or(SplError::Index)?;
        s.get(lo..hi).map(str::to_owned).ok_or(SplError::Index)
    }
}
