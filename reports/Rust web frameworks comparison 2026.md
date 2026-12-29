# Rust web frameworks comparison 2026

Axum vs. Actix-web vs. Rocket for the `tabby-finance` API, judged against the
project's stated priorities: standardized conventions (NestJS-style),
consistent/reliable setup, open-source collaboration where standards are
pre-decided, a Scalar docs endpoint, and a starting API of only
`GET /` (JSON) + `GET /health` that must grow into a finance API.

Method note: the research subagents attempted for this report timed out
repeatedly (7/7 attempts), so this report was built directly from primary
sources — crates.io release/download data fetched 22 Dec 2026, docs.rs, and
official framework docs — plus reputable 2025–2026 comparisons where noted.
SEO/marketing claims are flagged as such. No code was written.

## Recommendation

**Actix-web 4.24** — it is the only candidate that scores well on *all* of
the project's stated criteria at once: a pragmatic, batteries-included
default set, the largest mature Actix ecosystem, the fastest current release
cadence, top-tier synthetic performance, and Scalar support on par with the
others. Rocket is the close second if pure convention/ergonomics and the best
tutorial dominate and single-maintainer risk is acceptable; Axum is the
choice only if ecosystem momentum and Tower/Tonic reuse outweigh having to
author your own conventions.

What would flip the recommendation:

- **Flip to Rocket** if "one coherent, imposing style with the best docs"
  outweighs maintenance risk — and you pin stable 0.5.4 (0.6 is still RC).
- **Flip to Axum** if you expect gRPC/Tonic, heavy reuse of Tower middleware
  across services, or a large external contributor pool drawn by momentum,
  and you are willing to write down and enforce your own stack conventions
  in a project template.
- **Reopen the set** if NestJS-style dependency injection, modules, and
  decorators are must-haves: none of the three provides them. That would
  point at an application framework (e.g. Loco on Axum) or a NestJS-style
  layer on Axum, not at a better pick among these three.

## Verified snapshot (crates.io, 22 Dec 2026)

| | Axum | Actix-web | Rocket |
|---|---|---|---|
| Latest stable | 0.8.9 — 14 Apr 2026 | 4.24.2 — 18 Dec 2026 | 0.5.4 — 19 Nov 2026 |
| Newest (any) | 0.8.9 | 4.24.2 | 0.6.0-rc.1 — 21 Nov 2026 |
| Maintainer | Tokio org (tokio-rs/axum) | Actix org / team (Rob Ede et al.) | Sergio Benitez (single maintainer) |
| Min. Rust | 1.80 | 1.89 | 1.89 (0.5.4); 1.95 (0.6 RC) |
| Total downloads | ~699M | ~97M | ~15.7M |
| Recent downloads | ~216M | ~14.9M | ~2.0M |
| Own description | "ergonomics and modularity" | "powerful, pragmatic, extremely fast" | "usability, security, extensibility, and speed" |

Reading the table honestly:

- **Axum's download lead is real but inflated** by transitive use (other
  frameworks are built on it, e.g. Loco). Its 0.8 line was released roughly
  monthly through Dec 2025, then 0.8.9 in Apr 2026 with nothing since —
  healthy, but not the most active line right now.
- **Actix-web 4.x is hyperactive**: 4.19.0 → 4.24.2 in about five weeks
  (Nov–Dec 2026), on a 4.x line stable since 2021. Frequent minor releases
  are a sign of life, not instability, for a 4.x line.
- **Rocket has a genuine gap in its history**: 0.5.1 shipped May 2024, then
  nothing until 0.5.2 in Oct 2026, followed by a burst (0.5.3, 0.5.4, and
  0.6.0-rc.1 within days). The recent activity is encouraging, but 0.6 is
  still a release candidate at decision time and the project remains
  single-maintainer. The most stable, defensible Rocket choice today is
  0.5.4 — a choice that also means not adopting the 0.6 direction yet.

## Conventions and batteries-included: the discriminating axis

This is where the three actually differ, and it is the axis most 2026
"Axum by default" advice underweights.

| Concern | Axum | Actix-web | Rocket |
|---|---|---|---|
| Routing / handlers | Plain `async fn` + `Router::route` closures | `#[get("/…")]` macros, `web::` extractors | `#[get("/…")]` macros, type-safe request guards |
| Middleware model | Tower `Service`/`Layer` (tower-http) | Own `Transform` middleware (actix-cors, actix-session, tracing-actix-web, …) | Fairings (request/response lifecycle hooks) |
| Config | BYO (env vars by convention only) | BYO (env vars) | `Rocket.toml` first-class |
| Cookies / sessions | BYO (tower-sessions, …) | First-party crates (actix-session, cookies on by default) | Built-in (private/secure cookies feature) |
| Compression / HTTP/2 / WebSockets | Opt-in features, BYO glue | **On by default** in 4.x default features | Features (http2 on by default) |
| Templating | BYO | BYO | First-party `rocket_dyn_templates` |
| Error handling | BYO (`IntoResponse`, custom error enums) | `HttpResponse` + `ResponseError`, catchers | Built-in catchers, `Responder` types |
| DI / modules / decorators | None | None | None |

Verdicts on opinionation:

- **Axum is deliberately a library, not a framework.** Its own docs and
  crate description ("modularity") make the point: no middleware system of
  its own, everything via Tower. That is freedom for one author and a
  *decision burden* for a team: CORS, logging, sessions, CSRF, error shape,
  config, and layout must each be chosen once, written down, and enforced —
  otherwise every contributor assembles a slightly different stack. Axum
  users who want NestJS-style structure end up building it themselves
  (there are NestJS-on-Axum projects for exactly this reason).
- **Actix-web is pragmatic and semi-opinionated.** Default features already
  turn on compression, cookies, HTTP/2, and WebSockets; `App`/`HttpServer`
  gives one obvious structure; the first-party ecosystem covers the common
  cases in Actix idiom. But it is not NestJS: you still assemble middleware
  and cross-cutting concerns from actix-* crates, and the actor-model
  history shows up in the runtime (`actix-rt`) and some API corners.
- **Rocket is the most convention-imposing of the three.** Route macros,
  request guards (compile-time-checked extraction/validation), fairings,
  catchers, `Rocket.toml`, and a single documented lifecycle mean a new
  contributor has essentially one way to write a handler, one way to add
  middleware, and one way to configure the app. This is the closest Rust
  analogue to "standards already set, no discussion" — at the cost of the
  macro-heavy style and smaller third-party ecosystem noted below.

## OpenAPI / Scalar: not a differentiator

Verified on docs.rs for `utoipa-scalar 0.4`: first-class `Servable`
integrations exist for **all three** — `actix-web` (≥4), `rocket` (≥0.5),
and `axum` (0.8). In each case the spec is generated by `utoipa` from
annotated handlers (`#[utoipa::path]`, `#[derive(OpenApi)]`, `ToSchema`)
and served, e.g. `.service(Scalar::with_url("/scalar", ApiDoc::openapi()))`
on Actix-web. Alternatives exist per framework (`rocket_okapi` for Rocket,
`aide` for Axum, `paperclip` for Actix-web), but the `utoipa` + Scalar path
is equally easy on all three. Scalar should therefore not drive the choice;
what matters is that whichever framework is picked, handlers are annotated
from day one.

## Performance: real, but not decisive for a finance API

- TechEmpower-style synthetic benchmarks consistently put **Actix-web
  first** among the three, Axum a close second (reported gaps range from
  3–8% in plaintext to larger JSON gaps in some write-ups — sources
  disagree on magnitude), and **Rocket trailing**, though still fast in
  absolute terms. Treat any single RPS number as measurement-specific, not
  a fact about your workload.
- A finance API will be database-, auth-, and upstream-bound. Framework
  dispatch differences in the single-digit-percent range are unlikely to be
  the bottleneck; choosing Actix-web removes performance as a future
  concern at no cost, but choosing Axum or Rocket would not either at this
  scale. Do not pick on benchmarks alone.

## Onboarding, docs, and ecosystem

- **Docs**: Rocket's Programming Guide is widely regarded as the best
  tutorial in Rust web development — a genuine advantage for new
  contributors. Axum's docs are excellent and example-rich; Actix's docs
  (`actix.rs` + examples repo) are good but cover a larger, older API
  surface. All three are far better documented than most ecosystems.
- **Ecosystem depth**: Axum ≫ Actix-web ≫ Rocket, by downloads and by
  number of examples, Stack Overflow answers, and third-party crates.
  Tower middleware (tower-http) is reusable in Hyper/Tonic services, which
  Actix middleware is not (an `actix_tower` bridge exists but is not the
  native path). Rocket's satellite crates (`rocket_db_pools`,
  `rocket_dyn_templates`, `rocket_ws`) are first-party and coherent, but
  there is less third-party material to copy from.
- **Error messages**: Axum's plain-function handlers tend to produce the
  clearest compiler errors. Macro-heavy Actix-web and especially Rocket
  produce harder-to-read errors when guards/extractors go wrong, and
  Rocket's compile-time type safety, while a feature, means more upfront
  friction for newcomers.
- **Testing**: all three have good first-party test support
  (`actix_web::test`, `tower::ServiceExt` + `reqwest`-style clients for
  Axum, `rocket::local::blocking::Client` for Rocket). No differentiator.

## Per-framework pros / cons

### Axum 0.8
**Pros**: Tokio-team maintained; plain `async fn` handlers are the easiest
to read and to explain; Tower middleware is the largest, most reusable
ecosystem in Rust web (CORS, tracing, timeouts, rate limiting); by far the
most momentum/examples/hiring signal; Scalar via utoipa is clean.
**Cons**: Minimal by design — the least NestJS-like of the three; every
cross-cutting concern is a separate crate decision your project must
standardize itself; no DI/modules/decorators; layer-ordering rules are a
known sharp edge; still 0.x (breaking changes possible, though 0.8 has
been steady since Jan 2025).

### Actix-web 4.24
**Pros**: Batteries-included defaults (compression, cookies, HTTP/2,
WebSockets on); mature first-party ecosystem for the common cases;
fastest in synthetic benchmarks; most active release cadence of the three
right now; Scalar via utoipa is one line; largest mature non-Axum
ecosystem.
**Cons**: Macro-heavy, framework-specific API with actor-model legacy
(`actix-rt`, non-`Send` worker corners); middleware does not plug into
Tower natively; still assemble-your-own for sessions/auth/CORS policy;
no DI/modules/decorators; error types and extractor model have a steeper
learning curve than Axum.

### Rocket 0.5.4 (0.6 is RC)
**Pros**: Most convention-imposing — the closest to "pre-decided
standards"; type-safe routing and request guards catch mistakes at compile
time; built-in cookies/config (`Rocket.toml`)/catchers; by far the best
tutorial/docs for onboarding; coherent first-party satellite crates.
**Cons**: Single maintainer with a 2024–2026 release gap (recent burst is
encouraging but 0.6 is still RC); smallest ecosystem/downloads by a wide
margin (2.0M recent vs. 14.9M / 216M); macro-heavy error messages;
trails on raw throughput; third-party middleware/fairing ecosystem is
thinnest.

## Bottom line

If the deciding value is *conventions and contributor onboarding above
all else*, pick **Rocket 0.5.4** and accept the maintainer/ecosystem risk
explicitly. If the deciding value is *ecosystem momentum and Tower
reuse*, pick **Axum 0.8** and budget real work to authoring your own
convention layer (template, stack choices, contribution guide). For
**Actix-web 4.24**, you get most of the convention benefit and most of the
maintenance/ecosystem benefit, with only the performance and momentum
crown going to rivals that don't matter much for this project. That
balance is why Actix-web is the recommendation — it is the pick that
leaves the fewest future re-decisions on the table.

Sources: crates.io API (`axum`, `actix-web`, `rocket`, fetched 22 Dec
2026); docs.rs `utoipa-scalar` 0.4; official docs — rocket.rs Programming
Guide, actix.rs, axum (tokio-rs); TechEmpower summaries and 2025–2026
comparisons (CODERCOPS, Rustify, Encore, DevPlaybook) for benchmark and
ergonomics characterizations, where magnitudes are reported as ranges
because sources disagree.
