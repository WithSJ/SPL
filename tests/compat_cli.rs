//! The SPL 1 promise (docs/COMPATIBILITY.md): every SPL23 project in the
//! repository keeps building and keeps its outputs. Each `spl.project` under
//! bench/ and examples/ runs its own tests with `spl run`.
mod common;
use common::run;
use std::{fs,path::{Path,PathBuf},process::Command};
fn projects(dir:&Path,out:&mut Vec<PathBuf>){
    let Ok(entries)=fs::read_dir(dir) else{return};
    for e in entries.flatten(){
        let p=e.path();
        if p.is_dir(){
            if p.file_name().is_some_and(|n|n=="build"||n=="pkg"||n=="target"){continue}
            projects(&p,out)
        }else if p.file_name().is_some_and(|n|n=="spl.project")&&fs::read_to_string(&p).is_ok_and(|t|t.lines().any(|l|l.trim()=="dialect spl23")){
            out.push(p.parent().unwrap().to_owned())
        }
    }
}
#[test]fn every_spl23_project_keeps_its_outputs(){
    let root=Path::new(env!("CARGO_MANIFEST_DIR"));
    let mut found=Vec::new();
    for d in ["bench","examples"]{projects(&root.join(d),&mut found)}
    found.sort();
    assert!(found.len()>=15,"only {} SPL23 projects found",found.len());
    for p in &found{
        let r=run(Command::new(env!("CARGO_BIN_EXE_spl")).current_dir(p).args(["--refine","project","test","--interpret"]));
        assert_eq!(r.status,Some(0),"{} no longer passes its tests:\n{r:?}",p.display());
    }
}
