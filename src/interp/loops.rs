use super::*;

impl Frame<'_>{
    fn step(&mut self,acc:LocalId,body:&Expr){
        let next=self.eval(body,Some(acc));
        self.slots[acc]=next;
    }

    fn fold(&mut self,xs:&List,item:LocalId,acc:LocalId,stop:Option<&Expr>,body:&Expr)->Value{
        for i in 0..xs.len(){
            self.bind(item,xs.get(i));
            if stop.is_some_and(|p|self.expr(p).bool()){break}
            self.step(acc,body);
        }
        if xs.len()>0{self.take(item);}
        self.take(acc)
    }

    pub(super) fn control(&mut self,op:ControlOp,item:Option<LocalId>,acc:LocalId,args:&[Expr],site:Site)->Value{
        let source=self.expr(&args[0]);
        let seed=self.expr(&args[1]);
        self.bind(acc,seed);
        match op{
            ControlOp::FoldUntil=>self.fold(source.list(),item.unwrap(),acc,Some(&args[2]),&args[3]),
            ControlOp::While=>{
                let mut fuel=source.int();
                if !(0..=self.program.limits.fuel as i64).contains(&fuel){site.trap("limit")}
                while self.expr(&args[2]).bool(){
                    if fuel==0{site.trap("limit")}
                    self.step(acc,&args[3]);
                    fuel-=1;
                }
                self.take(acc)
            }
            ControlOp::Range=>unreachable!("checked range"),
        }
    }

    pub(super) fn iterate(&mut self,op:Op,item:LocalId,acc:Option<LocalId>,args:&[Expr],ty:&Type)->Value{
        use Op::*;
        let source=self.expr(&args[0]);
        let xs=source.list();
        match op{
            Fold=>{
                let acc=acc.unwrap();
                let seed=self.expr(&args[1]);
                self.bind(acc,seed);
                self.fold(xs,item,acc,None,&args[2])
            }
            Map|Keep=>{
                let mut out=List::new(ty,xs.len());
                for i in 0..xs.len(){
                    self.bind(item,xs.get(i));
                    let v=self.expr(&args[1]);
                    if op==Map{out.push(v)}else if v.bool(){out.push(self.take(item))}
                }
                if xs.len()>0{self.take(item);}
                Value::List(Rc::new(out))
            }
            All|Any=>{
                let found=(0..xs.len()).any(|i|{
                    self.bind(item,xs.get(i));
                    self.expr(&args[1]).bool()==(op==Any)
                });
                if xs.len()>0{self.take(item);}
                Value::Bool(found==(op==Any))
            }
            Add|Sub|Mul|Div|Rem|Min|Max|Lt|Le|Gt|Ge|Eq|Ne|And|Or|Not|If|Len|Sum|At|Put|Get=>
                unreachable!("checked iterator"),
        }
    }

    pub(super) fn find(&mut self,op:VecOp,item:LocalId,args:&[Expr])->Value{
        let source=self.expr(&args[0]);
        let xs=source.list();
        if op==VecOp::SortBy{
            let keys=(0..xs.len()).map(|i|{self.bind(item,xs.get(i));self.expr(&args[1])}).collect::<Vec<_>>();
            if xs.len()>0{self.take(item);}
            let mut order=(0..xs.len()).collect::<Vec<usize>>();
            order.sort_by(|&a,&b|super::ops::order(&keys[a],&keys[b]));
            let mut out=xs.clone();
            for (k,i) in order.into_iter().enumerate(){out.put(k,xs.get(i))}
            return Value::List(std::rc::Rc::new(out))
        }
        let found=(0..xs.len()).find(|&i|{
            self.bind(item,xs.get(i));
            self.expr(&args[1]).bool()
        });
        if xs.len()>0{self.take(item);}
        Value::opt(found.map(|i|match op{
            VecOp::Find=>xs.get(i),
            VecOp::FindIndex=>Value::Int(i as i64),
            VecOp::Push|VecOp::Concat|VecOp::Repeat|VecOp::Split|VecOp::Join|VecOp::Slice|VecOp::Sort|VecOp::SortBy=>
                unreachable!("checked find"),
        }))
    }
}
