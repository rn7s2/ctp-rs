use std::{fs, path::PathBuf};

// CTP native libraries (headers + prebuilt .dll/.lib + .so) are vendored in
// `lib/` at the crate root and shipped inside the crate. They compress to
// ~5.8 MiB, which fits crates.io's package size limit now that macOS (and its
// multi-megabyte frameworks) is no longer supported. Nothing is downloaded at
// build time, so builds work offline.
//
// `lib/` layout:
//   ThostFtdc*.h / error.xml / error.dtd  — CTP headers, used to compile the wrapper
//   thostmduserapi_se.dll / .lib          — Windows 64-bit (runtime dll + import lib)
//   thosttraderapi_se.dll / .lib
//   libthostmduserapi_se.so               — Linux x86_64 (note the `lib` prefix,
//   libthosttraderapi_se.so                 which upstream omits; rustc's `-l` needs it)

fn main() {
    // docs.rs builds in a sandbox: rustdoc only type-checks the crate (the cxx
    // bridge expands on the Rust side; no link step), so we can skip the C++
    // build and the runtime-lib copies entirely.
    if std::env::var_os("DOCS_RS").is_some() {
        return;
    }

    if !cfg!(any(target_os = "windows", target_os = "linux")) {
        panic!("ctp-rs supports Windows and Linux only");
    }

    let lib_dir = PathBuf::from(env!("CARGO_MANIFEST_DIR")).join("lib");

    println!("cargo:rustc-link-search={}", lib_dir.display());
    println!("cargo:rustc-link-lib=thostmduserapi_se");
    println!("cargo:rustc-link-lib=thosttraderapi_se");

    let cpp_files = [
        "wrapper/src/MdApi.cpp",
        "wrapper/src/TraderApi.cpp",
        "wrapper/src/CMdSpi.cpp",
        "wrapper/src/CTraderSpi.cpp",
        "wrapper/src/Converter.cpp",
    ];
    let wrapper_files = [
        "wrapper/include/Converter.h",
        "wrapper/include/CMdSpi.h",
        "wrapper/include/CTraderSpi.h",
        "wrapper/include/MdApi.h",
        "wrapper/include/TraderApi.h",
        "wrapper/src/Converter.cpp",
        "wrapper/src/CMdSpi.cpp",
        "wrapper/src/CTraderSpi.cpp",
        "wrapper/src/MdApi.cpp",
        "wrapper/src/TraderApi.cpp",
    ];

    let mut build = cxx_build::bridges(["src/lib.rs"]);
    // CTP headers live alongside the prebuilt libraries in `lib/`. Wrapper
    // headers include them as plain `<ThostFtdc*.h>`.
    build.include(&lib_dir);
    build
        .define("CXX_RS", None)
        .flag_if_supported("/EHsc")
        .flag_if_supported("/std:c++20")
        .flag_if_supported("/utf-8")
        .flag_if_supported("/w")
        .flag_if_supported("-std=c++20")
        .flag_if_supported("-w");
    build.files(cpp_files).compile("ctp_rs");

    println!("cargo:rerun-if-changed=src/lib.rs");
    for file in wrapper_files.iter() {
        println!("cargo:rerun-if-changed={}", file);
    }
    println!("cargo:rerun-if-changed={}", lib_dir.display());

    // Per-profile target directory (e.g. target/debug/) — where executables
    // land and where the CTP dyloaders look for sibling .dll/.so. OUT_DIR is
    // `<profile dir>/build/<pkg>/out`, so instead of counting `pop()`s (which
    // differs between a path-dependency build and a registry build) we walk up
    // until we reach the directory named after the active profile.
    let profile = std::env::var("PROFILE").unwrap();
    let mut target_dir = PathBuf::from(std::env::var("OUT_DIR").unwrap());
    while target_dir
        .file_name()
        .is_some_and(|name| name != profile.as_str())
    {
        target_dir.pop();
    }

    let runtime_libs = if cfg!(target_os = "windows") {
        ["thostmduserapi_se.dll", "thosttraderapi_se.dll"]
    } else {
        ["libthostmduserapi_se.so", "libthosttraderapi_se.so"]
    };

    for lib in runtime_libs {
        fs::copy(lib_dir.join(lib), target_dir.join(lib))
            .unwrap_or_else(|e| panic!("Copy {} failed: {}", lib, e));
    }
}
