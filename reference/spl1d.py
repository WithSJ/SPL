"""Experimental Short Programming Language, semantic front end (stdlib only)."""
from __future__ import annotations
import argparse,re,subprocess,sys,tempfile
from dataclasses import dataclass,field
from pathlib import Path

class Err(Exception):pass
def fail(pos,msg):raise Err(f"{pos[0]}:{pos[1]}: {msg}")
I='i64'; B='bool'
PAT=re.compile(r'\s+|#[^\r\n]*|[0-9]+[A-Za-z_][A-Za-z_0-9]*|-?[0-9]+|[A-Za-z_][A-Za-z_0-9]*|<=|>=|==|!=|[=+\-*/%<>[\]{}]')
NAME=re.compile(r'[A-Za-z_][A-Za-z_0-9]*\Z')
OPS={}
def ops(s,n):OPS.update(dict.fromkeys(s.split(),n))
ops('+ - * / % < <= > >= == != and or min max at get map keep any all',2)
ops('not len sum',1);ops('if fold put',3)
RES=set(OPS)|{'true','false','it','acc'}
class T:
    def __init__(self):self.link=None
@dataclass(frozen=True)
class Seq:elem:object
@dataclass(frozen=True)
class Product:fields:tuple
def root(t):
    path=[]
    while isinstance(t,T) and t.link is not None:
        path.append(t);t=t.link
    for v in path:v.link=t
    return t
def desc(t):
    t=root(t)
    if isinstance(t,T):return '?'
    if isinstance(t,Seq):return '['+desc(t.elem)+']'
    if isinstance(t,Product):return '{'+' '.join(desc(x) for x in t.fields)+'}'
    return t
def unify(a,b,pos):
    todo=[(a,b)]
    while todo:
        a,b=map(root,todo.pop())
        if a is b:continue
        if isinstance(a,T) or isinstance(b,T):
            if not isinstance(a,T):a,b=b,a
            stack=[b];seen=set()
            while stack:
                t=root(stack.pop())
                if t is a:fail(pos,'recursive type')
                if id(t) in seen:continue
                seen.add(id(t))
                if isinstance(t,Seq):stack.append(t.elem)
                elif isinstance(t,Product):stack.extend(t.fields)
            a.link=b
        elif isinstance(a,Seq) and isinstance(b,Seq):todo.append((a.elem,b.elem))
        elif isinstance(a,Product) and isinstance(b,Product) and len(a.fields)==len(b.fields):
            todo.extend(reversed(list(zip(a.fields,b.fields))))
        elif a!=b:fail(pos,f'expected compatible types, got {desc(a)} and {desc(b)}')
@dataclass
class N:
    name:str;pos:tuple;args:list=field(default_factory=list);t:object=field(default_factory=T)
@dataclass
class F:
    name:str;params:list;tok:list;pos:tuple
    pt:list=field(default_factory=list);ret:object=field(default_factory=T);tree:N|None=None;calls:set=field(default_factory=set)

def lex(line,row):
    out=[];i=0
    while i<len(line):
        m=PAT.match(line,i);pos=(row,i+1)
        if not m:fail(pos,'invalid character')
        s=m.group();i=m.end()
        if s.startswith('#'):break
        if s.isspace():continue
        if len(s)>64:fail(pos,'token too long')
        if re.match(r'[0-9]+[A-Za-z_]',s):fail(pos,'invalid numeric literal')
        out.append((s,pos))
    return out
def module(src):
    if len(src.encode('utf-8'))>131072:fail((1,1),'source too large')
    fs={}
    for row,line in enumerate(src.splitlines(),1):
        ts=lex(line,row)
        if not ts:continue
        eq=next((i for i,(s,_) in enumerate(ts) if s=='='),None)
        if eq is None or eq<1:fail(ts[0][1],'expected name parameters = expression')
        (name,pos),*ps=ts[:eq]
        if len(ps)>16:fail(pos,'too many parameters')
        for s,q in ts[:eq]:
            if not NAME.fullmatch(s) or s in RES:fail(q,'invalid declaration name')
        if name in fs:fail(pos,'duplicate function')
        params=[s for s,_ in ps]
        if len(set(params))!=len(params):fail(pos,'duplicate parameter')
        fs[name]=F(name,params,ts[eq+1:],pos,[T() for _ in ps])
        if len(fs)>128:fail(pos,'too many functions')
    if not fs:fail((1,1),'empty module')
    scalars=[];nodes=[];projections=[]
    for f in fs.values():
        for s in f.params:
            if s in fs:fail(f.pos,'parameter collides with a function')
        i=0
        def parse(env,depth=0):
            nonlocal i
            if depth>48:fail(f.pos,'expression nesting exceeds limit')
            if i==len(f.tok):fail(f.pos,'missing expression')
            s,pos=f.tok[i];i+=1
            n=N(s,pos);nodes.append(n)
            def arg(local=None):
                c=parse(env if local is None else local,depth+1);n.args.append(c);return c.t
            def expect(t,local=None):unify(arg(local),t,pos)
            if s=='[':
                elem=T();scalars.append((elem,pos))
                while i<len(f.tok) and f.tok[i][0]!=']':
                    if len(n.args)>=4096:fail(pos,'array literal too large')
                    expect(elem)
                if i==len(f.tok):fail(pos,'unclosed array')
                i+=1;n.t=Seq(elem)
            elif s=='{':
                fields=[]
                while i<len(f.tok) and f.tok[i][0]!='}':
                    if len(fields)>=8:fail(pos,'tuple has more than 8 fields')
                    t=arg();fields.append(t);scalars.append((t,pos))
                if i==len(f.tok):fail(pos,'unclosed tuple')
                if len(fields)<2:fail(pos,'tuple requires 2 to 8 fields')
                i+=1;n.t=Product(tuple(fields))
            elif s=='get':
                product=arg();expect(I);ix=n.args[1]
                if not re.fullmatch(r'-?[0-9]+',ix.name):fail(ix.pos,'tuple projection requires integer literal')
                k=int(ix.name)
                if not 0<=k<8:fail(ix.pos,'tuple field must be 0..7')
                projections.append((product,k,n.t,pos));scalars.append((n.t,pos))
            elif s in env:n.t=env[s]
            elif s in ('true','false'):n.t=B
            elif re.fullmatch(r'-?[0-9]+',s):
                v=int(s)
                if not -(1<<63)<=v<(1<<63):fail(pos,'integer outside i64')
                n.name=str(v);n.t=I
            elif s in ('+','-','*','/','%','min','max','<','<=','>','>='):
                expect(I);expect(I);n.t=B if s in ('<','<=','>','>=') else I
            elif s in ('==','!='):
                t=arg();expect(t);scalars.append((t,pos));n.t=B
            elif s in ('and','or','not'):
                expect(B)
                if s!='not':expect(B)
                n.t=B
            elif s=='if':
                expect(B);n.t=arg();expect(n.t)
            elif s in ('len','sum','at','put','map','keep','all','any','fold'):
                elem=T();expect(Seq(elem));scalars.append((elem,pos))
                if s=='len':n.t=I
                elif s=='sum':unify(elem,I,pos);n.t=I
                elif s=='at':expect(I);n.t=elem
                elif s=='put':expect(I);expect(elem);n.t=Seq(elem)
                else:
                    scoped=dict(env,it=elem)
                    if s=='map':
                        t=arg(scoped);scalars.append((t,pos));n.t=Seq(t)
                    elif s=='fold':
                        acc=arg();scoped['acc']=acc
                        expect(acc,scoped);n.t=acc
                    else:
                        expect(B,scoped);n.t=Seq(elem) if s=='keep' else B
            elif s in fs:
                callee=fs[s];f.calls.add(s)
                for t in callee.pt:expect(t)
                n.t=callee.ret
            else:fail(pos,'unknown expression: '+s)
            return n
        f.tree=parse(dict(zip(f.params,f.pt)))
        if i!=len(f.tok):fail(f.tok[i][1],'unexpected trailing token')
        unify(f.tree.t,f.ret,f.pos)
    # The arity of a product comes from a literal/seed or whole-value constraints,
    # never from the maximum index mentioned by its projections.
    while projections:
        unresolved=[];progress=False
        for product,k,target,pos in projections:
            t=root(product)
            if isinstance(t,T):unresolved.append((t,k,target,pos));continue
            if not isinstance(t,Product):fail(pos,'get requires a tuple')
            if k>=len(t.fields):fail(pos,'tuple field index out of bounds')
            unify(target,t.fields[k],pos);progress=True
        if not progress and unresolved:fail(unresolved[0][3],'tuple shape ambiguous; constrain via a tuple seed or a call')
        projections=unresolved
    for t,pos in scalars:
        if root(t) not in (I,B):fail(pos,'element/scalar type ambiguous or not scalar')
    def resolved(t):
        t=root(t)
        if isinstance(t,Seq):return root(t.elem) in (I,B)
        if isinstance(t,Product):return all(root(x) in (I,B) for x in t.fields)
        return t in (I,B)
    for f in fs.values():
        if not all(resolved(t) for t in [*f.pt,f.ret]):fail(f.pos,'ambiguous signature; constrain uses or pass typed values')
        if f.name=='main' and f.params:fail(f.pos,'main must not have parameters')
    for n in nodes:
        if not resolved(n.t):fail(n.pos,'unresolved expression type')
    done=set()
    def visit(k,path):
        if k in path:fail(fs[k].pos,'recursive definitions are not supported')
        if k not in done:
            for callee in sorted(fs[k].calls):visit(callee,path|{k})
            done.add(k)
    for k in fs:visit(k,set())
    return fs

def rtype(t,borrow=False):
    t=root(t)
    if isinstance(t,Seq):return ('&['+root(t.elem)+']') if borrow else ('Vec<'+root(t.elem)+'>')
    if isinstance(t,Product):return '('+','.join(rtype(x) for x in t.fields)+')'
    return t
def emit(fs):
    out=['#![forbid(unsafe_code)]','#![allow(dead_code,unreachable_code,unused_parens,non_snake_case,unused_variables,unused_mut)]',
         '#[cold] #[inline(never)] fn trap(k:&str,l:u32,c:u32)->!{eprintln!("trap[{}] at {}:{}",k,l,c);std::process::exit(101)}']
    def update(n,env,move=False):
        # Index and value may both read the old accumulator. Evaluate both
        # before moving it. For non-accumulator values, evaluate/copy array first.
        a=n.args;pos='%d,%d'%n.pos
        arr=e(a[0],env);ix=e(a[1],env);val=e(a[2],env)
        rhs='let ix='+ix+';let val='+val+';'
        seq='let mut seq='+(env['acc'] if move else arr)+';'
        return '{'+(rhs+seq if move else seq+rhs)+'*usize::try_from(ix).ok().and_then(|i|seq.get_mut(i)).unwrap_or_else(||trap("index",'+pos+'))=val;seq}'
    def e(n,env,borrow=False):
        s=n.name;a=n.args;pos='%d,%d'%n.pos
        def v(i):return e(a[i],env)
        def ar(i):return e(a[i],env,True)
        def bad(k):return 'trap("'+k+'",'+pos+')'
        if s in env:
            z=env[s]
            if isinstance(root(n.t),Seq):return '&'+z+'[..]' if borrow else z+'.to_vec()'
            return z
        if borrow:return '&('+e(n,env)+')[..]'
        if s=='{':return '('+','.join(v(i) for i in range(len(a)))+')'
        if s=='get':return '('+v(0)+').'+a[1].name
        if s=='put':return update(n,env)
        if s=='[':
            return ('Vec::<'+rtype(root(n.t).elem)+'>::new()') if not a else 'vec!['+','.join(v(i) for i in range(len(a)))+']'
        if s in ('true','false'):return s
        if re.fullmatch(r'-?[0-9]+',s):return '('+s+'i64)'
        if s in ('+','-','*','/','%'):
            op={'+':'add','-':'sub','*':'mul','/':'div','%':'rem'}[s]
            # Each operand evaluated once, left to right, before zero check.
            return ('{let l='+v(0)+';let r='+v(1)+';'+('if r==0{'+bad('div-by-zero')+';}' if s in '/%' else '')+
                    'l.checked_'+op+'(r).unwrap_or_else(||'+bad('overflow')+')}')
        if s in ('min','max'):return '('+v(0)+').'+s+'('+v(1)+')'
        if s=='not':return '(!'+v(0)+')'
        if s=='if':return '(if '+v(0)+' {'+v(1)+'} else {'+v(2)+'})'
        if s in ('<','<=','>','>=','==','!=','or','and'):
            return '('+v(0)+' '+{'and':'&&','or':'||'}.get(s,s)+' '+v(1)+')'
        if s=='at':return '{let xs='+ar(0)+';let ix='+v(1)+';*usize::try_from(ix).ok().and_then(|i|xs.get(i)).unwrap_or_else(||'+bad('index')+')}'
        if s=='len':return '(('+ar(0)+').len() as i64)'
        if s in ('map','keep','all','any','sum','fold'):
            # Preserve eager producer trap order while eliminating the temporary vector.
            # If the sum overflows, still finish evaluating the producer before trapping.
            if s=='sum' and a[0].name in ('map','keep'):
                prod=a[0];x='x'+str(prod.pos[1]);q=dict(env,it=x)
                source=e(prod.args[0],env,True);stream='source.iter().copied()'
                lam=e(prod.args[1],q)
                stream+=('.map(|'+x+'|'+lam+')') if prod.name=='map' else ('.filter(|&'+x+'|'+lam+')')
                return '{let source='+source+';let mut iter='+stream+';match iter.try_fold(0i64,|s,x|s.checked_add(x)){Some(v)=>v,None=>{for _ in iter {} '+bad('overflow')+'}}}'
            arr='('+ar(0)+').iter().copied()';q=dict(env,it='x'+str(n.pos[1]));x=q['it']
            if s=='sum':return arr+'.fold(0i64,|s,x|s.checked_add(x).unwrap_or_else(||'+bad('overflow')+'))'
            if s=='fold':
                q['acc']='a'+str(n.pos[1]);body=a[2]
                if isinstance(root(n.t),Seq) and body.name=='acc':val=q['acc']
                elif isinstance(root(n.t),Seq) and body.name=='put' and body.args[0].name=='acc':val=update(body,q,True)
                else:val=e(body,q)
                return arr+'.fold('+v(1)+',|'+q['acc']+','+x+'|'+val+')'
            if s=='keep':return arr+'.filter(|&'+x+'|'+e(a[1],q)+').collect::<'+rtype(n.t)+'>()'
            return arr+'.'+s+'(|'+x+'|'+e(a[1],q)+')'+('.collect::<'+rtype(n.t)+'>()' if s=='map' else '')
        if s in fs:return 'f_'+s+'('+','.join(e(arg,env,isinstance(root(t),Seq)) for arg,t in zip(a,fs[s].pt))+')'
        raise AssertionError(s)
    for f in fs.values():
        env={p:'v_'+p for p in f.params}
        args=','.join(env[p]+':'+rtype(t,True) for p,t in zip(f.params,f.pt))
        out.append('pub fn f_'+f.name+'('+args+')->'+rtype(f.ret)+'{'+e(f.tree,env)+'}')
    if 'main' in fs:
        fmt='{:?}' if isinstance(root(fs['main'].ret),(Seq,Product)) else '{}'
        out.append('fn main(){println!("'+fmt+'",f_main())}')
    return '\n'.join(out)+'\n'
def cli(argv=None):
    p=argparse.ArgumentParser(description='Short Programming Language: experimental semantic frontend')
    p.add_argument('action',choices=['check','expand','run']);p.add_argument('source',type=Path)
    q=p.parse_args(argv)
    try:
        with q.source.open('rb') as fd:b=fd.read(131073)
        if len(b)>131072:fail((1,1),'source too large')
        fs=module(b.decode('utf-8-sig'))
        if q.action=='check':
            print('; '.join(f.name+': ('+', '.join(desc(t) for t in f.pt)+') -> '+desc(f.ret) for f in fs.values()));return 0
        rs=emit(fs)
        if q.action=='expand':sys.stdout.write(rs);return 0
        if 'main' not in fs:fail((1,1),'run requires a zero-argument main')
        with tempfile.TemporaryDirectory(prefix='spl1d-') as td:
            temp=Path(td);src=temp/'main.rs';exe=temp/('app.exe' if sys.platform=='win32' else 'app')
            src.write_text(rs,encoding='utf-8')
            cmd=['rustc','--edition=2021','-C','opt-level=3',str(src),'-o',str(exe)]
            if sys.platform=='win32':cmd.insert(1,'+stable-x86_64-pc-windows-gnu')
            r=subprocess.run(cmd,timeout=60)
            return r.returncode or subprocess.run([str(exe)],timeout=10).returncode
    except (Err,UnicodeError,OSError,subprocess.TimeoutExpired,RecursionError) as ex:print(f'spl1d: {ex}',file=sys.stderr);return 1
if __name__=='__main__':raise SystemExit(cli())
