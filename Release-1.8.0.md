# Your Brain 1.8.0

## AI rewrite

A small AI button now appears in the existing file toolbar. Click it to rewrite the focused document, using the other open documents as context. Pending edits are saved first. No additional toolbar row is introduced. Unopened documents are excluded.

The default prompt asks for professional wording, clear Markdown formatting and preservation of all facts, names, numbers, dates, qualifications, links, code samples and technical details. Review the facts before accepting: a prompt cannot guarantee that a model preserves every fact.

The review shows the original and proposal side by side, with rendered preview or raw Markdown. Accept saves only the target and opens its preview. Discard leaves the original unchanged. A one-time prompt/model adjustment can be retried without changing your saved defaults; retries always use the original snapshot. A focused reference is rewritten in its owning thought, which is named in the review.

Accept is one undoable editor transaction. Switch to raw Markdown and press Ctrl+Z to restore the original during the same editor session. Acceptance checks for changed local text and uses the existing revision guard to avoid overwriting remote edits. A failed save restores the original editor text and keeps the proposal available to copy or retry. Empty, truncated or unsuccessful model responses are not offered for acceptance. Discarding a pending request ignores its result; it does not retract data already sent.

## Settings

Open Application Settings → AI rewriting, or configure AI on first use. Enter your OpenRouter API key, choose one of the following models and customize the default prompt:

- google/gemma-4-31b-it:free (default)
- google/gemma-4-26b-a4b-it:free

The key is stored in Windows Credential Manager, stays on this PC and is never returned to the frontend after saving or included in workspace sync. Model and prompt preferences are stored in ai-settings.json beside the database. You can replace or remove the saved key. No paid model is selected automatically.

The focused document and other open panel text are submitted to OpenRouter and its model provider. Requests use the existing app proxy choice, resolved for OpenRouter. Free-model limits or provider availability can cause errors; you can retry or choose the other listed model. Documents exceeding the input limit are rejected without silent truncation. Upstream error bodies are not displayed or logged by the rewrite code.

## Install and validation

Close Your Brain before running Your Brain Setup.exe, or use the portable Your Brain.exe. Both use the existing database. These Windows builds are unsigned. WebView2 is required. No workspace schema change is introduced. Android keeps the same features and now uses the shared 1.8.0 version with a higher version code for in-place updates. GitHub releases contain one ZIP with the Windows installer, portable Windows package and signed Android ARM64 APK, plus instructions and checksums.

55 Rust/Node tests pass; eight existing cloud/environment-dependent tests are skipped. Tests include request construction, exact source/context preservation, free-model allowlisting, settings persistence, malformed/incomplete response rejection and a local HTTP mock. Browser checks with synthetic documents cover generation without mutation, one-time prompts/model selection, rejection, acceptance affecting only the target, one-step Undo, save-failure rollback/retry, masked key setup, focused-reference rewriting, closing during generation and generation errors. Live OpenRouter inference was not exercised without a user-supplied key.

Model and API references checked during development:
- https://openrouter.ai/api/v1/models
- https://openrouter.ai/docs/faq
