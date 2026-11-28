---
applyTo: "**"
---

# How to Use MCP Tools

## When to invoke this instruction
Load this instruction whenever an agent needs to access external resources: web pages, public APIs, GitHub repositories, or any data not present in the local workspace.

## Routing rule

External data access goes through the MCP Agent when required and available. Promptizer, Prompter, Planner, and Executor do not invoke the MCP Agent automatically. The user mediates the handoff. Promptizer may inspect a supplied page only through tools explicitly available to that agent.

## Request format to MCP Agent

When the user invokes MCP Agent, provide a bounded request containing:
```
MCP Request:
- Operation type: [web search | page content | GitHub file | raw URL fetch]
- Parameters: [search query / URL / repo + path / etc.]
- Expected output format: [JSON | markdown | plain text]
- Why it is needed: [one sentence]
```

## Tool selection rules

| Need | Tool | Notes |
|---|---|---|
| Find public docs, libraries, or references | `mcp_brave_search` | Use specific query with version numbers |
| Read a web page structure and content | `mcp_chrome_devtools_navigate_page` + `mcp_chrome_devtools_take_snapshot` | Always navigate before snapshot |
| Visual screenshot of a web page | `mcp_chrome_devtools_take_screenshot` | Use after navigate, before snapshot |
| Find open-source examples on GitHub | `mcp_github_search_repositories` | Scope query to language and topic |
| Read a specific file from a GitHub repo | `mcp_github_get_file_contents` | Requires repo name + file path |
| Fetch raw content from a URL | `mcp_fetch_url` | Use only when other tools are unavailable |

## Handling MCP failures

If an MCP tool returns an error:
1. Do NOT substitute with fabricated data.
2. Report the failure with the exact error message.
3. Provide one concrete recommendation: retry with different parameters, ask the user to paste content manually, or proceed without the external data.

## Anti-hallucination rule

Never invent the content of an external resource. If the tool fails or returns empty results, the answer is: "External data retrieval failed. [Error]. [Recommendation]."

## Least-Tool Rule

- Request only the operation and data needed for the current task. Prefer concise results and preserve provenance, timestamps, and truncation caveats.
- Do not enable, add, or invoke external tools as a side effect of a narrow task. Treat write-capable operations as requiring explicit authorization.
- The MCP Agent returns evidence only; the requesting human/agent decides what it means and whether to act.
