// SPL f64 values are always finite. Rust code calling public f_ functions
// directly must pass only finite f64 arguments.
fn spl_f64_finite(v:f64)->Result<f64,SplError>{if v.is_finite(){Ok(v)}else{Err(SplError::Overflow)}}
fn spl_f64_div(l:f64,r:f64)->Result<f64,SplError>{if r==0.0{Err(SplError::Zero)}else{spl_f64_finite(l/r)}}
fn spl_f64_to_i64(v:f64)->Result<i64,SplError>{if v>=-9223372036854775808.0&&v<9223372036854775808.0{Ok(v as i64)}else{Err(SplError::Overflow)}}
fn spl_f64_parse(s:&str)->Result<f64,SplError>{let b=s.as_bytes();let digits=|from:usize|b.iter().skip(from).take_while(|c|c.is_ascii_digit()).count();let mut i=usize::from(matches!(b.first(),Some(b'+'|b'-')));let mut mantissa=digits(i);i+=mantissa;if b.get(i)==Some(&b'.'){let n=digits(i+1);mantissa+=n;i+=1+n;}if mantissa==0{return Err(SplError::InvalidText)}if matches!(b.get(i),Some(b'e'|b'E')){i+=1;if matches!(b.get(i),Some(b'+'|b'-')){i+=1;}let n=digits(i);if n==0{return Err(SplError::InvalidText)}i+=n;}if i!=b.len(){return Err(SplError::InvalidText)}s.parse::<f64>().map_err(|_|SplError::Overflow).and_then(spl_f64_finite)}
