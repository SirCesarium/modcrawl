# Architecture Overview

`web/` builds the public site: the landing page and the documentation for
modcrawl. It is a prerendered SvelteKit app built with
`@sveltejs/adapter-static`, so every route is generated at build time and
nothing runs on a server at request time.

The documentation is not authored here. `vite.config.ts` compiles the Markdown
in `../docs/` with mdsvex, so those files are the source of truth for `/docs/*`.

## Directory Structure

| Path                      | Contents                                                                                                                                                                                                                                                                                 |
| ------------------------- | ---------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- |
| `src/routes/`             | Prerendered pages: the landing page, `/docs`, and `/docs/[slug]`. The `+server.ts` endpoints in `llms.txt`, `llms-full.txt`, `rss.xml` and `sitemap.xml` are prerendered too.                                                                                                            |
| `src/lib/app/components/` | Atomic UI with no domain logic: `Button`, `Input`, `TextInput`, `NumberInput`, `FileInput`, `Badge`, `Icon`, `Code`, `Typography`, `Typewriter`, and the Prism setup in `prism.ts`.                                                                                                      |
| `src/lib/app/widgets/`    | Feature blocks composed from components: `AppBar`, `HomeSections`, `DownloadsModal`, `PlatformMarquee`, `ScrollHint`, `PageBackdrop`, `Logo`.                                                                                                                                            |
| `src/lib/app/docs/`       | Everything the Markdown pipeline needs: `DocsMarkdownLayout`, the `Heading1`–`Heading4`, `Table`, `Link`, `Rule`, `DocArticle`, `DocCard`, `DocsSidebar`, `DocsPager`, `CodeToolbar`, `CornerMarks`, the `remark-alerts` plugin and its test, plus `loader.ts`, `nav.ts` and `types.ts`. |
| `src/lib/app/seo/`        | Meta tags and structured data: `Seo.svelte`, `site.ts`, `schema.ts`, `xml.ts`, `datetime.ts`.                                                                                                                                                                                            |
| `src/lib/app/logo/`       | The three.js scene behind the logo: `scene.ts`, `objects.ts`, `webgl.ts`, `config.ts`, `assets.ts`.                                                                                                                                                                                      |
| `src/lib/app/backdrop/`   | The animated `starfield.ts` backdrop.                                                                                                                                                                                                                                                    |
| `src/lib/app/utils/`      | Small browser helpers, currently `device.ts`.                                                                                                                                                                                                                                            |
| `src/lib/assets/`         | Static assets imported by the app, not files served from `static/`.                                                                                                                                                                                                                      |

## Import Direction

```text
routes -> widgets -> components
routes -> docs    -> components
routes -> seo, utils
docs   -> seo
```

`routes/` is the composition layer and may import from any tier. A widget may
import another widget when they are siblings, as `HomeSections` does with
`PlatformMarquee`. Nothing outside `routes/` imports from `routes/`.

Today there is one deviation: `components/Code.svelte` imports
`docs/CodeToolbar.svelte`. Fixing it means moving `CodeToolbar` down a tier or
inlining it, which is a change for its own commit.

## Import Aliases

Declared in `vite.config.ts` (`resolve.alias`) and mirrored in `package.json`
(`imports`):

| Alias                                                                                                  | Resolves to         |
| ------------------------------------------------------------------------------------------------------ | ------------------- |
| `#app/components`, `#app/widgets`, `#app/docs`, `#app/seo`, `#app/logo`, `#app/backdrop`, `#app/utils` | `src/lib/app/<dir>` |
| `#lib/*`                                                                                               | `src/lib/*`         |
| `#core/*`                                                                                              | `src/lib/core/*`    |

`#core` has no code behind it yet. A new directory under `src/lib/app/` also
needs a branch in the `resolve.alias` regex, or the import will not resolve.

## Documentation Pipeline

- `docsWatcher` adds `../docs` to the Vite watcher and triggers a full reload
  when a page or `index.json` changes. `server.fs.allow: ['..']` lets the dev
  server read outside the Vite root.
- mdsvex handles `extensions: ['.svelte', '.md']`, wraps each page in
  `DocsMarkdownLayout.svelte`, runs `remarkAlerts`, and highlights code with
  `highlightCode` from `components/prism.ts`.
- Prerendering runs with `strict: true`, so an internal link that points to a
  missing route fails the build instead of shipping a dead link.

## Tests

`vite.config.ts` defines two Vitest projects, and both run in `bun run test`:

| Project  | Environment                 | Picks up                                   |
| -------- | --------------------------- | ------------------------------------------ |
| `client` | Chromium through Playwright | `src/**/*.svelte.{test,spec}.{js,ts}`      |
| `server` | Node                        | every other `src/**/*.{test,spec}.{js,ts}` |

`expect.requireAssertions` is on, so a test that asserts nothing fails.

## Conventions

Svelte 5 with runes, forced in `vite.config.ts` for every file that is not
Markdown or a dependency.
