# AI-assisted contributions

This file expands the AI rules in [CONTRIBUTING.md](CONTRIBUTING.md). The person who opens the pull request is responsible for the code, the tests, and the edge cases, whether a person or a bot wrote it.

## Disclosure

Add `[🤖]` at the end of the **pull request title** when AI wrote part of the change. The marker goes in the PR, never in a commit message:

```text
feat(cli): add --json to the type command [🤖]
```

If a fully automated agent opens the pull request, it must use `[🤖 BOT]` in the PR title instead:

```text
feat(cli): add --json to the type command [🤖 BOT]
```

This applies even when a person triggered the agent.

A maintainer will add the `ai-assisted` label. The label helps reviewers look for the mistakes generated code tends to make, such as ignored formatting rules, hasty fixes, or thinking-out-loud comments like `// Wait, this won't work`.

## Saving tokens with TOON

[TOON](https://toonformat.dev/) is a compact encoding of JSON for model input. It pays off on uniform data, which is most of what an AI tool reads: issue lists, metadata dumps, command output.

```sh
npx @toon-format/cli file.json
gh issue list --json number,title,body | npx @toon-format/cli
```

`npm install -g @toon-format/cli` adds the shorter `toon` command. The encoding is lossless, so the same tool decodes it back to JSON when you need that.

## MCP servers

Ready-to-copy snippets live in [`.agents/mcps`](./.agents/mcps), one directory per server. Nothing loads them automatically; add a server to your own configuration when you need it:

- OpenCode: `opencode.jsonc`, under `mcp.servers`. `opencode mcp add <name> --url <remote-url>` writes the entry.
- Claude Code: `.mcp.json` at the project root, under `mcpServers`. `claude mcp add --transport http <name> --scope project <url>` writes it.
- Antigravity CLI: `.agents/mcp_config.json` for the workspace, or `~/.gemini/config/mcp_config.json` globally, under `mcpServers`.

[`.agents/mcps/README.md`](./.agents/mcps/README.md) has the exact shape for each client. Keep credentials out of committed files: environment variables where the client expands them, and the global config where it does not.

## Bots

Automated agents must disclose that the PR is fully automated by using `[🤖 BOT]` in the title, keep the PR focused, and explain what they ran. Do not send bulk or unreviewed pull requests. Do not paste secrets, private code, or third-party code without a compatible license.
