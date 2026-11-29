use cxx_qt_build::CxxQtBuilder;
use std::path::PathBuf;

fn main() {
    let manifest_dir = PathBuf::from(std::env::var("CARGO_MANIFEST_DIR").unwrap());
    println!("cargo::rerun-if-env-changed=QMAKE");
    println!("cargo::rerun-if-changed=src/backend.rs");
    println!("cargo::rerun-if-changed=src/native_api.rs");
    println!("cargo::rerun-if-changed=src/core_api.rs");
    println!("cargo::rerun-if-changed=native/backend_factory.cpp");
    println!("cargo::rerun-if-changed=native/cw2_qml_api.h");
    println!("cargo::rerun-if-changed=native/cw2_qml_api.cpp");
    watch_dir(&manifest_dir.join("qml"));
    watch_dir(&manifest_dir.join("qml-cw"));

    CxxQtBuilder::new()
        .include_dir(manifest_dir.join("native"))
        .file("src/backend.rs")
        .file("src/native_api.rs")
        .cpp_file("native/backend_factory.cpp")
        .cpp_file("native/cw2_qml_api.h")
        .cpp_file("native/cw2_qml_api.cpp")
        .build();
}

fn watch_dir(dir: &PathBuf) {
    if let Ok(entries) = std::fs::read_dir(dir) {
        for entry in entries.flatten() {
            let path = entry.path();
            if path.is_dir() {
                watch_dir(&path);
            } else {
                println!("cargo::rerun-if-changed={}", path.display());
            }
        }
    }
}
