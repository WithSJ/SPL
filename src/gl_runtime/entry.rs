/// `gl.map`, or the kind of the trap. Error code 5: no driver with OpenGL 4.3.
fn spl_gl_map(code:&str,n:i64,xs:&[f64],limit:usize)->Result<Result<Vec<f64>,SplError>,&'static str>{
    let count=usize::try_from(n).map_err(|_|"domain")?;
    if code.len()>65536 || xs.len()>limit{return Err("limit")}
    let Some(width)=spl_gl::width(code) else{
        eprintln!("gl: the code must define float, vec2, vec3 or vec4 f(int i)");return Err("gl")
    };
    if count.checked_mul(width).is_none_or(|all|all>limit){return Err("limit")}
    // Only a host that explicitly trusts this program may dispatch its shader.
    if std::env::var_os("SPL_TRUSTED_GPU").as_deref()!=Some(std::ffi::OsStr::new("1")){return Ok(Err(SplError::Custom(5)))}
    let input:Vec<f32>=xs.iter().map(|x|*x as f32).collect();
    if input.iter().any(|x|!x.is_finite()){return Ok(Err(SplError::Overflow))}
    if count==0{return Ok(Ok(Vec::new()))}
    match spl_gl::map(code,count,width,input){
        Ok(ys) if ys.iter().all(|y|y.is_finite())=>Ok(Ok(ys.into_iter().map(f64::from).collect())),
        Ok(_)=>Ok(Err(SplError::Overflow)),
        Err(spl_gl::Fault::Missing)=>Ok(Err(SplError::Custom(5))),
        Err(spl_gl::Fault::Broken(why))=>{eprintln!("gl: {why}");Err("gl")}
    }
}
