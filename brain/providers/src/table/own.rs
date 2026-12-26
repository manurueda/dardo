//! Servers that people run themselves, on this computer or on another. None asks
//! for a key unless one sets it.

use super::{NONE, NOT_ENABLED, OLLAMA_KEY, ROW};
use crate::provider::{At, Key, Provider, Speaks, Start};

/// The key of any server of the user's. Whoever has two gives each its own, in
/// `[keys]`.
const ONE_FOR_ALL: Option<Key> = Some(Key {
    id: "openai-compatible",
    of: "OpenAI-compatible",
    variables: &["OPENAI_COMPATIBLE_API_KEY"],
    header: None,
    page: None,
});

const SERVER: Provider = Provider {
    key: ONE_FOR_ALL,
    ..ROW
};

pub const OWN: &[Provider] = &[
    // docs.ollama.com/api/chat. What a model can is in its own list since 0.30.
    Provider {
        id: "ollama",
        name: "Ollama",
        at: At::Own {
            address: "http://localhost:11434/v1",
            start: Start::Command("ollama serve"),
        },
        key: OLLAMA_KEY,
        speaks: Speaks::Ollama,
        list: Some("/api/tags"),
        signs: &["library"],
        ..SERVER
    },
    // lmstudio.ai/docs/developer/openai-compat, and …/rest/list since 0.4
    Provider {
        id: "lmstudio",
        name: "LM Studio",
        at: At::Own {
            address: "http://localhost:1234/v1",
            start: Start::InItsWindow,
        },
        list: Some("/api/v1/models"),
        ..SERVER
    },
    // docs.vllm.ai/en/latest/features/reasoning_outputs.html
    Provider {
        id: "vllm",
        name: "vLLM",
        at: At::Own {
            address: "http://localhost:8000/v1",
            start: Start::Command("vllm serve <model>"),
        },
        thinking: NONE,
        signs: &["vllm"],
        ..SERVER
    },
    // github.com/ggml-org/llama.cpp, tools/server/README.md. An older one listens
    // at 8080.
    Provider {
        id: "llama-cpp",
        also: &["llama.cpp", "llamacpp"],
        name: "llama.cpp",
        at: At::Own {
            address: "http://localhost:9931/v1",
            start: Start::Command("llama-server -m <model> --mmproj <its file for pictures>"),
        },
        thinking: NONE,
        signs: &["llamacpp"],
        ..SERVER
    },
    // docs.litellm.ai/docs/proxy/quick_start. It passes on to whom its owner says,
    // so nothing stays on the computer that it runs on.
    Provider {
        id: "litellm",
        name: "LiteLLM",
        passes_on: true,
        at: At::Own {
            address: "http://localhost:4000",
            start: Start::Command("litellm --model <model>"),
        },
        thinking: NONE,
        ..SERVER
    },
    // docs.jan.ai/desktop/api-server
    Provider {
        id: "jan",
        name: "Jan",
        at: At::Own {
            address: "http://127.0.0.1:1337/v1",
            start: Start::InItsWindow,
        },
        signs: &["llama.cpp", "mlx"],
        ..SERVER
    },
    // localai.io/docs/start/quickstart, and …/api/api-discovery for its list
    Provider {
        id: "localai",
        name: "LocalAI",
        at: At::Own {
            address: "http://localhost:8080/v1",
            start: Start::Command("local-ai"),
        },
        list: Some("/v1/models/capabilities"),
        ..SERVER
    },
    // docs.docker.com/ai/model-runner/api-reference
    Provider {
        id: "docker",
        name: "Docker Model Runner",
        at: At::Own {
            address: "http://localhost:12434/engines/v1",
            start: Start::Command("docker desktop enable model-runner --tcp 12434"),
        },
        ..SERVER
    },
    // github.com/Blaizzy/mlx-vlm. It does not think unless one asks for it.
    Provider {
        id: "mlx-vlm",
        also: &["mlx"],
        name: "MLX-VLM",
        at: At::Own {
            address: "http://localhost:8080/v1",
            start: Start::Command("mlx_vlm.server --port 8080"),
        },
        ..SERVER
    },
    // lemonade-server.ai/docs/api/openai
    Provider {
        id: "lemonade",
        name: "Lemonade",
        at: At::Own {
            address: "http://localhost:13305/v1",
            start: Start::InItsWindow,
        },
        thinking: NOT_ENABLED,
        ..SERVER
    },
    // Any other that speaks Chat Completions.
    Provider {
        id: "openai-compatible",
        name: "OpenAI-compatible",
        at: At::Own {
            address: "http://localhost:8000/v1",
            start: Start::Unknown,
        },
        ..SERVER
    },
];
