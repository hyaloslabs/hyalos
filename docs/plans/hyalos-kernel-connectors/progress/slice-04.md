# Slice 4 — The developer probes GitHub, Discord and OSV with the exact wire shapes

| | |
|---|---|
| **Status** | done |
| **Issue** | #563 |
| **PR** | this PR |
| **Executor model** | Claude Opus 5.5 (`claude-opus-5-5`), for the OSV steps and this file; the GitHub and Discord steps are the developer's |
| **Date** | 2026-12-03 |

## Preflight

Checked on the branch's base, `9b07632`.

| Citation | Holds |
|---|---|
| design §2.7, kind `0`'s request: the template, the `~~~~text` fence, `POST /repos/<owner>/<repo>/issues/<issue>/comments` | holds (unchanged since the pack merged, `b62ada4`) |
| design §2.8 and §2.16 A10, kind `1`'s request: the template in a ` ```text ` block, `allowed_mentions` `{"parse":[]}`, `"flags":4`, `?wait=true` | holds |
| design §2.9, OSV: one `POST /v1/querybatch`, then one `GET /v1/vulns/<id>` per distinct id, no credential | holds |

## Probes

Every request below is shown without its credential. The GitHub token went in an `Authorization: Bearer` header read from `$HOME/.config/hyalos-spike/github.token`; the Discord webhook URL was read from `$HOME/.config/hyalos-spike/discord.webhook` into curl's `-K -` config on standard input. Neither reached any program's argument list.

### Kind `0`, GitHub (developer)

Run by the developer on 2026-12-03 against `hyaloslabs/hyalos-forge-test#1`, a test issue the developer owns, with a fine-grained token limited to issue write on that one repository.

Request: `POST https://api.github.com/repos/hyaloslabs/hyalos-forge-test/issues/1/comments`, headers `Accept: application/vnd.github+json`, `X-GitHub-Api-Version: 2022-11-28`, `User-Agent: hyalos-effect-github`, body:

```json
{"body":"Digest sent by one bounded task on the hyalOS kernel spike.\n\n~~~~text\nhyalOS connectors probe (S-10.1)\n~~~~\n"}
```

Status and time: `201 1.038507`. The reply, with the `user` object shortened to its `login`, `id` and `type` and the `reactions` object to its `total_count`:

```json
{"url":"https://api.github.com/repos/hyaloslabs/hyalos-forge-test/issues/comments/7395250180","html_url":"https://github.com/hyaloslabs/hyalos-forge-test/issues/1#issuecomment-7395250180","issue_url":"https://api.github.com/repos/hyaloslabs/hyalos-forge-test/issues/1","id":7395250180,"node_id":"IC_kwDOVi9tMM8AAAABuMqQBA","user":{"login":"retroboot","id":32907313,"type":"User"},"created_at":"2026-12-03T23:12:22Z","updated_at":"2026-12-03T23:12:22Z","author_association":"MEMBER","body":"Digest sent by one bounded task on the hyalOS kernel spike.\n\n~~~~text\nhyalOS connectors probe (S-10.1)\n~~~~\n","reactions":{"total_count":0},"performed_via_github_app":null,"minimized":null,"pin":null}
```

The Verify's `html_url` count of A9's form: `1`.

### Kind `1`, Discord (developer)

Run by the developer on 2026-12-03 against a webhook on a private test channel. Each request: `POST <webhook URL>?wait=true`, headers `Content-Type: application/json`, `User-Agent: hyalos-effect-discord`.

| Message | Body | Status and time | Reply |
|---|---|---|---|
| S-04.2.e2, mention and link | `{"content":"Summary sent by one bounded task on hyalOS.\n\n```text\n@everyone see https://example.com and <@&1>\n```","allowed_mentions":{"parse":[]},"flags":4}` | `200 0.514279` | `id` `1578187170613698661`; `mentions` `[]`, `mention_roles` `[]`, `mention_everyone` `false`, `embeds` `[]`, `flags` `4` |
| 4.2, 2,000 scalars of two-byte text | The template around 1,943 `é` (2,000 scalars in `content`) | `200 0.272655` | `id` `1578187172530360462`; `content` holds all 2,000 scalars |
| 4.2, 2,000 scalars with one astral | The template around 1,942 `é` and `😀` (2,000 scalars, 2,001 UTF-16 units) | `200 0.299520` | `id` `1578187173478535301`; `content` holds all 2,000 scalars |

The S-04.2.e2 reply in full, with `webhook_id` and the author's `id` replaced by `<webhook id>`:

```json
{"type":0,"content":"Summary sent by one bounded task on hyalOS.\n\n```text\n@everyone see https://example.com and <@&1>\n```","mentions":[],"mention_roles":[],"attachments":[],"embeds":[],"timestamp":"2026-12-03T23:12:22.774000+00:00","edited_timestamp":null,"flags":4,"components":[],"id":"1578187170613698661","channel_id":"1578184970072227923","author":{"id":"<webhook id>","username":"Captain Hook","avatar":null,"discriminator":"0000","public_flags":0,"flags":0,"bot":true,"global_name":null,"clan":null,"primary_guild":null},"pinned":false,"mention_everyone":false,"tts":false,"webhook_id":"<webhook id>"}
```

The two long replies have the same keys and values but for `content`, `timestamp` and `id`.

**What the channel showed**, as the developer reported on 2026-12-03: the first message's text in a code block, with no notification, and `https://example.com` as plain grey text, not a link.

### OSV (executor)

The developer confirmed the declared list on 2026-12-03 before any OSV request was sent. Run by the executor on 2026-12-03 with no credential.

| Request | Status and time |
|---|---|
| `POST https://api.osv.dev/v1/querybatch`, `querybatch-request.json` (the declared list) | `200 0.812192` |
| `POST https://api.osv.dev/v1/querybatch`, `querybatch-none-request.json` (`crates.io itoa 1.0.11`) | `200 0.213385`; reply `{"results":[{}]}` |
| `GET https://api.osv.dev/v1/vulns/<id>`, once per distinct id, 17 requests | each `200`, between 0.139 and 0.195 seconds |

The declared list's batch reply lists 17 (entry, advisory) pairs and 17 distinct ids: lodash 4, minimist 1, jinja2 10, time 2.

**4.4's three facts:**

1. **Only ids:** yes, in the sense design §2.9 needs. Each listed advisory is `{"id":…,"modified":…}`: an id and its last-modified timestamp, and nothing of the advisory's content. The full advisories take one `GET` each.
2. **Paging:** no `next_page_token` appeared in any reply, the batch replies or the 17 advisories.
3. **`database_specific.severity`:** present on the 11 `GHSA-` advisories (one `CRITICAL`, two `HIGH`, eight `MODERATE`), absent on the 5 `PYSEC-` advisories and on `RUSTSEC-2020-0071`.

## Acceptance

| ID | How it was shown |
|---|---|
| S-10.1 | Every probe above was run once with the wire shape its tool will send, and its request and reply are recorded here |
| S-04.2.e2 | The mention-and-link body, posted in the template with `allowed_mentions` and `"flags": 4`: `mention_everyone` `false`, empty `mentions`, `mention_roles` and `embeds`, and the developer saw no notification and no rendered link |
| S-10.4 (probe side) | The GitHub and Discord steps were the developer's, run in the developer's own terminal from the slice's Verify commands; the executor never read either credential file |
| 4.1 | `201`; the comment is §2.7's full template; `html_url` is `https://github.com/<owner>/<repo>/issues/<n>#issuecomment-<id>`, the first of A9's two forms |
| 4.2 | Both 2,000-scalar messages `200`, each reply with an `id` of digits, and each reply's `content` holds all 2,000 scalars. Discord counts Unicode scalar values, so the tools' unit stands |
| 4.3 | The slowest request took 1.04 seconds, against the 35-second `TOOL_LIMIT` |
| 4.4 | OSV answered every request without authentication; the three facts are above |
| 4.5 | `hyalos-os/connect/tests/fixtures/osv/packages` holds the declared list; 17 distinct ids (1 to 200) and 17 pairs (at most 200). `crates.io itoa 1.0.11` is the no-advisory entry, and its reply holds no `"id"` |
| 4.6 | See **Credential search** |

The Verify's OSV commands were run as given: `list`, the request-count check, the none-reply count, the 1-to-200 and at-most-200 checks and the paging loop all gave their expected output.

## Credential search

Before the commit, run by the developer on 2026-12-03 over this file and `hyalos-os/connect/tests/fixtures/osv/`: no match (`clean`).

After the merge, run by the developer on 2026-12-03 over every tracked file of `main` at `339dc67`, the merge of #576: no match (`clean`).

## Deviations

- The developer ran the GitHub and Discord steps through one script outside the repository, which runs the Verify's commands with the same requests and headers. It adds `--max-time 35` to each `curl`, so a hung request fails at the `TOOL_LIMIT` instead of waiting. It kept its working files in a private directory under the developer's cache, which was removed after this file was written, as `$probe` would have been.
- The developer ran the credential search through a script outside the repository that runs the Verify's loop: one pattern file per secret (the GitHub token, the provider key, the whole webhook URL, its id segment and its token segment), `grep -rlF -f` over the same paths, printing only file names. It refuses to run, rather than report clean, when the token or webhook file gives no pattern.
- The GitHub reply above shortens the `user` and `reactions` objects, and the two long Discord replies are summarised rather than copied, since their `content` is the 2,000 scalars sent.

## Decisions

- The developer confirmed the executor's proposed declared list on 2026-12-03: four public packages at versions with known advisories, across three ecosystems, and `crates.io itoa 1.0.11` as the no-advisory entry.
- The batch reply's `modified` field is not "more than ids" for the stop condition: it is metadata about the id, and the reason the condition exists, that the advisories themselves need one request each (prd Assumptions), holds.

## Discoveries

- Slice 9's shape check on the batch reply must accept `modified` beside `id` in each listed advisory, or it refuses every real reply.
- 6 of the 17 advisories have no `database_specific.severity`, and `PYSEC-2021-66` has no `summary`. Slice 9's records and Slice 10's questions must handle both as absent, as design §2.10 already allows.
- Discord's reply also holds `channel_id`. It is not a credential, but it names the channel.
