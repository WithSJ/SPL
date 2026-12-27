use super::*;
use Value::{Bool,Float,Int};
use SplError::{Index,InvalidText,Overflow,Zero};

include!("../spl19_float_runtime.rs");

fn div(a:i64,b:i64,rem:bool)->Result<i64,SplError>{
    if b==0{return Err(Zero)}
    if rem{a.checked_rem(b)}else{a.checked_div(b)}.ok_or(Overflow)
}

pub(super) fn apply(op:Op,[a,b,c]:[Value;3],site:Site)->Value{
    use Op::*;
    let checked=|x:Option<i64>|Int(x.unwrap_or_else(||site.trap("overflow")));
    match op{
        Add=>checked(a.int().checked_add(b.int())),
        Sub=>checked(a.int().checked_sub(b.int())),
        Mul=>checked(a.int().checked_mul(b.int())),
        Div|Rem=>Int(div(a.int(),b.int(),op==Rem).unwrap_or_else(|e|match e{
            Zero=>site.trap("div-by-zero"),_=>site.trap("overflow"),
        })),
        Min=>Int(a.int().min(b.int())),Max=>Int(a.int().max(b.int())),
        Lt=>Bool(a.int()<b.int()),Le=>Bool(a.int()<=b.int()),
        Gt=>Bool(a.int()>b.int()),Ge=>Bool(a.int()>=b.int()),
        Eq|Ne=>{
            let equal=match a{
                Int(x)=>x==b.int(),Bool(x)=>x==b.bool(),_=>unreachable!("scalar equality"),
            };
            Bool(equal==(op==Eq))
        }
        Not=>Bool(!a.bool()),
        Len=>Int(a.list().len() as i64),
        Sum=>checked(a.slice().iter().copied().try_fold(0i64,i64::checked_add)),
        Get=>{
            let Value::Tuple(xs)=a else{unreachable!()};
            xs[b.int() as usize].clone()
        }
        At=>a.at(b.int()).unwrap_or_else(|_|site.trap("index")),
        Put=>{
            let Value::List(mut xs)=a else{unreachable!()};
            let i=usize::try_from(b.int()).ok().filter(|&i|i<xs.len()).unwrap_or_else(||site.trap("index"));
            Rc::make_mut(&mut xs).put(i,c);
            Value::List(xs)
        }
        And|Or|If|Map|Keep|All|Any|Fold=>unreachable!("lazy or binding operation"),
    }
}

pub(super) fn adt(op:AdtOp,[a,b,_]:[Value;3])->Value{
    use AdtOp as A;
    let checked=|x:Option<i64>|Value::res(x.map(Int).ok_or(Overflow));
    match op{
        A::Some=>Value::opt(Some(a)),A::None=>Value::opt(None),
        A::Ok=>Value::res(Ok(a)),
        A::Err|A::ErrorCode=>{
            let Value::Error(e)=a else{unreachable!()};
            if op==A::Err{Value::res(Err(e))}else{Int(e.code())}
        }
        A::ErrorZero=>Value::Error(Zero),A::ErrorOverflow=>Value::Error(Overflow),A::ErrorIndex=>Value::Error(Index),
        A::TryAdd=>checked(a.int().checked_add(b.int())),
        A::TrySub=>checked(a.int().checked_sub(b.int())),
        A::TryMul=>checked(a.int().checked_mul(b.int())),
        A::TryDiv|A::TryRem=>Value::res(div(a.int(),b.int(),op==A::TryRem).map(Int)),
        A::TryAt=>Value::res(a.at(b.int())),
        A::OptMatch|A::ResMatch=>unreachable!("checked match"),
    }
}

pub(super) fn vector(op:VecOp,[a,b,c]:[Value;3],site:Site)->Value{
    use VecOp::*;
    match op{
        Push|Concat=>{
            let Value::List(mut xs)=a else{unreachable!()};
            let extra=if op==Push{1}else{b.list().len()};
            if xs.len()+extra>site.program.list_limit(){site.trap("limit")}
            let out=Rc::make_mut(&mut xs);
            if op==Push{out.push(b)}else{out.extend(b.list())}
            Value::List(xs)
        }
        Repeat=>{
            let n=usize::try_from(b.int()).ok().filter(|&n|n<=site.program.list_limit()).unwrap_or_else(||site.trap("limit"));
            if let Int(x)=a{Value::ints(vec![x;n])}else{Value::List(Rc::new(List::Values(vec![a;n])))}
        }
        Slice=>Value::res(a.list().slice(b.int(),c.int())),
        Split=>{
            let (s,d)=(a.string(),b.string());
            let mut xs=Vec::new();
            let mut push=|x|{
                if xs.len()==site.program.list_limit(){site.trap("limit")}
                xs.push(Value::text(x))
            };
            if d.is_empty(){for ch in s.chars(){push(ch.to_string())}}
            else{for part in s.split(d){push(part.to_owned())}}
            Value::List(Rc::new(List::Values(xs)))
        }
        Join=>{
            let List::Values(xs)=a.list() else{unreachable!()};
            let mut out=String::new();
            for (i,x) in xs.iter().enumerate(){
                if i!=0{out.push_str(b.string())}
                out.push_str(x.string())
            }
            Value::text(out)
        }
        Find|FindIndex|SortBy=>unreachable!("checked find"),
        Sort=>{
            let mut xs=a.list().clone();
            match &mut xs{
                List::Ints(v)=>v.sort(),
                List::Values(v)=>v.sort_by(order),
            }
            Value::List(std::rc::Rc::new(xs))
        }
    }
}

/// Order of sort keys: i64, bool, text or f64 (always finite).
pub(super) fn order(a:&Value,b:&Value)->std::cmp::Ordering{
    match (a,b){
        (Int(x),Int(y))=>x.cmp(y),
        (Bool(x),Bool(y))=>x.cmp(y),
        (Float(x),Float(y))=>x.partial_cmp(y).unwrap_or(std::cmp::Ordering::Equal),
        _=>a.string().cmp(b.string()),
    }
}

pub(super) fn text(op:TextOp,[a,b,c]:[Value;3])->Value{
    use TextOp::*;
    let blank=|c:char|matches!(c,' '|'\t'|'\n'|'\r');
    match op{
        FromI64=>Value::text(a.int().to_string()),
        FromBool=>Value::text(a.bool().to_string()),
        ErrorInvalidText=>Value::Error(InvalidText),
        Concat=>{
            let Value::Text(mut s)=a else{unreachable!()};
            Rc::make_mut(&mut s).append(b.string());
            Value::Text(s)
        }
        Len|At|Slice=>{
            let Value::Text(s)=a else{unreachable!()};
            if op==Len{Int(s.len())}
            else if op==At{Value::res(s.at(b.int()).map(Int))}
            else{Value::res(s.slice(b.int(),c.int()).map(Value::text))}
        }
        Bytes=>Int(a.string().len() as i64),
        Eq=>Bool(a.string()==b.string()),
        Contains=>Bool(a.string().contains(b.string())),
        Starts=>Bool(a.string().starts_with(b.string())),
        Ends=>Bool(a.string().ends_with(b.string())),
        IsBlankAscii=>Bool(a.string().chars().all(blank)),
        TrimAscii=>Value::text(a.string().trim_matches(blank).to_owned()),
        ParseI64=>{
            let s=a.string();
            let d=s.strip_prefix('-').unwrap_or(s);
            Value::res(if d.is_empty()||!d.bytes().all(|b|b.is_ascii_digit()){Err(InvalidText)}
                else{s.parse().map(Int).map_err(|_|Overflow)})
        }
    }
}

/// The text form of an i64, bool, f64 or text value.
fn shown(v:&Value)->String{
    match v{Int(x)=>x.to_string(),Bool(x)=>x.to_string(),Float(x)=>x.to_string(),_=>v.string().to_owned()}
}

#[allow(unsafe_code,dead_code)]
mod spl_gl{
    #[macro_use]
    mod dl{include!("../gui_runtime/dl.rs");}
    include!("../gl_runtime/map.rs");
}
include!("../gl_runtime/entry.rs");

pub(super) fn float(op:FloatOp,[a,b,c]:[Value;3],site:Site)->Value{
    use FloatOp::*;
    let finite=|x|Value::res(spl_f64_finite(x).map(Float));
    let checked=|x|Float(spl_f64_finite(x).unwrap_or_else(|_|site.trap("overflow")));
    let code=|n|u32::try_from(n).ok().and_then(char::from_u32).unwrap_or_else(||site.trap("domain"));
    match op{
        Parse=>Value::res(spl_f64_parse(a.string()).map(Float)),
        FromI64=>Float(a.int() as f64),
        ToI64=>Value::res(spl_f64_to_i64(a.float()).map(Value::Int)),
        ToText=>Value::text(a.float().to_string()),
        Neg=>Float(-a.float()),
        Add=>finite(a.float()+b.float()),Sub=>finite(a.float()-b.float()),
        Mul=>finite(a.float()*b.float()),Div=>Value::res(spl_f64_div(a.float(),b.float()).map(Float)),
        Eq=>Bool(a.float()==b.float()),Ne=>Bool(a.float()!=b.float()),
        Lt=>Bool(a.float()<b.float()),Le=>Bool(a.float()<=b.float()),
        Gt=>Bool(a.float()>b.float()),Ge=>Bool(a.float()>=b.float()),
        Sum=>{
            let List::Values(xs)=a.list() else{unreachable!()};
            Value::res(xs.iter().try_fold(0.0,|s,x|spl_f64_finite(s+x.float())).map(Float))
        }
        AddT=>checked(a.float()+b.float()),SubT=>checked(a.float()-b.float()),
        MulT=>checked(a.float()*b.float()),
        DivT=>{
            if b.float()==0.0{site.trap("div-by-zero")}
            checked(a.float()/b.float())
        }
        Sqrt=>{
            if a.float()<0.0{site.trap("domain")}
            Float(a.float().sqrt())
        }
        Floor=>Float(a.float().floor()),Ceil=>Float(a.float().ceil()),
        Round=>Float(a.float().round()),Abs=>Float(a.float().abs()),
        Min=>Float(a.float().min(b.float())),Max=>Float(a.float().max(b.float())),
        Pow=>checked(a.float().powf(b.float())),
        Int=>Value::Int(spl_f64_to_i64(a.float().trunc()).unwrap_or_else(|_|site.trap("overflow"))),
        BitAnd=>Value::Int(a.int()&b.int()),BitOr=>Value::Int(a.int()|b.int()),
        BitXor=>Value::Int(a.int()^b.int()),BitNot=>Value::Int(!a.int()),
        Shl|Shr|Ushr=>{
            let (x,n)=(a.int(),b.int());
            if !(0..64).contains(&n){site.trap("domain")}
            Value::Int(if op==Shl{x<<n}else if op==Shr{x>>n}else{((x as u64)>>n) as i64})
        }
        GlMap=>{
            let List::Values(xs)=c.list() else{unreachable!()};
            if xs.len()>site.program.list_limit(){site.trap("limit")}
            let xs:Vec<f64>=xs.iter().map(Value::float).collect();
            let ys=spl_gl_map(a.string(),b.int(),&xs,site.program.list_limit()).unwrap_or_else(|kind|site.trap(kind));
            Value::res(ys.map(|ys|Value::List(Rc::new(List::Values(ys.into_iter().map(Float).collect())))))
        }
        TextByte=>Value::Int(usize::try_from(b.int()).ok().and_then(|i|a.string().as_bytes().get(i)).map_or_else(||site.trap("index"),|&x|i64::from(x))),
        TextCut=>{
            let s=a.string();
            let part=usize::try_from(b.int()).ok().zip(usize::try_from(c.int()).ok()).and_then(|(x,n)|x.checked_add(n).and_then(|e|s.get(x..e)));
            Value::text(part.unwrap_or_else(||site.trap("index")).to_owned())
        }
        IsDigit=>Bool((48..=57).contains(&a.int())),
        IsAlpha=>Bool((65..=90).contains(&a.int())||(97..=122).contains(&a.int())),
        IsSpace=>Bool(matches!(a.int(),9|10|13|32)),
        TextFromCode=>Value::text(code(a.int()).to_string()),
        TextFromCodes=>Value::text(a.slice().iter().copied().map(code).collect()),
        TextCodes=>Value::ints(a.string().chars().map(|c|c as i64).collect()),
        TextToBytes=>Value::ints(a.string().bytes().map(i64::from).collect()),
        TextFromBytes=>{
            let bytes=a.slice().iter().map(|&v|u8::try_from(v).ok()).collect::<Option<Vec<_>>>();
            Value::res(bytes.and_then(|xs|String::from_utf8(xs).ok()).map(Value::text).ok_or(InvalidText))
        }
        TextCmp=>Value::Int(a.string().cmp(b.string()) as i64),
        ErrorCustom=>{
            if a.int()<100{site.trap("domain")}
            Value::Error(SplError::Custom(a.int()))
        }
        Fixed=>{
            let d=b.int();
            if !(0..=17).contains(&d){site.trap("domain")}
            Value::text(format!("{:.*}",d as usize,a.float()))
        }
        TextOf=>Value::text(shown(&a)),
        TextFmt=>{
            let xs=b.list();
            let mut parts=a.string().split("{}");
            let mut out=parts.next().unwrap_or("").to_owned();
            let mut k=0;
            for p in parts{
                if k>=xs.len(){site.trap("domain")}
                out.push_str(&shown(&xs.get(k)));k+=1;out.push_str(p);
            }
            if k!=xs.len(){site.trap("domain")}
            Value::text(out)
        }
        Trace=>{
            use std::io::Write as _;
            let _=writeln!(std::io::stderr(),"{}",a.string());
            b
        }
    }
}
