---
title: {{title}}
created: {{date}}
version: v1.0.0
release_manager: ""
status: preparing
aliases: []
tags:
  - release
  - engineering
  - runbook
---

# {{title}}

> [!IMPORTANT]
> Complete every pre-flight and verification gate before tagging a `-Stable` release.

## Release Overview
| Property | Value |
|---|---|
| **Target Version** | `v1.0.0-Stable` |
| **Release Date** | {{date}} |
| **Release Manager** | @owner |
| **Platforms** | Windows (`.exe`/`.msi`), Linux (`.deb`, `.rpm`, `.AppImage`) |

## 1. Pre-Flight Verification
- [x] Freeze feature branch and confirm changelog entries
- [/] Run full workspace check (`cargo check --all-targets`)
- [ ] Run automated test suite (`cargo test --workspace`)
- [!] Verify `Cargo.toml` version matches git tag
- [e] Review `RELEASE.md` and update release notes

## 2. Build & Artifact Matrix
| Platform | Package Format | Build Status | Smoke Tested |
|---|---|---|---|
| Windows x64 | Installer (`.exe` / `.msi`) | Pending | - [ ] |
| Linux x64 | `.deb` | Pending | - [ ] |
| Linux x64 | `.rpm` | Pending | - [ ] |
| Linux x64 | `.AppImage` | Pending | - [ ] |

## 3. Rollout & Rollback Plan
- [ ] Tag release and monitor CI workflow completion
- [ ] Verify downloadable artifacts and checksums
- [?] Any breaking schema migrations requiring user backup notice?
- [-] Skip deprecated legacy installer target

## 4. Post-Release Monitoring
- [ ] Monitor issue tracker for 24h post-release regressions
- [E] Announce release in team & community channels
