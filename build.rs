use std::env;
use std::path::PathBuf;
use std::process::Command;

fn main() {
    let manifest_dir = PathBuf::from(env::var("CARGO_MANIFEST_DIR").unwrap());
    let out_dir = PathBuf::from(env::var("OUT_DIR").unwrap());

    let asm_src = manifest_dir.join("src/boot.asm");
    let linker_script = manifest_dir.join("linker.ld");
    let boot_obj = out_dir.join("boot.o");

    println!("cargo:rerun-if-changed={}", asm_src.display());
    println!("cargo:rerun-if-changed={}", linker_script.display());

    let status = Command::new("nasm")
        .args(["-f", "elf64"])
        .arg(&asm_src)
        .arg("-o")
        .arg(&boot_obj)
        .status()
        .expect("failed to execute 'nasm'; make sure it is installed and in the PATH");

    assert!(status.success(), "assembly with NASM failed");

    // Link-arg variants don't reach the lib's own unit-test binary, so ship boot.o as a
    // whole-archive static library, which every final binary inherits from the lib crate.
    let boot_lib = out_dir.join("libboot.a");
    let _ = std::fs::remove_file(&boot_lib);
    let status = Command::new("ar")
        .arg("crs")
        .arg(&boot_lib)
        .arg(&boot_obj)
        .status()
        .expect("failed to execute 'ar'; make sure binutils is installed");

    assert!(status.success(), "creating libboot.a failed");

    println!("cargo:rustc-link-search=native={}", out_dir.display());
    println!("cargo:rustc-link-lib=static:+whole-archive=boot");
}