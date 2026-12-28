//! What crates do not say in their files: whose work they bring along, and who made
//! those that have no license there. The texts are as their makers wrote them.

use crate::crates::Crate;

/// What it is, with its license and the place of its source, and its words.
pub type Text = (&'static str, &'static str);

/// Rust's own library is in every program. What else is in it are crates that Dardo has, too.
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
