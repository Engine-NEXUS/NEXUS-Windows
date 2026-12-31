# 303: Any AI service can do the thinking

Status 2026-12-28: built and tested with stand-in services. No real key of a paid service was used. Not in the daily copy, nothing committed.

NEXUS is open source, so everybody should be able to use the AI service they already have. Three jobs, three choices:

| Job | Who does it |
|---|---|
| Hearing | Groq, or this computer (unchanged) |
| Seeing the screen and pictures | Gemini (unchanged) |
| Thinking: answering questions, deciding | **the service the user chooses**; until then the free ones in turn, as before |

## What was wrong

- Settings, API Keys already had a "Primary reasoning brain" with ten services. **It did nothing.** The choice was never saved, no Rust code read it, and
  saving a key for Claude, DeepSeek, Grok, Mistral or OpenRouter failed with "unknown service". The page hid that error.
- Its model names were old; some no longer exist.
- `read_api_key` read Groq's field for every service it did not know, so another service could show Groq's key as its own.

## What changed

- **`thinker.rs`: one table of services.** Groq, Gemini, Cerebras, Claude, OpenAI (GPT, Codex), Grok (xAI), Muse Spark (Meta), DeepSeek, GLM (Z.ai), Mistral,
  OpenRouter, Ollama on this computer, and "Another service" with its own address. A new one is one row.
- The chosen service is asked first. If it refuses, has no credit or is slow, the free services answer, then the NEXUS server. A refusal is remembered, so
  the next question does not wait for it.
- Claude has its own format and gets little thinking for spoken answers, medium for work in the background.
- **A service that does not know a field** is asked once more with only the basic fields, and that is remembered. This is what makes "any service" work.
- Thoughts that a model writes between `<think>` marks are never spoken.
- A key and the questions go only to an `https` address, or to a program on this computer.
- **The page is real now.** It shows who hears, sees and thinks, saves the choice, shows errors, suggests the models a key can use, and has a test
  that asks one short question: only that shows an empty account or a wrong model name.
- Six places said "no key" although a key for another service was there.

## Tested

- Rust: order of services, fallback, an empty account, an unknown field, streamed and whole answers, addresses, cut-up thoughts (with a server in the test).
- The addresses of the eight online services, with an invalid value instead of a key: all exist and refuse it. This found that xAI reports a wrong key
  as error 400; NEXUS now understands that.

**Live in the separate test copy**, with a stand-in service on the same computer: chosen in the real settings, model list read, test button answered; two
questions went to it and its streamed answer was spoken (first words after 0.09 and 0.19 s). With that service switched off, NEXUS's own server answered
after 2.7 s. An address without `https` was refused. A wrong Claude key was refused by Anthropic and not saved. A wrong Grok key was
still saved in that run; the fix for it is covered by a test and was not run live again.

## Not tested

- **An answer from a real Claude, GPT, Grok, Muse Spark, DeepSeek, GLM or Mistral.** The first user with a key should press "Test" on the page.
- How fast they are. The 2.5 s before a free service is asked as well is a guess.
- Meta's service may not be open in every country. Mistral's model name comes from OpenRouter's public list.

## Good to know

- A Claude, ChatGPT or Codex subscription is not an API key.
- Groq (hearing) and Grok (xAI) are two companies.
- Settings: `activeAiProvider`, `aiModels`, `aiBaseUrls`. Keys are in the Windows Credential Manager.
- Pull request analysis on the server keeps its own key.
