# AI Kit Channel Map — the zoomed-out marketing landscape (2026-12-11)

**Status: RESEARCH ONLY. Nothing has been posted, submitted, joined, or
registered anywhere as a result of this document.** It is the wide map
around `PLAYBOOK.md`, which covers four channels in depth (Hacker News,
r/rust, r/WebAssembly, dev.to). Those four are **not** re-researched
here; this document references their findings and maps everything else.

Tony's directive (2026-12-11 16:31 CT): research the marketing channels
thoroughly, and *tinh tế* — with finesse — from AI Kit's own standpoint.

## 0. AI Kit's standpoint (the constraints every score below assumes)

- **Tiny team, agent-assisted, near-zero budget.** Any channel whose
  real cost is "a person posting daily forever" is scored down on
  effort no matter how big its reach is.
- **The only asset is technical credibility.** Everything AI Kit can
  show is measured: a bake-off with byte counts, a shadow-map
  workaround, 42 sections of benchmark data in compare.html, an
  embedded database that queries a fly brain in the browser. Channels
  that reward *artifacts with numbers* fit; channels that reward
  *announcements* don't.
- **Baseline is zero.** Measured 2026-12-11: flagship repo 0 stars,
  0 views. There is no audience to "activate" — every channel below is
  a cold start, and any playbook that assumes an existing following
  (most launch advice) is discounted accordingly.
- **Vietnamese company, global dev audience, one home-turf edge:**
  native Vietnamese, in Vietnamese rooms no English-language competitor
  can enter (§9 — with the strongest single piece of reach evidence in
  this whole document).
- **Three public faces, three different buyers:** NEBULA (a demo /
  proof-of-craft — its "buyer" is reputation), rulite/rul-sqlite (a
  developer tool — its buyer is a Rust/AI engineer), AI Kit Studio (a
  product — its buyer is a founder/operator). A channel is only "fit"
  for the face(s) named in its entry.

### Scoring rubric (used in every entry and the summary table)

| Dimension | Weight | What it means |
|---|---|---|
| Reach | 25 | Realistic audience *for us*, with evidence where findable |
| Fit for AI Kit | 25 | Does this room want what our three faces actually are? |
| Finesse-safety | 20 | Can an unknown small company show up here without looking like spam — is there a sanctioned door? |
| Effort-inverse | 15 | 15 = an afternoon, once. 0 = a second job. |
| Compounding | 15 | Does the work keep paying after we stop (search, archives, registries, credentials)? |

---

## 1. The finesse principles (they recurred in every channel's rules)

These are not our inventions; each one is written down in at least two
of the communities researched, in their own words.

1. **Every room has a sanctioned door — use the door, never the
   window.** A PR to the newsletter repo, a submission form, a
   `#showcase` channel, a weekly megathread, a CFP, a registry CLI.
   Every channel below names its door. If a channel has no door for
   people like us, it is scored down or listed under Never, no matter
   how big it is.
2. **The currency is a measured artifact, not an announcement.**
   Newsletters, Lobsters, r/rust, Console — all of them say the same
   thing in different words: bring a write-up with numbers, a working
   demo, a reproducible benchmark. "We shipped X" is not content
   anywhere that matters.
3. **The account is a person, not a logo.** Rooms that decide our fate
   (HN, Reddit, Lobsters, Discord, Mastodon) are person-shaped.
   Company-shaped accounts are only correct where the platform itself
   is company-shaped (registries, Product Hunt, crates.io).
4. **Never ask for the vote, the star, or the upvote — anywhere.**
   Ask for one specific technical opinion instead. Vote coordination
   is the one behaviour that is banned in *every* rulebook read,
   including Product Hunt's.
5. **Agents prepare fact sheets; humans write the words.** HN bans
   generated text outright; r/rust removes it at moderator discretion;
   Mastodon/Bluesky culture detects it socially. This is already the
   PLAYBOOK rule for HN/Reddit; this map extends it to *all*
   person-shaped rooms.
6. **One room, one native format — never the same text twice.** The
   identical-text cross-post is the most recognisable spam tell across
   Reddit, Lemmy, and Discord alike.
7. **Participation is the budget that buys the occasional post.**
   Reddit's sitewide guideline ≈10% self-promo; Lobsters' rule of
   thumb <25% of stories *and comments* in a year. Both are the same
   principle at different strictness.
8. **Disclose authorship in the first line, always.** Every community
   that tolerates self-posts tolerates them *because* the author says
   "I made this" up front.
9. **Timing is a finesse variable, not a growth hack.** Stagger
   community posts by days (PLAYBOOK); concentrate only the channels
   we own or that are machine-read (registries, our own repo, our own
   site) into shared windows.
10. **Leave every room better than we found it.** The macroquad gap
    issues (#1092/#1093) are the template: a precise, verified bug
    report to an upstream project is marketing that never looks like
    marketing, and it compounds into maintainer goodwill — the one
    currency every other channel on this map accepts.

---

## 2. GitHub itself — the platform is the channel

**Score: Reach 18 · Fit 25 · Finesse-safety 20 · Effort-inv 13 ·
Compounding 15 → 91**

GitHub is not where our repos happen to live; for a dev-tools company
it is the largest discovery surface we will ever get for free, and the
only one where showing up *is* the work.

- **Search & topics.** GitHub search and topic pages are how the
  registries in §3 find us (Glama auto-indexes from topics) and how
  developers browse. Cost: one careful pass — topics on every public
  repo (`rust`, `webassembly`, `macroquad`, `mcp`,
  `model-context-protocol`, …), a one-line description that states a
  fact, a social-preview image. This is a prerequisite for half the
  channels in this document, not a separate project.
- **README as landing page.** Already rebuilt for nebula-wasm
  (2026-12-11). The same treatment is owed to rul-sqlite: first screen
  = what it is, a number, a 30-second try-it. Every channel in this
  map eventually lands a human on a README.
- **Trending.** GitHub's own description (2013, still the only
  official one): trending weighs *stars, forks, commits, follows and
  pageviews, by recency* — it is a **velocity** ranking, not a totals
  ranking. Observed data (Trendshift records, Nov 2026): the
  all-languages daily list bottoms out around ~26 stars/day; a
  *language* list is far softer — on the Go list, repos ranked with
  single-digit star days. The Rust list is the realistic target: a
  coordinated ~30–60 star day plausibly ranks; ~57 stars ranked #22
  on a comparable language list one day and missed entirely a week
  later, so the bar moves and nothing is guaranteed. **Finesse
  consequence:** Trending cannot be chased directly; it can only be
  *received* as the side-effect of several warm channels pointing at
  the repo inside one 48-hour window (§13 builds one such window per
  quarter out of channels that are already warm — never out of
  bought or begged stars, which GitHub actively filters).
- **Releases as a heartbeat.** Commits and releases are named
  Trending signals and are what "maintained" looks like to every
  curator in §7. A small, real release every 1–2 weeks beats a
  quarterly big-bang — for the algorithm and for humans.
- **Discussions.** Turning on GitHub Discussions gives questions a
  home that isn't an issue, and discussion threads rank in search.
  Zero finesse risk; it is our own property.
- **Being cited by upstream.** The macroquad issues #1092 (depth
  texture) and #1093 (silent clamp) are already filed and are the
  highest-finesse artifacts we own: they put AI Kit's name, with
  evidence, in front of exactly the maintainers and users of our
  stack. A merged upstream PR later (Tony has held this for
  maintainer response — correct call) is worth more than any post.
  The same pattern applies to rulite's neighbours (miniquad,
  sqlite-vec/DuckDB comparison issues from the #9/#53 line).
- **Sponsoring.** GitHub Sponsors in the *outbound* direction (small
  sponsorships of macroquad/miniquad-class dependencies) is a real,
  quiet credibility signal in this ecosystem — but it is spend, so it
  is noted here as an option for Tony, not scored as a channel.

### 2b. crates.io + docs.rs (rulite's storefront)

**Score: Reach 10 · Fit 23 · Finesse-safety 19 · Effort-inv 11 ·
Compounding 13 → 76**

Publishing the rulite crates to crates.io is what turns "a GitHub
repo" into "a Rust library": a docs.rs page (search-indexed,
permanent), a lib.rs listing, download counts as public social proof,
and eligibility for This Week in Rust's *Crate of the Week* (nominated
in the users.rust-lang.org thread — a door, §7.1). The finesse note:
crates are forever — publish under names and versions we'd defend,
with the README's first paragraph written for a reader who will never
visit GitHub.

---

## 3. Agent-native channels — the differentiator (MCP registries & AI catalogs)

**Score: Reach 15 · Fit 25 · Finesse-safety 19 · Effort-inv 14 ·
Compounding 13 → 86**

This is the one section of the map where AI Kit is not a late,
unknown entrant but a native. rulite already ships an MCP surface;
AI Kit dogfoods MCP daily. Humans browse the web; **agents browse
registries** — and a listing there is discovered at the moment an
agent (or its user) is actively looking for a capability, which is
the highest-intent discovery that exists.

- **Official MCP Registry** (registry.modelcontextprotocol.io,
  preview since 2025-09-08, API frozen at v0.1). Publishing is a CLI,
  not a committee: `server.json` + `mcp-publisher login github` +
  `mcp-publisher publish`; name under our org namespace
  (`io.github.aikitllc/…` — org publishing requires an org *Owner*
  and a PAT that can read the org role). Gotchas worth knowing before
  the afternoon we do it: `description` is capped at **100
  characters** (enforced server-side, absent from the schema); the
  package must exist first (npm/PyPI/etc.) with the matching `mcpName`
  marker; remote URLs are globally unique and stay claimed even by
  deprecated entries.
- **The downstream is the point.** Glama (~21k servers indexed),
  PulseMCP (~12k), and mcp.directory **import from the official
  registry**; GitHub's own MCP Registry onboards from it (manual
  curation step, needs a public repo + license — we have both);
  VS Code's gallery path starts there too. One publish propagates.
- **What doesn't auto-sync, submit by hand (same afternoon):**
  Smithery (form + GitHub URL; local servers now publish as MCPB
  bundles, hosted ones via URL + verification checklist), mcp.so
  (form, auto-pulls README), and a PR to **punkpeye/awesome-mcp-servers**
  (~90k stars; one line, right category; Glama/PulseMCP crawl it, so
  the PR has secondary reach).
- **Client directories (later, hosted-endpoint tier):** Claude's
  connector directory and the ChatGPT app directory are the XL
  audiences, but both require a hosted remote server with OAuth —
  a product decision, not a marketing task. Listed here so the map
  is complete; tiered Later in §12.
- **Finesse:** registries are the one place self-registration *is*
  the norm — nobody is spammed by a listing. The finesse is in the
  metadata: tool descriptions written as verb+object+constraints,
  an honest README, a server that passes a real
  `initialize`/`tools/list` from an external network, and uptime —
  registries re-scan, and a server down during a re-scan loses its
  verified badge. Our own exact-equality discipline is literally the
  quality bar these directories verify against.
- **Cost:** one focused afternoon for the full sweep (per multiple
  independent walkthroughs), then uptime we owe anyway.

**Why this is scored second overall despite modest raw reach:** it
is the only channel where the *buyer is an agent*, our product is
built for exactly that buyer, and the listing compounds into every
downstream catalog automatically. It is also the channel our
competitors in the embedded-DB niche have not occupied.

---

## 4. Owned content base — compare.html is a moat, once it's findable

**Score: Reach 15 · Fit 24 · Finesse-safety 20 · Effort-inv 9 ·
Compounding 15 → 83**

compare.html holds 42 sections of measured, reproducible data
(bake-offs, format benchmarks, the fly-brain graph numbers, the law
corpus, ReplayDB). Nobody else has this dataset, because nobody else
did the work. Today it is one long page on a GitHub Pages site —
unindexed in practice, unquotable in pieces.

- **The move is restructuring, not writing:** split the sections into
  individually titled, individually linkable articles on our own
  domain/site (the dev.to series in the PLAYBOOK is the syndicated
  version; the owned site is the canonical home — decide canonical
  once, per PLAYBOOK §5, and don't flip). Titles that match what
  developers actually search: "macroquad vs Bevy WASM size",
  "packed-depth shadow maps in miniquad", "columnar database in the
  browser".
- **Why it compounds:** every other channel in this map produces a
  spike; this is the only one that produces a *floor*. A TWiR link
  (§7.1) decays in a week; the article it pointed at keeps collecting
  search traffic for years, and it is the thing curators check before
  featuring us anywhere else.
- **Finesse:** zero. It's our own property. The only discipline is
  honesty — the numbers already are; keep the ceilings sections
  (what macroquad *can't* do) in the articles, because stated limits
  are exactly what curators and senior engineers trust (Console's
  published criteria say the same).
- **Cost:** real but bounded — repackaging existing verified text,
  mostly agent-draftable with human edit. Scored 9/15 on effort
  because 42 sections is a backlog, not an afternoon; do the top 5
  by search intent first.

---

## 5. Hacker News — covered in PLAYBOOK §2 (reference only)

The prize channel and the slowest gate: new-account Show HN
restrictions, hand-written text only, one careful shot, **last** in
sequence. Not re-scored here; PLAYBOOK stands. In the tier table
(§12) it sits in Warm-up/Later by design, not by neglect.

---

## 6. Forums & link communities beyond the PLAYBOOK four

### 6.1 Lobsters (lobste.rs)

**Score: Reach 14 · Fit 22 · Finesse-safety 13 · Effort-inv 7 ·
Compounding 11 → 67**

Invite-only, computing-only, ~10k+ daily readers, and the most
explicitly anti-marketing rulebook on the map — in their own words:
self-promo *"should be less than a quarter of one's stories and
comments in the last year"*, and **new users (first 70 days) may not
submit self-promo at all** (nor unseen domains, nor the `show` tag).
The accountability is structural: a public invitation tree, and your
inviter's privileges are on the line if you spam.

- **Fit:** their test for a story — *"will this improve the reader's
  next program?"* — is precisely the packed-depth shadow-map
  write-up and the bake-off. A product announcement fails it; the
  technique articles pass it.
- **The path is slow by design:** get invited (the about page's own
  route: know someone, or be the author of something already posted
  there, or ask in their chat), comment genuinely for a season,
  submit *other people's* good links, and only then — past day 70 —
  a `show` submission of our own, ≤2 tags, plain title, author in the
  comments within hours.
- **Verdict:** the highest-quality small room available to us, and
  the one that most punishes impatience. Warm-up tier; the invite
  hunt starts now because the 70-day clock only starts when the
  account does.

### 6.2 Indie Hackers

**Score: Reach 12 · Fit 16 · Finesse-safety 16 · Effort-inv 11 ·
Compounding 9 → 64**

A founder community (Stripe-owned) with no published rulebook; the
norms are cultural: transparency (real numbers, real struggles),
milestone posts, build-in-public. One-sided announcements are, in
the founder's own words, "boring" — and are treated that way.

- **Fit is face-dependent:** weak for NEBULA (no founders buy demos),
  real for **AI Kit Studio** (a product story with honest $0-to-first-
  revenue numbers is this room's native genre) and acceptable for
  rulite as a tool-for-builders. The product directory listing alone
  does almost nothing; the forum history is the channel.
- **Finesse:** post the *retro*, not the launch: what we measured,
  what failed (the ANN bar missed, honestly reported — this room
  respects that more than a win), what it cost. Revenue claims need
  to be true and, in the sibling subreddit r/indiehackers, proven.
- **Verdict:** a Studio channel, run at milestone cadence (monthly,
  when there is a real number to report), never a launch blast.

### 6.3 Lemmy (programming.dev, lemmy.ml)

**Score: Reach 5 · Fit 17 · Finesse-safety 14 · Effort-inv 12 ·
Compounding 6 → 54**

The whole fediverse link-aggregator network is ~49k monthly active
users (Dec 2025, FediDB) — roughly 1/1000th of Reddit. programming.dev
(c/programming, c/rust) is a genuinely technical crowd and the Rust
GameDev newsletter cross-posts discussion links there, which is the
only reason Lemmy appears on this map at all.

- **Verdict:** not a channel to work; a *mirror*. If a post is
  already written for Reddit in a community's own format, a native
  version for programming.dev costs minutes and occasionally starts
  a better technical thread than the original. Zero dedicated
  effort, zero warm-up, revisit only if a thread there ever moves
  real traffic.

### 6.4 Reddit beyond r/rust + r/WebAssembly

Sitewide frame for all of these (from PLAYBOOK §1): be a redditor
with a website, not a website with a reddit account; self-promo
≤ ~10%; hand-written text; the same account warm-up (≥30 days,
≥100 karma, real participation) is shared across all subreddits —
one warm account serves the whole Reddit section of this map.

| Sub | Score (R/F/Fs/E/C) | Fit & the door |
|---|---|---|
| **r/WebGames** (~145k) | 13/20/15/12/6 → **66** | The rare sub whose rules *want* our link: post the playable game directly, title starts with the game's name. NEBULA's demos and the Morph Match mini-game are literally the genre. One post per demo, native clip/GIF, no repo talk. |
| **r/rust_gamedev** | 9/23/14/12/8 → **66** | Small, exactly on-topic, and *scraped by the Rust GameDev newsletter* (§7.2) — a post here is also a newsletter submission. Written self-promo rules are unclear (per rule-audit sites), which is not permission: modmail first, frame as a progress post with numbers. |
| **r/SideProject** (~280k) | 12/17/15/13/5 → **62** | Audit consensus: direct demo/link allowed daily; lead with the problem solved + live preview. Low ceiling, low risk — a reasonable *first* Reddit self-post for the account once warm, because the room expects self-posts. |
| **r/GraphicsProgramming** | 9/20/15/11/8 → **63** | Small expert room. Only one of our artifacts belongs: the packed-depth shadow map / planar-reflection write-up, as a technique post with the math shown. A demo link without the technique gets nothing here. |
| **r/webdev** (~2.5M) | 16/15/12/11/5 → **59** | Self-promo is confined to **Showoff Saturday** (thread/flair) — outside it, instant removal. Big room, wrong specialisation (framework-centric); one Saturday post of the city demo is cheap once the account is warm, expectations low. |
| **r/programming** | 20/12/6/10/7 → **55** | Effectively no self-submission: the room takes articles of broad interest, and author-submitted own-work is the classic removal. **Never as a self-post.** The only legitimate path is the bake-off article being good enough that *someone else* submits it — which is a reason to write it well, not a task. |
| **r/gamedev** (context) | — | Named here only to say: its rules bar showcasing outright ("No Showcasing Projects"; postmortems/analytics with lessons are the sanctioned format). A *numbers postmortem* of the NEBULA launch, months from now, is the only door. |

---

## 7. Newsletters & curated media — the switchboards

Newsletters are the highest-finesse channels on the map: a human
editor is the door, the submission mechanism is published, and one
inclusion syndicates into social posts, archives, and other
newsletters' reading. They are also where our measured-artifact
style is most literally what the editor asked for.

### 7.1 This Week in Rust (TWiR)

**Score: Reach 20 · Fit 23 · Finesse-safety 19 · Effort-inv 13 ·
Compounding 11 → 86**

The Rust ecosystem's central weekly digest and the closest thing
the Rust world has to a switchboard: an inclusion is re-posted to
their Bluesky/Mastodon, read by the r/rust and HN crowds, and
archived permanently.

- **The door is a PR.** Submit by opening a PR against
  `rust-lang/this-week-in-rust` editing the current draft file —
  or tag `@thisweekinrust.bsky.social` on Bluesky /
  `@ThisWeekinRust` on Mastodon and an editor may pick it up
  (which is why §8's accounts matter beyond their own reach).
- **The bar is explicit:** project/tooling updates must be *long-form
  with a high amount of Rust-specific content* — "we do not include
  links that are solely to a GitHub repo or crate." Our bake-off
  article is exactly the qualifying artifact; a bare repo link is
  exactly the rejected one. No paywalls, no email-gated content.
- **Crate of the Week** is a separate door (the users.rust-lang.org
  nomination thread) that opens once rulite is on crates.io (§2b).
- **Finesse:** submit like a contributor, not a marketer — one PR,
  correct section, link text = the article's real title, no follow-up
  nagging. Editors are volunteers from the same community we're
  trying to join; the PR *is* the first impression.

### 7.2 Rust GameDev newsletter (gamedev.rs) + the WG around it

**Score: Reach 13 · Fit 24 · Finesse-safety 20 · Effort-inv 12 ·
Compounding 10 → 79**

Monthly, small, and the single best-fitting room for NEBULA on the
entire map: the newsletter's own contributing guide says *"Feel free
to send PRs about your own projects!"* — self-submission is the
sanctioned mechanism, collected from r/rust_gamedev, the WG
Discord's #showcase-only channel, and PRs against
`rust-gamedev/rust-gamedev.github.io`.

- **The bundle around it:** the WG's monthly online meetup (second
  Saturday, Discord + Twitch, with a speaker signup — §10), the
  **Are We Game Yet?** ecosystem directory (list NEBULA/rulite —
  a curated-list PR in the same motion), and r/rust_gamedev (§6.4),
  which the editors scrape. One afternoon of PRs reaches all four.
- **Finesse:** match the house format (their section structure and
  style guide are in the repo), one project update per month max,
  and treat it as a community newsletter we also *read and cite*,
  not a billboard we rent.

### 7.3 Console.dev

**Score: Reach 13 · Fit 19 · Finesse-safety 18 · Effort-inv 13 ·
Compounding 8 → 71**

A weekly newsletter that *reviews* 2–3 developer tools per issue,
chosen by published criteria: self-service try-out, primary user is
a developer, fits a real workflow, has an API/CLI, maintained,
documented, fast. Reviews cannot be bought (sponsored text ads are
separate and labelled), and every review carries a "what we don't
like" section.

- **Fit:** rulite, once it has a five-minute quickstart and a public
  changelog — the criteria are literally a checklist to complete
  *before* pitching. NEBULA does not fit (not a workflow tool);
  Studio might, later.
- **The door:** a short factual email (what it is, who it's for,
  quickstart link, version). No press kit. The honesty of the format
  is the finesse: pitch only when the stated-limit paragraph can be
  written without flinching.

### 7.4 TLDR (TLDR Dev / TLDR AI) and Changelog News

**TLDR — Score: Reach 22 · Fit 14 · Finesse-safety 15 ·
Effort-inv 13 · Compounding 4 → 68.** The biggest raw audience on
the map (TLDR claims ~5M readers across editions; TLDR Dev ~450k).
There is a submission route, but editors rarely feature small OSS
directly — the realistic mechanism is *second-order*: TLDR curates
from what is already moving (HN front page, trending repos). Treat
it as weather, not a task: one form submission after a release
costs ten minutes; expect nothing; be pleasantly surprised.

**Changelog News — Score: Reach 13 · Fit 17 · Finesse-safety 16 ·
Effort-inv 12 · Compounding 8 → 66.** Submission page, account
required, a long-running developer audience with a podcast network
behind it. A good home for the bake-off article link once it's
published — one submission, native format, no follow-up.

**DevHunt — Score: Reach 10 · Fit 18 · Finesse-safety 16 ·
Effort-inv 13 · Compounding 7 → 64.** "Product Hunt for dev tools":
free permanent listing page (nofollow), a fraction of PH's theatre.
Worth the one-time listing for rulite/Studio in the same afternoon
as the registry sweep (§3) — same metadata, another surface.

### 7.5 WASM Weekly — **closed**

**Score: n/a — do not plan around it.** Verified for this map:
WasmWeekly's editor retired the newsletter ("apologies for retiring
the newsletter a few years ago… I am going to delete the Wasm
Weekly email distribution list" — farewell mail, archived Oct
2025). The WASM-curation function it used to serve now happens
inside TWiR's WASM items, r/WebAssembly, and Bytecode Alliance
channels. Any older launch checklist that lists it is out of date.

---

## 8. Social — where the Rust/WASM crowd actually is now

The post-2022 fragmentation is the fact to plan around: "dev
Twitter" split three ways, and each fragment has a different job.
Cross-posting the *same* message to all three is the standard
mistake; each gets its own native version or none.

### 8.1 Bluesky

**Score: Reach 15 · Fit 21 · Finesse-safety 18 · Effort-inv 12 ·
Compounding 10 → 76**

Where the Rust and infrastructure scenes substantially reassembled
(the frontend scene near-completely). ~30M+ registered users;
small accounts are unusually visible — chronological default feed,
community custom feeds (including Rust/WASM ones) act as discovery,
and developer-marketing measurements consistently show small-account
engagement several times higher than X's. It is also a **working
submission channel**: tagging `@thisweekinrust.bsky.social` is an
official TWiR intake (§7.1).

- **Finesse:** plain technical posts beat polished brand copy
  (measured across the platform's dev accounts); build logs with a
  screenshot/GIF of the actual thing, honest numbers, replies to
  other people's threads. Person account (Tony), domain-as-handle
  if we want the quiet credibility signal.
- **Cadence that fits a tiny team:** 2–3 posts/week is plenty;
  the feed rewards *being in conversations*, not volume.

### 8.2 Mastodon (fosstodon.org / hachyderm.io)

**Score: Reach 11 · Fit 22 · Finesse-safety 19 · Effort-inv 12 ·
Compounding 10 → 74**

Small (≈340k US MAU; fosstodon is one of the largest tech
instances) but the densest concentration of committed OSS
maintainers anywhere — including, not incidentally, the social
home of much of the Rust tooling world. Evidence it moves Rust
projects: one community member's multi-year practice of posting
Rust projects to Mastodon totals ~800 projects shared, averaging
~13.6 favourites and ~5.8 boosts per post — modest per post,
compounding into a "Top 99 Rust tools" institution. Boosts are the
native currency and there is no algorithm to game, which is
precisely why marketing-shaped posts die and genuine ones travel.

- **Finesse:** instance choice is identity (fosstodon = FOSS);
  hashtags are real infrastructure here (#rustlang, #webassembly);
  CW/alt-text etiquette is observed; `@ThisWeekinRust` on
  mastodon.social is the second official TWiR intake.
- **Verdict:** run it as the same person's second room, native
  wording, same cadence as Bluesky. The audience overlap is
  partial, not total — these are the maintainers Bluesky didn't get.

### 8.3 X / Twitter

**Score: Reach 20 · Fit 18 · Finesse-safety 13 · Effort-inv 9 ·
Compounding 7 → 67**

Still the largest single dev crowd and where some senior figures
never left — but the terms have worsened for exactly our use case:
organic reach for non-verified accounts is down substantially
(commonly measured ≈40%), external links are deprioritised by the
feed, and the API is paywalled (write access from $100/mo), which
matters for an agent-assisted team. Build-in-public works here, but
the platform's incentive gradient points at engagement bait, which
is the opposite of the tinh tế standard.

- **Verdict:** a *mirror*, not a home. Post the native version of
  the week's best Bluesky/Mastodon item, put links in replies
  (the local norm), reply in the Rust/WASM threads that matter.
  Do not build the cadence around it, do not pay for API access
  for marketing, and never let its metrics set our strategy.

### 8.4 LinkedIn

**Score: Reach 13 · Fit 13 · Finesse-safety 13 · Effort-inv 11 ·
Compounding 6 → 56**

Wrong room for NEBULA and rulite users; the *only* fit is AI Kit
Studio's buyer (founders/operators) and future hiring/partnership
surface. Company-page posts do nothing; a founder's occasional
substantive post does a little. **Later tier, Studio-only, low
cadence.** Named here so nobody wastes the launch window on it.

### 8.5 daily.dev

**Score: Reach 12 · Fit 16 · Finesse-safety 14 · Effort-inv 12 ·
Compounding 6 → 60**

A developer feed aggregator with Squads; our articles can be
claimed/syndicated there and it is where some newsletter editors
graze. Cheap to set up once the content base (§4) exists; treat as
syndication plumbing, not a community to work.

---

## 9. The home turf — Vietnamese channels (the asymmetric edge)

**Score: Reach 14 · Fit 22 · Finesse-safety 17 · Effort-inv 13 ·
Compounding 9 → 75**

Every other channel on this map is a room where AI Kit is a
stranger. These are the rooms where we are *from* — native language,
native context, and a documented compatriot effect that no
English-language competitor can buy or copy.

**The evidence (Nov 2026, documented in detail by stringers.io):**
a Vietnamese developer's Rust tool (Azr) sat at ~11 stars; a
Vietnamese dev Facebook group wave started it, and one 3m28s video
on a mid-size Vietnamese tech Facebook page (Fox Theme, 5.8k
followers; 97k views) drove **+55 stars in a day and 187 stars in
12 days total** — the project's entire early traction, traced day
by day to Vietnamese posts. The author's own summary: it won "not
by being better… but because the author pushed it into Vietnamese
Facebook circles that English-language projects can't reach."

- **The rooms:** Vietnamese dev Facebook groups (incl. *Rust
  Developers Vietnam*, ~2.7k members and one of the fastest-growing
  Rust FB groups measured in 2024; the large general dev and
  "vibe coding" groups where the Azr wave started), Vietnamese tech
  pages that make short demo videos, VN-language dev communities on
  Discord/Zalo, and in-person: Saigon's dev meetups (e.g. the
  nerd-snipe coffee meetups), FOSSASIA Vietnam's open-source meetup
  group, Hanoi tech-talk groups. Vietnam has also hosted a Rust
  hackathon (GM Vietnam) — the local Rust scene is small but real
  and organised.
- **The finesse, VN edition:** the Azr case also shows the line —
  the same promotional text pasted into 3 groups within hours is
  the blast pattern; it worked once, for a free toy, and it is not
  a posture a company can repeat monthly. The tinh tế version:
  write *in Vietnamese, for Vietnamese developers*, a real story
  (a Vietnamese team measuring WASM engines / shipping a database
  that runs in the browser is genuinely interesting local news),
  one group at a time, author present in comments, and let *pages*
  pick it up for video because the demo is visual — the city at
  golden hour is a 30-second clip waiting to happen.
- **What it buys that nothing else does:** the first 50–200 stars
  and the first real users — which is also, not coincidentally, the
  exact threshold that unlocks awesome-rust (≥50 stars) and makes
  every later channel's social proof non-zero.
- **Risks:** group admins vary; some groups ban links or require
  flair — read each group's rules first (the §1 principles travel).
  And keep the claim honest: VN traction proves community, not
  global product-market fit; report it as what it is.

---

## 10. Conferences & meetups (online-first)

**Score: Reach 14 · Fit 20 · Finesse-safety 18 · Effort-inv 6 ·
Compounding 12 → 70**

- **RustConf 2027 (Sep 7–10, 2027, Vancouver + online) — CFP opens
  December 2026, i.e. now.** The format that fits us is the
  **5-minute Community Lightning Talk** ("quick demos,
  small-but-awesome discoveries" — a packed-depth shadow map in a
  220 KB WASM city is a textbook lightning talk). First-round review
  is anonymous and sales pitches are explicitly rejected — the
  purest merit door on this map. Talks can be presented virtually
  with a pre-recorded video, so no travel budget is assumed.
  **Action inside the 90-day window: draft and submit the lightning
  proposal while the CFP is open.**
- **Rust GameDev monthly meetup** (online, Discord + Twitch):
  a speaker signup away, audience = §7.2's room in person. The
  cheapest speaking slot that exists for us; also a rehearsal for
  the RustConf talk.
- **WasmCon** (CNCF co-located with KubeCon NA; a WasmCon EU also
  runs): the WASM ecosystem's own stage. Real, but the audience
  skews runtime/infrastructure rather than browser-WASM craft, and
  the CFP/travel cycle is heavy for this year. **Later:** target a
  talk once rulite has a WASM story with users, not before.
- **Local VN meetups (§9):** a talk in Saigon/Hanoi costs an evening
  and buys home-turf relationships no online channel sells. Counted
  in §9's score; listed here so the calendar in §13 can hold both.

**Finesse:** a CFP is the sanctioned door in its purest form —
vendor-neutral, educational, reviewed blind. The talk *is* the
artifact (§1.2); the company gets one line in the speaker bio.

---

## 11. Video — YouTube & short-form

**Score: Reach 18 · Fit 15 · Finesse-safety 16 · Effort-inv 4 ·
Compounding 13 → 66 — as a by-product only**

The demand is real (62% of developers in SlashData's Developer
Nation survey learn via long-form video, ahead of text) and so is
the cost: honest dev-channel economics are months of near-zero
return, ~2.5–3 hours minimum per short devlog even in the leanest
format, and a graveyard of abandoned dev-tools channels that
started with "just post demos."

- **What fits a tiny team:** video as a **by-product of artifacts
  that already exist**. The HARD city tour is already a 96-second
  cinematic; screen-capturing it is an hour, not a production.
  Shorts/clips of the city, the fly brain pulsing, the globe —
  posted to YouTube *and* used as the visual inside Bluesky/
  Mastodon/Reddit posts (where clips measurably multiply
  engagement) — is the only video line in the 90-day plan.
- **What does not fit:** a devlog series, a publishing schedule, a
  channel strategy. Revisit if a clip ever organically outperforms
  — let the audience order the channel into existence, don't build
  it on spec.

---

## 12. Tiered portfolio

### Do now (days 0–30) — doors that are open today

| Move | Channel § | Why now |
|---|---|---|
| Repo surface pass: topics, descriptions, social previews, Discussions on, release cadence starts | §2 | Prerequisite for registries, curators, and Trending; zero risk |
| **Publish rulite's MCP server to the official MCP Registry** + verify Glama/PulseMCP ingestion; Smithery + mcp.so + awesome-mcp-servers PR in the same sweep | §3 | One afternoon; the agent-native moat; compounds automatically |
| Publish rulite crates to crates.io (docs.rs/lib.rs presence; Crate-of-the-Week eligibility) | §2b | Turns a repo into a library; permanent |
| Submit the bake-off write-up to This Week in Rust (PR) | §7.1 | The switchboard; the artifact already exists |
| Rust GameDev bundle: newsletter PR + Are We Game Yet listing + WG Discord join | §7.2 | The best-fitting room on the map; self-submission is the sanctioned door |
| awesome-quads PR (macroquad's own list) | §2/§6 | NEBULA's engine's home list; one PR |
| Restructure compare.html's top-5 sections into owned, indexed articles | §4 | The floor everything else lands on |
| Person accounts live on Bluesky + Mastodon (fosstodon); first genuine posts | §8 | Also the TWiR tag-intake; warm-up clock starts |
| First Vietnamese home-turf posts (one group, native story, author in comments) | §9 | The only channel with evidence of moving a zero-name VN Rust project |
| Join Quads Discord + Rust community Discord; lurk, answer, be useful (showcase posts come after presence) | §6/§8* | Presence precedes posting everywhere |
| dev.to series (per PLAYBOOK Phase 1) | PLAYBOOK | Already sequenced there |

### Warm up (days 30–90) — presence first, posts when earned

| Move | Channel § | Gate |
|---|---|---|
| Lobsters: obtain invite, comment for the season | §6.1 | 70-day self-promo clock; first own submission is a *post-90-day* event |
| RustConf 2027 lightning-talk proposal | §10 | **CFP opens Dec 2026 — inside this window; do not miss it** |
| Rust GameDev meetup talk slot | §10 | After one newsletter inclusion |
| Console.dev pitch for rulite | §7.3 | Only after quickstart + changelog satisfy their published criteria |
| X as mirror of the week's best social item | §8.3 | Native version, links in replies |
| Indie Hackers: Studio product page + first milestone retro | §6.2 | When there is a real number to report |
| r/WebGames (per demo), r/SideProject (once), r/rust_gamedev (progress post) | §6.4 | Shared Reddit warm-up from PLAYBOOK Phase 0 complete |
| itch.io listing for the playable demos | §6* | One-time page; the storefront where self-listing is the norm |
| YouTube clips channel (by-product captures only) | §11 | No schedule; clips feed social posts |
| DevHunt listing; Changelog News submission for the bake-off | §7.4 | Same metadata sweep as §3 |
| PLAYBOOK Phases 2–4 (r/rust → r/WebAssembly → Show HN) | PLAYBOOK | On PLAYBOOK's own readiness checklists |

### Later (>90 days) — needs an audience or a product decision first

- **Product Hunt** (Studio, not NEBULA): 2026 data is brutal for
  unknowns — ~4% of launches get featured at all; solo makers reach
  the top 10 only ~36% of the time vs ~74% for teams of 5+, because
  PH rewards an audience you *bring*. Launching at 0 followers
  spends the one first-launch novelty for a sub-100-visitor day.
  Later, with a list and a warm network, it's a legitimate one-day
  event. **Score 56** (Reach 19 · Fit 13 · Finesse 11 · Effort-inv 6 ·
  Compounding 7).
- **TLDR pickup** — second-order; happens *to* us if §7.1/§5 land.
- **Claude / ChatGPT app directories** — require the hosted-MCP
  product decision (§3).
- **WasmCon talk; full YouTube presence; LinkedIn (Studio-only);
  Lemmy as anything more than a mirror.**

### Never

- **r/programming self-posts** — the room's rules make our own
  submission the violation (§6.4).
- **WASM Weekly submissions** — the newsletter is retired (§7.5).
- **Blast cross-posting** identical text to multiple rooms in a day
  (the Azr pattern, §9 — worked once for a free toy; it is not a
  company posture).
- **Buying or coordinating** stars, upvotes, reviews, or "support
  deals" anywhere — banned in every rulebook read, and GitHub/PH
  both actively filter it.
- **Link-dropping in Discord help channels** or cold-DMing members.
- **Threads** for dev-tool distribution (mass-market creator
  audience; developer conversation is the thinnest of the three
  post-Twitter fragments).

---

## 13. The 90-day rhythm (what a tiny team + agents can actually sustain)

Budget: **≈3–4 human hours/week** (Tony's voice, Tony's name) +
agent preparation (fact sheets, drafts for *owned* surfaces,
metadata sweeps, measurement). If a week can't hold the rhythm,
drop from the bottom of the list — the top three lines are the job.

**Weekly cadence (steady state, from week 2):**

| Slot | Action | Time |
|---|---|---|
| Mon | Ship something small; release note on GitHub (the heartbeat, §2) | work itself |
| Tue | One social item, native per platform (Bluesky + Mastodon; X mirror optional) — a number, a clip, a lesson | 30 min |
| Wed | One act of participation in someone else's room (HN comment, Reddit answer, Discord help, Lobsters comment) — no links to us | 30 min |
| Thu | One owned-content increment (an article section, a docs page, a registry/metadata fix) | 60 min |
| Fri | Measure: stars, registry status, referral traffic, what got replies. Write it down. | 20 min |
| Monthly | One newsletter door (TWiR PR *or* Rust GameDev PR *or* Console email — rotate, don't stack) + one VN home-turf post + one megathread/showcase appearance | ~2 h |

**Phase shape (aligned with PLAYBOOK §6, which governs HN/Reddit):**

- **Weeks 1–2 — surfaces.** §12 "Do now" technical items: topics,
  registry sweep, crates.io, lists, content-base restructure starts.
  Accounts created as a person; first genuine posts; VN post #1.
- **Weeks 3–6 — presence.** Cadence runs; TWiR + GameDev newsletter
  inclusions land (or are politely declined — either way the rooms
  now know the name); dev.to series runs; PLAYBOOK warm-ups
  complete; RustConf lightning proposal submitted.
- **Weeks 7–10 — first posts.** r/rust reframe, r/WebAssembly,
  r/WebGames, Console pitch — staggered per PLAYBOOK, each native.
- **Weeks 11–13 — the window.** Show HN (PLAYBOOK Phase 4, when the
  account is ready) scheduled in the same 48 hours as a TWiR issue
  day, a dev.to series instalment, the VN video post, and a real
  release — the one deliberate concentration, assembled entirely
  from channels that are already warm. This is the Trending attempt
  (§2): it may fail; the floor is that every component was worth
  doing anyway.
- **Day 90 — review against the Friday measurements.** Channels
  that produced replies from real engineers get more time; channels
  that produced only impressions get cut. The map is re-scored with
  our own data replacing the estimates below.

---

## 14. Score summary (all channels, one table)

| Channel | Reach /25 | Fit /25 | Finesse /20 | Effort-inv /15 | Compounding /15 | **Total /100** | Tier |
|---|---|---|---|---|---|---|---|
| GitHub platform (search/topics/Trending/Discussions) | 18 | 25 | 20 | 13 | 15 | **91** | Do now |
| MCP registries & AI catalogs | 15 | 25 | 19 | 14 | 13 | **86** | Do now |
| This Week in Rust | 20 | 23 | 19 | 13 | 11 | **86** | Do now |
| Owned content base / SEO | 15 | 24 | 20 | 9 | 15 | **83** | Do now |
| Rust GameDev WG (newsletter + meetup + AWGY) | 13 | 24 | 20 | 12 | 10 | **79** | Do now |
| crates.io + docs.rs | 10 | 23 | 19 | 11 | 13 | **76** | Do now |
| Bluesky | 15 | 21 | 18 | 12 | 10 | **76** | Do now |
| Curated niche lists (awesome-quads, itch.io) | 11 | 22 | 19 | 13 | 10 | **75** | Do now |
| Vietnamese home turf (FB groups/pages, meetups) | 14 | 22 | 17 | 13 | 9 | **75** | Do now |
| Mastodon (fosstodon/hachyderm) | 11 | 22 | 19 | 12 | 10 | **74** | Do now |
| Discord communities (Quads, Rust, GameDev WG) | 13 | 23 | 16 | 11 | 8 | **71** | Do now (presence) |
| Console.dev | 13 | 19 | 18 | 13 | 8 | **71** | Warm up |
| Conferences (RustConf lightning, meetups, WasmCon) | 14 | 20 | 18 | 6 | 12 | **70** | Warm up |
| TLDR family | 22 | 14 | 15 | 13 | 4 | **68** | Later (2nd-order) |
| Lobsters | 14 | 22 | 13 | 7 | 11 | **67** | Warm up |
| X / Twitter | 20 | 18 | 13 | 9 | 7 | **67** | Warm up (mirror) |
| YouTube (clips as by-product) | 18 | 15 | 16 | 4 | 13 | **66** | Warm up |
| r/WebGames | 13 | 20 | 15 | 12 | 6 | **66** | Warm up |
| r/rust_gamedev | 9 | 23 | 14 | 12 | 8 | **66** | Warm up |
| Changelog News | 13 | 17 | 16 | 12 | 8 | **66** | Warm up |
| DevHunt | 10 | 18 | 16 | 13 | 7 | **64** | Warm up |
| Indie Hackers (Studio) | 12 | 16 | 16 | 11 | 9 | **64** | Warm up |
| r/GraphicsProgramming | 9 | 20 | 15 | 11 | 8 | **63** | Warm up |
| r/SideProject | 12 | 17 | 15 | 13 | 5 | **62** | Warm up |
| daily.dev | 12 | 16 | 14 | 12 | 6 | **60** | Warm up |
| r/webdev (Showoff Saturday) | 16 | 15 | 12 | 11 | 5 | **59** | Warm up |
| Product Hunt | 19 | 13 | 11 | 6 | 7 | **56** | Later |
| LinkedIn (Studio only) | 13 | 13 | 13 | 11 | 6 | **56** | Later |
| r/programming (self-post) | 20 | 12 | 6 | 10 | 7 | **55** | Never |
| Lemmy (mirror only) | 5 | 17 | 14 | 12 | 6 | **54** | Later |
| WASM Weekly | — | — | — | — | — | **closed** | Never (retired) |

*HN, r/rust, r/WebAssembly, dev.to are scored and sequenced in
PLAYBOOK.md and deliberately not duplicated here.*

---

## 15. The three highest-leverage moves

1. **Publish rulite's MCP server to the official MCP Registry —
   one afternoon, a permanent moat (§3).** Every other channel on
   this map rents attention from humans who are busy; the registry
   puts us in the path of agents at the moment of need, propagates
   automatically to Glama/PulseMCP/GitHub's registry, costs an
   afternoon, carries zero spam risk, and is the one shelf in the
   store our niche competitors haven't stocked. It also converts
   our existing dogfooding credibility into a public, verifiable
   artifact.
2. **Turn the 42 measured sections into an owned content base, and
   feed the switchboards from it (§4 + §7.1/§7.2).** TWiR and the
   Rust GameDev newsletter are PR-and-pitch doors that exist
   precisely for artifacts like the bake-off — one inclusion
   syndicates to social, archives, and other editors' reading, and
   the article it points at keeps collecting search traffic for
   years. This is the only move that raises the *floor* under every
   future launch instead of renting another spike.
3. **Run the Vietnamese home-turf play properly (§9).** It holds
   the strongest reach evidence in this document (a zero-name
   Vietnamese Rust project: 0 → 187 stars in 12 days, driven by VN
   Facebook rooms and one VN page's video), it is the only channel
   no competitor can enter, it is native-effort for this team, and
   its output — the first 50–200 stars and first real users — is
   the exact key that unlocks awesome-rust's 50-star gate and makes
   every later channel's social proof non-zero. Do it tinh tế:
   one group at a time, a real story in Vietnamese, the author in
   the comments, a 30-second clip of the golden-hour city for the
   pages that make videos.

---

## Sources & evidence notes

- GitHub Trending mechanics: GitHub's 2013 description (stars,
  forks, commits, follows, pageviews, weighted by recency) via
  studio1hq.com's Trending study; day-by-day velocity/rank records
  via Trendshift as summarised there (Nov 2026 snapshots).
- TWiR submission criteria: rust-lang/this-week-in-rust README and
  contributing docs (PR-to-draft flow; Bluesky/Mastodon tag intake;
  "no links solely to a GitHub repo or crate" for Projects/Tooling).
- Rust GameDev newsletter: rust-gamedev.github.io CONTRIBUTING
  ("Feel free to send PRs about your own projects"; sources include
  r/rust_gamedev and the WG Discord #showcase-only channel).
- Lobsters rules: lobste.rs/about (self-promo <25% of stories and
  comments in the last year; new users barred from self-promo for
  70 days; public invitation tree).
- MCP Registry: modelcontextprotocol.io registry quickstart;
  downstream ingestion and gotchas (100-char description, namespace
  ownership, deprecated-URL claims) via the registry docs and
  multiple independent publisher walkthroughs (aidtoolstack,
  alivemcp, studiomeyer, lefthook — Q2 2026 directory counts are
  approximate and labelled as such by their sources).
- Product Hunt 2026: LaunchPact study of 3,069 launches via
  decodedstartups (feature rate ≈4% of 182k launches; solo makers
  35.8% vs teams ≥5 at 74.2% for top-10 finishes).
- Social landscape: DevRel Almanac platform histories (chabot.dev)
  and daily.dev's developer-marketing measurements (Bluesky
  small-account engagement, X organic-reach decline) — vendor
  sources, treated as directional; orhun.dev's self-published
  3-year Mastodon dataset (~800 Rust projects, per-post averages)
  as the primary-source datapoint.
- Vietnam: stringers.io's day-by-day reconstruction of
  Ericismee/Azr's Nov 2026 star growth from Vietnamese Facebook
  groups/pages; Rust user-group statistics via rust.code-maven.com
  (Rust Developers Vietnam ≈2.7k FB members, Dec 2024).
- RustConf 2027: rustconf.com (Sep 7–10 2027, Vancouver + online;
  CFP "opening in December"); RustConf CFP format and anonymous
  first-round review via the Rust Foundation's RustConf 2026 CFP
  pages (lightning talks: 5 minutes, "quick demos,
  small-but-awesome discoveries"; sales pitches not accepted).
- WasmCon: CNCF co-located event listings (KubeCon NA 2025) and
  WasmCon EU CFP references via wasmCloud's community notes.
- WASM Weekly retirement: the editor's farewell email in the
  WebAssemblyWeekly campaign archive (Oct 2025).
- Lemmy scale: FediDB figures (~48.6k MAU, Dec 2025) via
  poster.ly's Lemmy guide.
- YouTube economics: SlashData Developer Nation (62% learn via
  long-form video, Q3 2023) and 2026 dev-channel income reporting
  (jakeinsight) — directional, used only for the cost side.
- Subreddit rules for §6.4: subreddit rule audits (rankhog,
  threadotter, flockbay, subredditmarketing; Sep–Nov 2026 reads) —
  **sidebars remain the authority; verify live before any post**,
  per the standing PLAYBOOK rule.
