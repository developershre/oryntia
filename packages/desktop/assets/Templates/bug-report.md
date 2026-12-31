---
title: {{title}}
created: {{date}}
severity: medium
status: open
aliases: []
component: ""
tags:
  - bug
  - engineering
---

# {{title}}

> [!WARNING]
> Include exact reproduction steps, environment details, and logs so the issue can be isolated quickly.

## Environment & Metadata
| Field | Value |
|---|---|
| **Severity** | Critical / High / Medium / Low |
| **Platform / OS** | Windows 11 / Linux / macOS |
| **App Version / Commit** | `main` |
| **Affected Area** | Editor / Graph / Storage / UI |

## Summary
Concise description of what is broken and how it impacts the user.

## Steps to Reproduce
1. Open the application and load a workspace/vault
2. Navigate to the affected view or component
3. Perform the exact action that triggers the bug
4. Observe the resulting state

## Expected vs Actual Behavior
- **Expected:** Clean, predictable behavior without UI glitches or errors
- **Actual:** Error message, incorrect rendering, or unhandled state

## Logs / Stack Trace
```text
Paste relevant console logs, panic backtraces, or error payloads here
```

## Investigation & Fix Checklist
- [x] Triage severity and assign component owner
- [/] Reproduce reliably in local dev environment
- [ ] Identify root cause and affected edge cases
- [ ] Implement minimal, clean fix
- [ ] Add regression test covering the failure mode
- [E] Verify fix in both dark and light themes
