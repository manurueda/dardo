//! Servers that people run themselves, on this computer or on another. None asks
//! for a key unless one sets it.

use super::{CHAT, NONE, NOT_ENABLED, OLLAMA_KEY, ROW, off};
use crate::provider::{At, Chat, Key, Provider, Speaks, Thinking};

/// One of them is read, depending on Ollama's version.
pub const OLLAMA: &[Thinking] = &[off(r#"{"reasoning_effort": "none", "think": false}"#)];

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
const UNTHINKING: Speaks = Speaks::Chat(Chat { thinking: NONE, ..CHAT });

pub const OWN: &[Provider] = &[
    // docs.ollama.com/api/openai-compatibility
    Provider {
        id: "ollama",
        name: "Ollama",
        at: At::Own {
            address: "http://localhost:11434/v1",
            start: "ollama serve",
        },
        key: OLLAMA_KEY,
        speaks: Speaks::Chat(Chat {
            thinking: OLLAMA,
            ..CHAT
        }),
        ..SERVER
    },
    // lmstudio.ai/docs/developer/openai-compat
    Provider {
        id: "lmstudio",
        name: "LM Studio",
        at: At::Own {
            address: "http://localhost:1234/v1",
            start: "start the server in LM Studio",
        },
        ..SERVER
    },
    // docs.vllm.ai/en/latest/features/reasoning_outputs.html
    Provider {
        id: "vllm",
        name: "vLLM",
        at: At::Own {
            address: "http://localhost:8000/v1",
            start: "vllm serve <model>",
        },
        speaks: UNTHINKING,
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
            start: "llama-server -m <model> --mmproj <its file for pictures>",
        },
        speaks: UNTHINKING,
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
            start: "litellm --model <model>",
        },
        speaks: UNTHINKING,
        ..SERVER
    },
    // docs.jan.ai/desktop/api-server
    Provider {
        id: "jan",
        name: "Jan",
        at: At::Own {
            address: "http://127.0.0.1:1337/v1",
            start: "start the local API server in Jan",
        },
        ..SERVER
    },
    // localai.io/docs/start/quickstart
    Provider {
        id: "localai",
        name: "LocalAI",
        at: At::Own {
            address: "http://localhost:8080/v1",
            start: "local-ai",
        },
        ..SERVER
    },
    // docs.docker.com/ai/model-runner/api-reference
    Provider {
        id: "docker",
        name: "Docker Model Runner",
        at: At::Own {
            address: "http://localhost:12434/engines/v1",
            start: "docker desktop enable model-runner --tcp 12434",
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
            start: "mlx_vlm.server --port 8080",
        },
        ..SERVER
    },
    // lemonade-server.ai/docs/api/openai
    Provider {
        id: "lemonade",
        name: "Lemonade",
        at: At::Own {
            address: "http://localhost:13305/v1",
            start: "start the Lemonade server",
        },
        speaks: Speaks::Chat(Chat {
            thinking: NOT_ENABLED,
            ..CHAT
        }),
        ..SERVER
    },
    // Any other that speaks Chat Completions.
    Provider {
        id: "openai-compatible",
        name: "OpenAI-compatible",
        at: At::Own {
            address: "http://localhost:8000/v1",
            start: "start your server",
        },
        ..SERVER
    },
];
