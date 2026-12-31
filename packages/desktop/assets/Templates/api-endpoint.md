---
title: {{title}}
created: {{date}}
version: v1
status: stable
aliases: []
tags:
  - api
  - engineering
  - reference
---

# {{title}}

> [!NOTE]
> Complete API contract reference including authentication, parameters, payload examples, and error codes.

## Endpoint Overview
| Property | Value |
|---|---|
| **Method** | `POST` |
| **Path** | `/api/v1/resources` |
| **Authentication** | Bearer Token (`Authorization: Bearer <token>`) |
| **Content-Type** | `application/json` |
| **Rate Limit** | 100 requests / minute |

## Request Parameters
| Field | Type | Required | Default | Description |
|---|---|---|---|---|
| `name` | `string` | Yes | - | Human-readable resource display name |
| `status` | `string` | No | `"active"` | Initial lifecycle state (`active` \| `draft`) |
| `tags` | `string[]` | No | `[]` | Optional classification labels |

## Request Example
```json
{
  "name": "Knowledge Base Sync",
  "status": "active",
  "tags": ["v1", "core"]
}
```

## Response Codes & Payloads
| Status Code | Meaning | Handling |
|---|---|---|
| `200 OK` | Resource created or updated | Parse `id` and `updated_at` |
| `400 Bad Request` | Schema validation failed | Inspect `errors[]` array |
| `401 Unauthorized` | Missing or expired token | Refresh auth credentials |
| `429 Too Many Requests` | Rate limit exceeded | Retry with exponential backoff |

```json
{
  "id": "res_01J9X8K2",
  "status": "active",
  "created_at": "{{date}}T00:00:00Z"
}
```

## Integration Checklist
- [ ] Validate request schema on client
- [ ] Handle `429` retry-after headers
- [e] Link related endpoints in [[API Overview]]
