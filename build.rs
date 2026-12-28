use std::{env, path::PathBuf, process::Command};
fn main() {
    println!("cargo:rerun-if-changed=assets/ReelFetch.ico");
    println!("cargo:rerun-if-changed=assets/ReelFetch.rc");
    if env::var("CARGO_CFG_TARGET_OS").unwrap() != "windows" {
        return;
    }
    let msvc = env::var("CARGO_CFG_TARGET_ENV").unwrap() == "msvc";
    let dir = PathBuf::from(env::var_os("OUT_DIR").unwrap());
    for name in ["ReelFetch-terminal", "ReelFetch-gui"] {
        let rc = dir.join(format!("{name}.rc"));
        let version = env!("CARGO_PKG_VERSION");
        let numbers = format!(
            "{},{},{},0",
            env!("CARGO_PKG_VERSION_MAJOR"),
            env!("CARGO_PKG_VERSION_MINOR"),
            env!("CARGO_PKG_VERSION_PATCH")
        );
        let template = include_str!("assets/ReelFetch.rc");
        let resource = template
            .replace("@VERSION_NUM@", &numbers)
            .replace("@VERSION@", version)
            .replace("@NAME@", name)
            .replace("@EDITION@", if name == "ReelFetch-gui" { "GUI" } else { "Terminal" });
        std::fs::write(&rc, resource).expect("Write Windows application resources");
        let out = dir.join(if msvc {
            format!("{name}.res")
        } else {
            format!("{name}.o")
        });
        let mut c = if msvc {
            let mut c = Command::new("rc.exe");
            c.arg("/nologo").arg("/fo").arg(&out);
            c
        } else {
            let mut c = Command::new(env::var("WINDRES").unwrap_or_else(|_| {
                if cfg!(windows) {
                    "windres".into()
                } else {
                    "x86_64-w64-mingw32-windres".into()
                }
            }));
            c.args(["-O", "coff", "-o"]).arg(&out);
            c
        };
        assert!(c
            .arg(&rc)
            .status()
            .expect("Install Windows SDK rc.exe or MinGW windres")
            .success());
        println!("cargo:rustc-link-arg-bin={name}={}", out.display());
    }
}
