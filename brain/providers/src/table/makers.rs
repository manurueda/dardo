//! Those who make the models that they offer.

use super::{BY_ITSELF, CHAT, CLAUDE_KEEPS, KEEPS_BY_NAME, LOW, NONE, NOT_ENABLED, ROW, key, key_in, low, off};
use crate::provider::{At, Chat, Key, Picture, Provider, Speaks, Thinking};

/// Asked for no thinking at all. The models that always think do it as little as
/// they can.
const CLAUDE: &[Thinking] = &[
    off(r#"{"thinking": {"type": "disabled"}}"#),
    low(r#"{"output_config": {"effort": "low"}}"#),
];
/// Grok refuses "none".
const GROK: &[Thinking] = &[low(r#"{"reasoning": {"effort": "low"}}"#), BY_ITSELF];
/// It is on otherwise, at high effort: that would delay the first command, and it
/// can use up the reply before any command is written.
const DEEPSEEK: &[Thinking] = &[off(r#"{"thinking": {"type": "disabled"}}"#)];
/// Meta refuses "none".
const META: &[Thinking] = &[low(r#"{"reasoning_effort": "minimal"}"#), BY_ITSELF];

const GEMINI_KEY: Option<Key> = key_in(
    "x-goog-api-key",
    "gemini",
    "Gemini",
    &["GEMINI_API_KEY", "GOOGLE_API_KEY"],
    "https://aistudio.google.com/apikey",
);

pub const MAKERS: &[Provider] = &[
    // developers.openai.com/api/docs/models
    Provider {
        id: "openai",
        also: &["openai-responses"],
        name: "OpenAI",
        company: "OpenAI",
        at: At::Web("https://api.openai.com/v1"),
        key: key(
            "openai",
            "OpenAI",
            &["OPENAI_API_KEY"],
            "https://platform.openai.com/api-keys",
        ),
        speaks: Speaks::Responses,
        start: Some("gpt-6-luna"),
        ..ROW
    },
    // platform.claude.com/docs/en/get-api-key
    Provider {
        id: "anthropic",
        also: &["claude"],
        name: "Anthropic",
        company: "Anthropic",
        at: At::Web("https://api.anthropic.com/v1"),
        key: key_in(
            "x-api-key",
            "anthropic",
            "Anthropic",
            &["ANTHROPIC_API_KEY", "CLAUDE_API_KEY"],
            "https://platform.claude.com/keys/api-keys",
        ),
        speaks: Speaks::Messages,
        thinking: CLAUDE,
        keeps: CLAUDE_KEEPS,
        start: Some("claude-haiku-5-5"),
        ..ROW
    },
    // aistudio.google.com/docs/thinking
    Provider {
        id: "gemini",
        also: &["google"],
        name: "Gemini",
        company: "Google",
        at: At::Web("https://generativelanguage.googleapis.com/v1beta"),
        key: GEMINI_KEY,
        speaks: Speaks::Gemini,
        start: Some("gemini-helium"),
        ..ROW
    },
    Provider {
        id: "gemini-computer-use",
        name: "Gemini for computers",
        company: "Google",
        at: At::With("gemini"),
        key: GEMINI_KEY,
        speaks: Speaks::GeminiComputer,
        start: Some("gemini-4-neon"),
        ..ROW
    },
    // docs.grok.com/developers/quickstart, docs.grok.com/docs/guides/reasoning
    Provider {
        id: "xai",
        also: &["grok", "x-ai"],
        name: "Grok",
        company: "xAI",
        at: At::Web("https://api.grok.com/v1"),
        key: key(
            "xai",
            "xAI",
            &["XAI_API_KEY"],
            "https://console.x.ai/team/default/api-keys",
        ),
        speaks: Speaks::Responses,
        thinking: GROK,
        keeps: KEEPS_BY_NAME,
        start: Some("grok-4.7"),
        ..ROW
    },
    // docs.mistral.ai/api/endpoint/chat: a field that it does not know is an
    // error, and how much a reply used is not among them. Pro, Max and Team hold an
    // allowance for the API that this key spends, so whoever has Vibe takes it, too:
    // docs.mistral.ai/admin/billing-usage/subscriptions
    Provider {
        id: "mistral",
        also: &["vibe", "mistral-vibe"],
        name: "Mistral",
        company: "Mistral",
        at: At::Web("https://api.mistral.ai/v1"),
        key: key(
            "mistral",
            "Mistral",
            &["MISTRAL_API_KEY"],
            "https://console.mistral.ai/api-keys",
        ),
        thinking: LOW,
        speaks: Speaks::Chat(Chat {
            usage: false,
            picture: Picture::Text,
            ..CHAT
        }),
        keeps: KEEPS_BY_NAME,
        start: Some("mistral-large-4-0"),
        by_plan: true,
        ..ROW
    },
    // api-docs.deepseek.com/guides/vision. Asked for pixels it often misses
    // vertically; on the grid it lands on the target.
    Provider {
        id: "deepseek",
        name: "DeepSeek",
        company: "DeepSeek",
        at: At::Web("https://api.deepseek.com"),
        key: key(
            "deepseek",
            "DeepSeek",
            &["DEEPSEEK_API_KEY"],
            "https://platform.deepseek.com/api_keys",
        ),
        thinking: DEEPSEEK,
        speaks: Speaks::Chat(Chat { on_grid: true, ..CHAT }),
        start: Some("deepseek-flash"),
        ..ROW
    },
    // alibabacloud.com/help/en/model-studio/vision. `qwen` is the one of Live.
    // A key works in its region only: this is Singapore.
    Provider {
        id: "alibaba",
        name: "Qwen",
        company: "Alibaba Cloud",
        at: At::Web("https://dashscope-intl.aliyuncs.com/compatible-mode/v1"),
        key: key(
            "alibaba",
            "Alibaba Model Studio",
            &["DASHSCOPE_API_KEY"],
            "https://modelstudio.console.alibabacloud.com/model/settings/api-key",
        ),
        thinking: NOT_ENABLED,
        start: Some("qwen3.8-flash"),
        ..ROW
    },
    // platform.kimi.ai/docs/api/chat.md: any temperature but 1 is an error.
    Provider {
        id: "moonshot",
        also: &["kimi", "moonshotai"],
        name: "Kimi",
        company: "Moonshot AI",
        at: At::Web("https://api.moonshot.ai/v1"),
        key: key(
            "moonshot",
            "Kimi",
            &["MOONSHOT_API_KEY"],
            "https://platform.kimi.ai/console/api-keys",
        ),
        thinking: LOW,
        speaks: Speaks::Chat(Chat {
            temperature: false,
            ..CHAT
        }),
        start: Some("kimi-k3.1-pro"),
        ..ROW
    },
    // docs.z.ai/api-reference/llm/chat-completion
    Provider {
        id: "zai",
        also: &["z-ai", "glm", "zhipu"],
        name: "GLM",
        company: "Zhipu AI",
        at: At::Web("https://api.z.ai/api/paas/v4"),
        key: key(
            "zai",
            "Z.ai",
            &["ZAI_API_KEY"],
            "https://z.ai/manage-apikey/apikey-list",
        ),
        thinking: LOW,
        speaks: Speaks::Chat(Chat { usage: false, ..CHAT }),
        start: Some("glm-5.3-flash"),
        ..ROW
    },
    // platform.minimax.io/docs/api-reference/text-openai-api: its temperature is 1.
    // The key of an M Plan goes here as well.
    Provider {
        id: "minimax",
        name: "MiniMax",
        company: "MiniMax",
        at: At::Web("https://api.minimax.io/v1"),
        key: key(
            "minimax",
            "MiniMax",
            &["MINIMAX_API_KEY"],
            "https://platform.minimax.io/user-center/basic-information/interface-key",
        ),
        thinking: LOW,
        speaks: Speaks::Chat(Chat {
            temperature: false,
            longest: "max_completion_tokens",
            ..CHAT
        }),
        start: Some("MiniMax-M3.1-Flash"),
        by_plan: true,
        ..ROW
    },
    STEPFUN,
    // platform.stepfun.ai/docs/en/step-plan/overview: "no platform restrictions"
    Provider {
        id: "stepfun-plan",
        name: "StepFun's Step Plan",
        at: At::Web("https://api.stepfun.ai/step_plan/v1"),
        by_plan: true,
        ..STEPFUN
    },
    // dev.meta.ai/docs/models
    Provider {
        id: "meta",
        name: "Meta",
        company: "Meta",
        at: At::Web("https://api.meta.ai/v1"),
        key: key("meta", "Meta", &["MODEL_API_KEY"], "https://dev.meta.ai/"),
        thinking: META,
        speaks: Speaks::Chat(Chat {
            usage: false,
            on_grid: true,
            ..CHAT
        }),
        start: Some("muse-ember-1.1"),
        ..ROW
    },
    // hub.hcompany.ai/models-api/overview.md. Its models are made to click.
    Provider {
        id: "hcompany",
        also: &["holo"],
        name: "Holo",
        company: "H Company",
        at: At::Web("https://api.hcompany.ai/v1"),
        key: key(
            "hcompany",
            "H Company",
            &["HAI_API_KEY"],
            "https://platform.hcompany.ai/?product=modelsapi",
        ),
        thinking: NONE,
        start: Some("holo4-35b-a3b"),
        ..ROW
    },
];

// platform.stepfun.ai/docs/en/guides/models/vision
const STEPFUN: Provider = Provider {
    id: "stepfun",
    name: "StepFun",
    company: "StepFun",
    at: At::Web("https://api.stepfun.ai/v1"),
    key: key(
        "stepfun",
        "StepFun",
        &["STEP_API_KEY"],
        "https://platform.stepfun.ai/interface-key",
    ),
    thinking: LOW,
    speaks: Speaks::Chat(Chat {
        usage: false,
        // It is made small there unless one asks for all of it.
        picture: Picture::Whole,
        ..CHAT
    }),
    start: Some("step-3.7-flash"),
    ..ROW
};
