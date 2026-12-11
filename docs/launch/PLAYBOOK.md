# NEBULA Launch Playbook — per-site rules study (2026-12-11)

**Status: RESEARCH ONLY. Nothing has been posted anywhere.** Tony's directive
(2026-12-11 16:24 CT): post nothing yet; genuinely learn each site first.
This playbook is the result of reading each site's own rules and recent
exemplars before touching a submit button.

Prepared texts studied against the rules: `show-hn.md`, `reddit-rust.md`,
`reddit-webassembly.md` in this directory, plus the bake-off article at
`docs/rust-wasm-3d-bake-off.md`.

**Sourcing note.** Hacker News rules are quoted from HN's own pages.
Reddit blocks this reader, so r/rust's seven rules are quoted from a
transcription of the subreddit's rules page checked 2026-11-22
(rankhog.com/subreddits/rust) and cross-checked against the moderators' own
removal notices mirrored off-site; anything that could not be verified that
way is marked **[verify live]** and must be eyeballed in a real browser
before posting. Statistics on Show HN outcomes come from a full census of
October 2026 Show HN posts via HN's public search API, published at
dev.to/hatchlit (2026-12-09).

---

## 0. The three surprises that change the plan

1. **HN currently rejects Show HN submissions from brand-new accounts.**
   HN's own Show HN update page: *"We're temporarily restricting Show HNs
   because of a massive influx, mostly by users who aren't yet familiar with
   the site or its culture."* A researcher who created a fresh account on
   2026-11-15 and tried to submit got exactly that rejection. The HN account
   created for this launch (`tony-aikit`, 2026-12-11) **cannot launch yet** —
   it needs weeks of ordinary participation first. This alone reorders the
   whole sequence (see §6).

2. **On HN — and in r/rust — the prepared texts are not submittable as
   written, because they were drafted with AI assistance.** HN's guidelines
   now say *"Please don't put generated text in HN posts"*, and moderator
   dang's March 2026 edit is stricter: *"Write your text by hand. Don't use
   an LLM to generate any of it (not even a tiny bit, including to edit or
   spruce it up)."* r/rust Rule 6 likewise: *"Submissions appearing to
   contain AI-generated content may be removed at moderator discretion."*
   The prepared texts are excellent **fact sheets** — every number in them
   is verified — but Tony must hand-write the final HN comment and both
   Reddit posts in his own words and voice. Treating them as briefings,
   not scripts, is the single highest-value change in this playbook.

3. **r/rust's Rule 7 ("No Code Dump") makes our prepared r/rust post
   borderline off-topic as framed.** *"Applications who just happen to be
   written in Rust are not on-topic… Casual reports of the joys and pains of
   working with Rust, or progress on Rust projects, should go in the What's
   Everyone Working on this Week? thread."* Moderators actively enforce
   this — the standard removal notice ("posts and articles in r/rust must
   follow the no code dumps rule") is attached to a steady stream of
   removed "I built X in Rust" posts. NEBULA survives Rule 7 only if the
   post is reframed as a **benchmark/methodology write-up for Rust
   developers** (the bake-off is the content; the demos are the evidence),
   not as a project showcase. The prepared text is ~70% there; §3 gives the
   exact reframing.

Two smaller factual breaks in the prepared texts:

- **The Show HN title is 134 characters; HN titles are capped at 80.** It
  physically cannot be submitted as written. Short compliant options in §2.
- **The HN first comment is ~250 words with four outbound links.** HN
  culture wants a shorter, plainer, hand-written comment; the link density
  reads as a press release. Rewrite guidance in §2.

---

## 1. Cross-cutting account reality

| Channel | Account state today | Minimum viable state before posting |
|---|---|---|
| Hacker News | `tony-aikit`, created 2026-12-11, zero history | Several weeks old with genuine comments on other people's threads; personal-looking username (ours is borderline — a person's name + company; acceptable, but all behaviour must read as an individual, not a brand) |
| Reddit | Google-signed-in account, no established subreddit history **[verify live: exact age/karma]** | ≥30 days old, ≥100 combined karma as a rule of thumb, visible non-promotional participation in r/rust and r/WebAssembly before any self-post; self-promo ≤ ~10% of total activity (Reddit's sitewide guideline; rediquette's 9:1 rule of thumb) |
| dev.to | None yet | GitHub sign-in, completed profile (avatar, bio, links). No karma gate; new accounts can publish immediately |

Reddit's sitewide frame (applies everywhere, before any subreddit rule):
spam is *"repeated or unsolicited actions (whether automated or manual)
that negatively affect users, communities, and/or Reddit itself"*; the
self-promotion guideline is to be **a redditor with a website, not a website
with a reddit account** — participate first, promote rarely, always
disclose authorship.

---

## 2. Hacker News — Show HN

Sources: https://news.ycombinator.com/newsguidelines.html ·
https://news.ycombinator.com/showhn.html · dang's Show HN tips (linked
from the Show HN page) · October 2026 census (dev.to/hatchlit).

### Hard rules (quoted)

- *"Show HN is for something you've made that other people can play with."*
- Off-topic: *"blog posts, sign-up pages, newsletters, lists, and other
  reading material… Don't post landing pages or fundraisers."*
- *"The project should be non-trivial. Don't post quickly-generated
  one-offs; anybody can do that now."*
- *"Please make it easy for users to try your thing out, ideally without
  barriers such as signups or emails."*
- *"Please don't use HN primarily for promotion. It's ok to post your own
  stuff part of the time, but the primary use of the site should be for
  curiosity."*
- *"Please don't put generated text in HN posts… For the same reason,
  please don't automate posting."*
- *"Don't solicit upvotes, comments, or submissions."* / Show HN page:
  *"Please don't ask friends to upvote or comment. That's not ok on HN."*
  (This includes DMs and "we're on HN, come say hi" posts elsewhere with
  the link — solicitation is solicitation.)
- *"Please don't delete and repost."*
- Title hygiene: *"Please don't do things to make titles stand out, like
  using uppercase or exclamation points… If the title includes the name of
  the site, please take it out… If the title contains a gratuitous number
  or number + adjective, we'd appreciate it if you'd crop it."*
- Titles are capped at **80 characters** (submit form / moderator
  guidance).
- New-account restriction (current, see §0.1).

### Soft culture / norms

- Link posts carry **no text** — all explanation goes in the first
  comment, posted immediately. Dang's checklist for that comment: (1) a
  clear statement of what it is, (2) brief backstory, (3) what makes it
  different, (4) links to earlier relevant HN threads, (5) factual, direct
  language — *"Personal stories and technical details are great."*
- Stay in the thread **3–4 hours**; answer as an engineer, never as a
  salesperson; thank critics; fix reported bugs and note the fix in-thread.
- Put an email in the account profile: moderators sometimes invite a
  repost via the second-chance pool, and they need a way to reach you.
- Expectations, measured (Oct 2026, 4,261 Show HNs): **median 2 points;
  67% get zero comments; 7.0% reach 10 points; 1.5% reach 100.** A quiet
  outcome is the base rate, not a failure.

### Exemplars (real, with results)

- **"Show HN: SimCity, but with Permits"** — 941 points, top Show HN of
  Oct 2026. Eight words; the analogy does all the explaining; links
  straight to a playable thing.
- **"Show HN: A WebAssembly game demo"** (Funky Karts) — 251 points, 108
  comments. Dead-plain title, direct link to the playable demo page, no
  landing page in between.
- **"Show HN: WAPM – WebAssembly Package Manager"** — 186 points. The
  maker's text opens *"Hi HN! I'm Syrus, from the Wasmer team…"*, gives
  the backstory (previous version announced on HN two years earlier), the
  stack in a short list, and closes with an open invitation for questions.
- **"Show HN: Guitoro, a virtual guitar you strum with your keyboard"**
  and **"Show HN: TitleArt – Make text like it's 1997"** — Oct 2026 top
  scorers; both titles are one concrete image, zero adjectives.
- Data point from the census: titles ≤60 chars reached 10 points 8.5% of
  the time vs 6.3% for longer; titles containing *"open source"* did
  measurably better (11.5% vs 6.7% reaching 10 points).

### Timing

Weekday, US-active hours, with the poster free for the next 3–4 hours.
From the census: Monday is the weakest day (5.3% reach 10 points); the
00:00–03:59 UTC block had the highest success *rate* (9.7%) but far fewer
readers; 08:00–11:59 UTC was worst (4.5%). Practical pick: **Tue–Thu,
~14:00–17:00 UTC (08:00–11:00 CT)** — peak readership, and Tony is at his
desk for the thread.

### The exact compliant format for OUR post

- **URL:** `https://aikitllc.github.io/nebula-wasm/hard/` — already right:
  it is the playable flagship, not a landing page. Do **not** submit the
  hub or the repo as the Show HN URL.
- **Title (≤80 chars), pick one — all state a fact, no hype:**
  - `Show HN: NEBULA – a 3D city in 220 KB of Rust/WASM, with real shadow maps` (74)
  - `Show HN: NEBULA – Rust/WASM demos: a 3D city, a fly brain, the US Code` (71)
  - `Show HN: NEBULA – open-source 3D and data demos in Rust/WebAssembly` (68)
- **First comment:** hand-written by Tony, ~120–180 words, following
  dang's five points. Keep from the prepared draft only the *facts*, in
  this order: what it is (one line) → why he built it (the bake-off —
  wanted WOW 3D that ships daily without a 10 MB payload) → what's
  technically interesting (packed-depth shadow map because macroquad
  can't expose a depth texture; a columnar DB running in the same page) →
  honest limits (no PBR, no skeletal animation — macroquad's ceiling,
  stated in the repo) → one specific feedback ask (the packed-depth
  approach, or database-as-data-layer). **One** link max beyond the
  submission URL (the bake-off write-up); the fly-brain/law links can
  come up naturally in replies.
- **Never:** ask anyone to upvote/comment, post the HN link anywhere with
  a call to action, delete-and-retry if it stalls.

### Top risks

1. Submitting while the account is new → outright rejection under the
   current restriction (not just a flop — a wasted one-shot).
2. AI-written or AI-polished text → called out in comments / flagged;
   also a direct guideline violation.
3. Marketing phrasing anywhere in title/comment → flags.
4. Vote solicitation (incl. internal team chat with the link) → penalty
   or ban of submission and account.
5. Submitting the hub page instead of the demo → "landing page" flags.

### Readiness checklist — HN

- [ ] Account ≥ several weeks old, with genuine comments on unrelated
      threads (target: 15–25 substantive comments over 3–4 weeks)
- [ ] Profile has an email address (for moderator repost invitations)
- [ ] Title chosen from the ≤80-char options above
- [ ] First comment hand-written by Tony from the fact sheet; ≤1 extra link
- [ ] 3–4 hour window blocked after posting; answers-to-likely-questions
      drafted as *notes* (not paste-ready text)
- [ ] No one on the team has been sent the link with any ask attached

---

## 3. r/rust

Sources: the subreddit's 7 rules (transcription checked 2026-11-22,
rankhog.com/subreddits/rust); moderators' Rule 7 removal notices; Reddit
sitewide self-promotion guidance. ~432k members.

### Hard rules (quoted, in the community's own words)

1. *"Observe our code of conduct"* — the Rust Project Code of Conduct.
2. *"Submissions must be on-topic. Posts must reference Rust or relate to
   things using Rust. For content that does not, use a text post to
   explain its relevance. Post titles should include useful context. For
   Rust questions, use the stickied Q&A thread. Arts-and-crafts posts are
   permitted on weekends. No meta posts; message the mods instead."*
3. *"Constructive criticism only… Avoid posting links to web pages which
   allow commenting, such as Twitter, or Github projects/issues when
   criticizing them."*
4. *"Keep things in perspective"* — no zealotry.
5. *"No endless re-litigation."*
6. *"No low-effort content. No memes, image macros, etc. No slop, whether
   automatically generated or not… Use text for code or error messages,
   not screenshots. Submissions appearing to contain AI-generated content
   may be removed at moderator discretion."*
7. *"No Code Dump. Applications who just happen to be written in Rust are
   not on-topic. Libraries & Developer Tools for Rust developers are
   allowed if they follow the No Code Dumps rules. Casual reports of the
   joys and pains of working with Rust, or progress on Rust projects,
   should go in the What's Everyone Working on this Week? thread."*
   (Full Q&A: the subreddit wiki, rule 7 — **[verify live]** for the
   detailed criteria before posting.)

There is **no subreddit-specific self-promotion rule and no published
karma/age minimum**; Reddit's sitewide guideline (~10% cap, participate
first) is what applies — plus AutoModerator filtering, which in practice
removes link-bearing posts from brand-new accounts across programming
subreddits.

### Soft culture / norms

- This is a room for **libraries, tools and language-level engineering**.
  The highest-scoring r/rust post in a recent ecosystem survey was a
  *plotting library* announcement (kuva, 1,540 points, Mar 2026);
  ecosystem news and papers score in the hundreds; application showcases
  score ~0 — or get removed under Rule 7.
- Established projects announce releases as **link posts to their release
  notes/blog** (e.g. egui's release checklist includes an r/rust post
  titled "Announcing egui 0.27 with improved menus and…"). That format
  works for projects the sub already knows; a first-time project does
  better as a **text (self) post** with the substance in the post itself.
- Flair: the sub uses post flair including `::announcement::` and
  `::project::` **[verify live — pick at submit time; if the post is the
  reframed benchmark write-up, use the media/OC-style flair the form
  offers for articles, not `::project::`]**
- Sentiment risk is real: the community ran a 531-point RFC discussion on
  moderating AI-generated content in 2026. Anything that smells generated
  or growth-hacked draws hostile scrutiny, not just removal.

### Exemplars / patterns

- **kuva (Mar 2026, 1,540 pts)** — a library *for Rust developers*; the
  post led with what it does for the reader's own code.
- **egui release announcements** — terse "Announcing X.Y with <headline
  changes>", link to full notes; works because egui is a known dev tool.
- **"GPU Offload in Rust" paper post (369 pts)** — technical write-ups
  with real numbers travel well here.
- **Negative exemplars (Rule 7 removals):** a steady stream of "I built a
  tray app / focus tool / ORM in Rust — looking for feedback" posts, all
  removed with the same notice. Our prepared post, un-reframed, sits
  closer to this pile than to kuva.
- **The megathread pattern:** first contact via *What's Everyone Working
  On This Week?* is the sanctioned way to show a project-in-progress;
  several projects build the familiarity that later makes a standalone
  post land.

### Timing

Weekday mornings US Eastern (the sub's readership peak); avoid weekends
for a technical write-up (weekends are when arts-and-crafts posts are
permitted — different crowd, and our post isn't that). **Tue–Thu
~13:00–16:00 UTC** aligns with both the sub's peak and the general
dev-subreddit optimum.

### The exact compliant format for OUR post

**Reframe from showcase → write-up.** The post's subject becomes the
*bake-off and the two workarounds*, with NEBULA as the evidence:

- **Format:** text (self) post, hand-written. Disclose authorship in the
  first line ("I built… / I'm the author").
- **Title direction (≤ ~140 chars, context-rich per Rule 2):**
  "Benchmarking Rust web-3D stacks: macroquad vs Bevy vs threers, and two
  workarounds (packed-depth shadow maps, planar reflection) on the winner"
- **Body skeleton:** the table (keep — it's the substance) → why the
  numbers came out that way (build model, payload) → the switch triggers
  (keep — r/rust respects stated limits) → the packed-depth trick as a
  technique *other miniquad users can reuse*, with the macroquad gap
  issues linked (upstream #1092/#1093 — this makes the post a
  contribution to the ecosystem, not just to us) → demos link once, at
  the end → one genuine question (ours already asks the right one: has
  anyone else shipped packed-depth shadow maps on miniquad?).
- **Cut/soften:** the rulite/fly-brain/law material to two sentences max
  (it's an application, i.e. Rule 7 bait, as a co-headline; as a footnote
  it's colour). Drop "Curious what this community thinks of a database as
  the data layer" as a headline question — keep the miniquad question.
- **Warm-up first (mandatory in practice):** 2–3 weekly megathread
  entries + genuine comments on other posts over 2–4 weeks before the
  standalone post.

### Top risks

1. Rule 7 removal as an "application showcase" — the #1 risk; mitigated
   only by the reframe + megathread history.
2. Rule 6 removal if the text reads AI-generated.
3. AutoModerator/spam filter on a young account posting links.
4. Downvote burial if regulars read it as a launch post in disguise —
   the sub can tell; the engineering has to be the real headline.

### Readiness checklist — r/rust

- [ ] Read the live Rule 7 Q&A in the wiki **[verify live]**; if in
      doubt, modmail the mods with the draft framing *before* posting
      (Rule 2 explicitly routes meta questions to modmail)
- [ ] Account ≥30 days, ≥100 combined karma, ≤10% self-promo history
- [ ] ≥2 appearances in *What's Everyone Working On This Week?*
- [ ] Post hand-written, authorship disclosed in line 1, substance in the
      post (not behind a link)
- [ ] Flair selected in the live form; posted Tue–Thu morning ET

---

## 4. r/WebAssembly

Sources: subreddit stats/theme summaries (gummysearch, Nov 2026);
third-party subreddit catalogues; Reddit sitewide rules. **Caveat: the
subreddit's own rule list could not be retrieved by this reader**
(Reddit is blocked to it) — the sidebar must be read live before posting;
nothing below invents rules for this sub.

### What is verifiable

- Small, slow room: **~14–20k members, growing ~6%/year.** The audience
  is WASM implementers and serious users, not a launch crowd.
- Its self-description (via community summaries): *"A catalog of serious
  products and services built with WebAssembly, showcasing WebAssembly's
  real-world applications. Not for experiments, tools or general
  programming questions."* Read literally, NEBULA's **database demos and
  size/perf data fit** ("real-world applications", serious use); a pure
  graphics-toy framing fits less well.
- Content that performs there is overwhelmingly **WASM ecosystem news and
  releases** (runtime releases, spec/tooling news, notable production
  uses). There is no evidence of a dedicated showcase thread or a
  published self-promo policy **[verify live]**.
- No published karma/age minimum found; Reddit's sitewide spam policy and
  the ~10% guideline apply by default.

### Culture / norms

- Low volume = every post is visible for a long time; a post that reads
  as marketing sits on the front page embarrassing its author for days.
- Technical specificity is the currency: payload bytes, build times,
  what's running where (engine in-page vs server) — exactly the material
  our bake-off has.
- Cross-posting the *same* text as r/rust is a known spam tell across
  Reddit; each sub needs its own angle (ours already differs — keep it
  that way).

### The exact compliant format for OUR post

- **Format:** text post, hand-written, authorship disclosed up top.
- **Angle:** lead with the *WASM-specific* facts, not the graphics: two
  Rust→WASM engines cooperating in one page (renderer + columnar DB),
  total payload 220 KB gzip, group-by over 20k rows in 0.143 ms in-page,
  no server. The city is the proof of payload discipline; fly brain / US
  Code are the proof of the DB pattern. The prepared text's structure is
  already close — shorten it (~30%), drop the "ask us about the normal"
  colour line, and end with a real question for WASM practitioners
  (e.g. multi-engine pages: shared-memory vs message-passing experience).
- **Title:** prepared title (138 chars) is within Reddit's 300 cap but
  long; tighten to: "Two Rust/WASM engines in one page: a shadow-mapped
  3D city (220 KB gzip) and an in-browser database querying a fly brain"
- Post **after** r/rust, not the same day (stagger ≥3–4 days), so the
  account's history doesn't read as a link drop campaign.

### Top risks

1. Unknown local rules **[verify live]** — an unnoticed "no self-promo"
  sidebar rule would mean removal; read the sidebar + pinned posts in a
  browser first, modmail if ambiguous.
2. Small-room visibility of a flop: a 0-comment post lingers; better to
  post once, well, than to retry.
3. Reading as an "experiment/toy" against the sub's stated "serious
  products" positioning — mitigated by the DB/payload angle.

### Readiness checklist — r/WebAssembly

- [ ] Sidebar rules + pinned posts read live; noted in this file
- [ ] A few genuine comments in the sub beforehand (it's small — 3–5
      thoughtful comments over 2 weeks is real presence)
- [ ] Hand-written text post, WASM angle first, ≤1 link cluster
- [ ] Scheduled ≥3–4 days away from the r/rust post

---

## 5. dev.to (the bake-off article)

Sources: DEV editor/front-matter practice and cross-posting norms
(dev.to community guides; DEV Help via secondary coverage). The article
already exists at `docs/rust-wasm-3d-bake-off.md` (6.9 KB, in-repo).

### Hard norms

- **Max 4 tags**, lowercase, letters/digits only (`webassembly` not
  `WebAssembly`; `rust`, `webassembly`, `gamedev`, `webdev` are the
  four). First tag carries the most feed weight.
- Front matter drives everything: `title`, `published`, `tags`,
  `cover_image`, `canonical_url`, `series`. Title ≤250 chars.
- **`canonical_url`:** if the piece lives somewhere else first, set it —
  otherwise DEV's copy can outrank the original. Our original is the
  GitHub repo file; set `canonical_url` to
  `https://github.com/AIKitLLC/nebula-wasm/blob/main/docs/rust-wasm-3d-bake-off.md`
  …or deliberately make DEV the canonical home and keep the repo copy as
  the archive. **Recommendation:** DEV as canonical home (a GitHub blob
  is a poor canonical target for readers), repo file stays as the
  version-controlled source. Decide once; don't flip later.
- No review gate: an account can publish immediately. Sign in with
  GitHub; a completed profile (avatar, bio, website, GitHub link) is
  table stakes — blank profiles get no follows and fewer feed boosts.
- DEV's code of conduct applies; pure launch posts ("we shipped X, check
  it out") underperform and can be flagged as spammy — articles must
  teach. Ours is a benchmark write-up, which is the format that works.

### What performs for Rust/WASM on DEV

- Benchmarks and "we measured X ways to do Y" posts are a proven DEV
  genre; code blocks + tables + a strong cover image drive saves.
- Liquid embeds exist (`{% github … %}`) but plain links are safer for a
  cross-posted piece.
- A **series** ("Rust/WASM 3D, measured" — part 1: the bake-off; part 2:
  the packed-depth shadow map; part 3: a database as a data layer) gives
  the launch a second and third life and builds followers between posts.
- Engage in comments the first day; DEV's "Top" windows are 24h/week —
  publish **Tue–Thu, US morning**.

### The exact compliant format for OUR article

- Front matter: `tags: rust, webassembly, gamedev, webdev` ·
  `series: Rust/WASM 3D, measured` · cover image = the HARD reveal
  screenshot already in the repo README · canonical per the decision
  above.
- Body: the repo article as-is is close; add (a) a 3-line "what you'll
  learn" opener, (b) the live demo links near the top (DEV readers click
  through to try things), (c) a closing question to seed comments.
- Publish the article **before** the Reddit/HN posts: it becomes the
  linkable long-form that the r/rust post cites, and it starts the
  account's public history with substance instead of promotion.

### Top risks

1. Duplicate-content handling if canonical is set wrong (or not set).
2. Tag stuffing/mismatch → tags get folded or the post flagged.
3. Publishing all follow-ups at once — DEV's own guidance to orgs is to
   stagger (a few per week), not dump.

### Readiness checklist — dev.to

- [ ] Account created via GitHub; profile completed
- [ ] Canonical-home decision recorded (recommendation: DEV)
- [ ] Front matter set (4 tags, series name, cover image)
- [ ] Opener + demo links + closing question added to the article

---

## 6. Revised launch sequence

The prepared plan implicitly assumed "post everywhere at launch." The
rules say the opposite: **earn the accounts first, publish long-form
second, and let each community meet the project in its own native
format.** HN — the highest-variance channel — goes *last*, not first,
because its account gate is the slowest and its one-shot nature punishes
impatience.

| Phase | When (from 2026-12-11) | Action |
|---|---|---|
| 0. Warm-up | Weeks 1–4 | **HN:** Tony comments genuinely on threads in his areas (rulite, WASM, databases) — target 15–25 substantive comments; add profile email. **Reddit:** participate in r/rust (answers, discussion) and r/WebAssembly; appear in *What's Everyone Working On This Week?* 2–3 times with NEBULA progress notes (hand-written, screenshot-free per Rule 6's text-over-screenshots norm for code; demo links are fine in the megathread context). **No launch posts, no links-with-agendas.** |
| 1. dev.to | Week 2 | Create the DEV account (GitHub), complete the profile, publish the bake-off article (Series part 1). This is the canonical long-form everything else cites. |
| 2. r/rust | Week 3–4 | The reframed benchmark write-up (§3), Tue–Thu morning ET, after the megathread history exists. Modmail the mods first if the live Rule 7 Q&A leaves any doubt. |
| 3. r/WebAssembly | +3–4 days after r/rust | The WASM-angle text post (§4), after a live sidebar check. |
| 4. Show HN | Week 5+ (only when the account has real history) | Tue–Thu ~14:00–17:00 UTC, ≤80-char title, hand-written first comment, 3–4h blocked for the thread. If the account still feels thin, wait — HN allows a later, better shot; it does not reward an early, weak one. Second-chance pool exists; do not delete-and-repost under any circumstances. |
| 5. Follow-through | Ongoing | DEV series parts 2–3 (packed-depth shadow map; database-as-data-layer) spaced ~1/week; each gives Reddit/HN commenters somewhere substantive to land, and gives the awesome-wasm PR (already open, #422) and the eventual awesome-rust submission (needs ≥50 stars) a living project to point at. |

### What to change in the prepared texts (summary)

- **`show-hn.md`** → keep as a *fact sheet*. Replace the title with a
  ≤80-char option (§2); the first comment must be hand-written by Tony
  at ~120–180 words with ≤1 extra link. Do not submit before Phase 4.
- **`reddit-rust.md`** → reframe to the benchmark write-up (§3): table
  and switch triggers stay; rulite material cut to a footnote; add the
  upstream macroquad gap issues as the ecosystem-contribution hook;
  hand-write; post only after megathread warm-up.
- **`reddit-webassembly.md`** → shorten ~30%, WASM-angle first (§4),
  new title, hand-write, stagger after r/rust.
- **Bake-off article** → DEV-first publication with the front matter in
  §5; repo copy becomes the archive.

### One-line verdict per channel

- **dev.to:** ready almost now — the article fits the room; just front
  matter, profile, timing. *Lowest risk, do it first among the posts.*
- **r/WebAssembly:** ready after a live sidebar check + light presence;
  small room, modest but well-matched reach.
- **r/rust:** the highest-value *and* highest-removal-risk room; the
  reframe + warm-up are not optional.
- **Hacker News:** the prize channel and the only one that can currently
  refuse us at the door. Weeks of genuine membership first; then one
  careful shot.
