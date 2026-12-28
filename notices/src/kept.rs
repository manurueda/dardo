//! What crates do not say in their files: whose work they bring along, and who made
//! those that have no license there. The texts are as their makers wrote them, but those
//! on Eigen, on the runtime of Visual C++ and on the speech models, which are ours.

use crate::crates::Crate;

/// What it is, with its license and the place of its source, and its words.
pub type Text = (&'static str, &'static str);

/// Rust's own library is in every program, with these crates. It has adler2, cfg-if, hashbrown, libc, memchr and
/// miniz_oxide, too: those Dardo has anyway.
pub const RUST: &[Text] = &[
    (
        "Rust's own library (MIT OR Apache-2.0) https://github.com/rust-lang/rust",
        include_str!("../texts/rust.txt"),
    ),
    (
        "In Rust's own library: compiler-builtins (MIT AND Apache-2.0 WITH LLVM-exception) https://github.com/rust-lang/compiler-builtins",
        include_str!("../texts/compiler-builtins.txt"),
    ),
    (
        "In Rust's own library: rustc-demangle (MIT OR Apache-2.0) https://github.com/rust-lang/rustc-demangle",
        include_str!("../texts/rustc-demangle.txt"),
    ),
    (
        "In Rust's own library: addr2line (MIT OR Apache-2.0) https://github.com/gimli-rs/addr2line",
        include_str!("../texts/addr2line.txt"),
    ),
    (
        "In Rust's own library: gimli (MIT OR Apache-2.0) https://github.com/gimli-rs/gimli",
        include_str!("../texts/gimli.txt"),
    ),
    (
        "In Rust's own library: object (MIT OR Apache-2.0) https://github.com/gimli-rs/object",
        include_str!("../texts/object.txt"),
    ),
];

/// In the folder of the program for Windows: `windows/packaging/build-program.ps1` puts them there.
const RUNTIME: Text = (
    "Beside dardo.exe: the runtime of Visual C++ (the terms of Microsoft) https://aka.ms/VisualStudioLicenses",
    include_str!("../texts/visual-cpp.txt"),
);

/// What lies beside the program that Cargo builds with these words.
pub fn beside(built: &[String]) -> Option<&'static Text> {
    built.iter().any(|word| word == "dardo-windows").then_some(&RUNTIME)
}

/// Others in a crate: its name, the version that somebody looked into, and what they are.
const INSIDE: &[(&str, &str, &[Text])] = &[
    (
        "jpeg-encoder",
        "0.6.1",
        &[(
            "In jpeg-encoder: work of the Independent JPEG Group (IJG) https://ijg.org",
            "This software is based in part on the work of the Independent JPEG Group.",
        )],
    ),
    // It compiles functions out of the headers of PipeWire.
    (
        "libspa-sys",
        "0.9.2",
        &[(
            "In libspa-sys: PipeWire (MIT) https://gitlab.freedesktop.org/pipewire/pipewire",
            include_str!("../texts/pipewire.txt"),
        )],
    ),
    // It fetches ONNX Runtime, built by pykeio. Which one, its build/download/dist.tsv says, and who is in it,
    // ThirdPartyNotices.txt of ONNX Runtime and its cmake/deps.txt: FP16 and utf8_range are only there. Left out of the
    // first are google/benchmark, mpi4py and msgpack-python, with the mails of fifty people: no program has those three.
    (
        "ort-sys",
        "2.0.0-rc.15",
        &[
            (
                "In ort-sys: ONNX Runtime 1.31.0 (MIT) https://github.com/microsoft/onnxruntime",
                include_str!("../texts/onnxruntime.txt"),
            ),
            (
                "In ONNX Runtime: Eigen (MPL-2.0) https://gitlab.com/libeigen/eigen",
                include_str!("../texts/eigen.txt"),
            ),
            (
                "In ONNX Runtime: FP16 (MIT) https://github.com/Maratyszcza/FP16",
                include_str!("../texts/fp16.txt"),
            ),
            (
                "In ONNX Runtime: utf8_range (MIT) https://github.com/protocolbuffers/utf8_range",
                include_str!("../texts/utf8_range.txt"),
            ),
            (
                "In ONNX Runtime: others, as Microsoft names them. Not all of them are in the build that Dardo has",
                include_str!("../texts/onnxruntime-others.txt"),
            ),
            // It runs them, so whoever has it can fetch them.
            (
                "Not in the package: the speech models that Dardo fetches",
                include_str!("../texts/models.txt"),
            ),
        ],
    ),
];

/// These bring a library, too, and somebody looked into them: what is in it their own files say, or it is not in the
/// program.
const LOOKED_INTO: [&str; 3] = ["aws-lc-rs", "aws-lc-sys", "pipewire-sys"];

/// For the crates of a repository that have no license in their files.
const REPOSITORIES: &[(&str, &[&str])] = &[
    (
        "https://github.com/madsmtm/objc2",
        &[include_str!("../texts/objc2.txt"), include_str!("../texts/objc.txt")],
    ),
    (
        "https://github.com/rust-bakery/cookie-factory",
        &[include_str!("../texts/cookie-factory.txt")],
    ),
];

/// Who else is in this crate. Another version can have others, and a new library anybody: then somebody has to look first.
pub fn inside(
    Crate {
        name, version, links, ..
    }: &Crate,
) -> Result<&'static [Text], String> {
    match INSIDE.iter().find(|(known, ..)| known == name) {
        Some((_, known, texts)) if *known == version => Ok(texts),
        Some((_, known, _)) => Err(format!(
            "notices/src/kept.rs says who is in {name} {known}, and this is {version}: look who is in it now"
        )),
        None if *links && !LOOKED_INTO.contains(&name.as_str()) => Err(format!(
            "{name} brings a library: look whose it is, and say so in notices/src/kept.rs"
        )),
        None => Ok(&[]),
    }
}

pub fn from(repository: &str) -> Option<&'static [&'static str]> {
    REPOSITORIES
        .iter()
        .find(|(known, _)| *known == repository)
        .map(|(_, texts)| *texts)
}

#[cfg(test)]
mod tests {
    use std::fs;

    /// Somebody held what is in the library of this Rust against `RUST`.
    const LOOKED_INTO_RUST: &str = "1.96.1";

    #[test]
    fn somebody_looked_into_the_library_of_this_rust() {
        let workflows = fs::read_dir(concat!(env!("CARGO_MANIFEST_DIR"), "/../.github/workflows")).unwrap();
        let workflows: Vec<_> = workflows
            .map(|one| fs::read_to_string(one.unwrap().path()).unwrap())
            .collect();
        let words = workflows.iter().flat_map(|one| one.split_whitespace());
        let words = words.map(|word| word.trim_matches(['"', '\'']));
        // Not the `1.` of a list.
        let is_one = |word: &&str| {
            word.strip_prefix("1.")
                .is_some_and(|more| more.starts_with(char::is_numeric))
        };
        let versions: Vec<_> = words.filter(is_one).collect();
        assert!(!versions.is_empty(), "no workflow says any more which Rust it takes");
        for version in versions {
            assert_eq!(
                version, LOOKED_INTO_RUST,
                "Rust {version} can have crates in its library that {LOOKED_INTO_RUST} had not. Compare its list, \
                 https://github.com/rust-lang/rust/blob/{version}/library/Cargo.lock, with the one of \
                 {LOOKED_INTO_RUST}: a new one that gets into a program belongs in RUST of notices/src/kept.rs. \
                 Then say {version} here"
            );
        }
    }

    #[test]
    fn every_file_beside_the_program_for_windows_is_named() {
        let beside = |built: &str| super::beside(&built.split(' ').map(String::from).collect::<Vec<_>>());
        let (_, text) = beside("-p dardo-windows --target x86_64-pc-windows-msvc").unwrap();
        let script = include_str!("../../windows/packaging/build-program.ps1");
        let copied = script
            .lines()
            .find_map(|line| line.strip_prefix("$Runtime = "))
            .unwrap();
        for file in copied.split(", ").chain(["onnxruntime.dll"]) {
            assert!(text.contains(file.trim_matches('"')), "{file}");
        }
        for other in ["-p dardo-linux --features pipewire", "-p dardo-mac"] {
            assert_eq!(beside(other), None, "{other}");
        }
    }

    #[test]
    fn every_speech_model_is_named() {
        let catalog = include_str!("../../brain/speech/src/on_device/catalog.rs");
        let from: Vec<_> = catalog
            .lines()
            .filter_map(|line| line.trim().strip_prefix("repo: "))
            .collect();
        assert!(!from.is_empty());
        for one in from {
            let page = format!("https://huggingface.co/{}\n", one.trim_matches(['"', ',']));
            assert!(include_str!("../texts/models.txt").contains(&page), "{page}");
        }
    }
}
