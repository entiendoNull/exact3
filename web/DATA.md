# Data on the web

## Data layers and `app.ts`

Author app logic on the `Contract -> .ts -> Rust` ladder:

- **Declared HTTP reads and mutations:** write `source` blocks (`url`, `method`, `body json`, `header "Authorization" "Bearer {secret:name}"`) in Contract and call them from `resource` and `mutation` (`send`).
- **Durable local rows:** declare Contract `collection`s and write through closed `write` operations.
- **TypeScript (`app.ts`)** exports one named pure function per declared Contract source. Share helpers with named relative imports such as `import { label } from "./effects/label"`. Static web checks every imported `.ts` file inside the app, up to 256 KiB per file, and publishes the group as browser ES modules. Use declared Contract sources for HTTP mutations and authenticated requests. A keyed resource can call the same export for each item. For example, `resource answers = read(id) for id in ids as shape string` calls `read(id)` and returns answers in the order of `ids`.

### Porting an Exact 2 data module

Give each Contract source a named export in `app.ts`. For example, a call to `hello(n)` selects `export function hello(n: number)`. Move shared computation into local TypeScript modules. On the web those modules become ESM. The mobile TypeScript toolchain compiles app logic to `.ibc` for ibex3.

A mutation can also request a pure result from a named TypeScript export. For example, `send saved = formatDraft(draft)` calls `export function formatDraft(draft)` after the action commits. The reply must match the mutation’s declared shape. On success the mutation refreshes its resources and runs its `then` action.

Move each authenticated write from the old `answer` dispatcher to a declared HTTP source. The source owns the method, URL, headers and body. The action sends the mutation and its `refreshes` clause names the reads to reload. Express an optimistic local change as a Contract state or collection write and handle the mutation's pending and failure states in the UI.

A keyed read can use a declared HTTP source or a pure TypeScript export. Members retain their identity across reordering. Removing a key releases that member, and a late answer cannot replace a value after the key returns. Keep durable rows in a declared collection. For an offline outbox, store the pending edit and its retry ID together and reuse that ID when retrying the write. File access and native operations need their own host capabilities.

To port `copyText(value)`, use the clipboard package’s typed write operation and declare its write grant in `app.json`. See [Copy text on the web](../contract/reference/docs/recipes/native-module.md#copy-text-on-the-web).

### Reads and saves in a routed form

Use the declarative `outlet` when a screen owns the request. A fixed child of a route can declare a resource with arguments supplied by that route. In [the visits example](tests/routes/visits.contract) two copies of the section own different reads. Back restores the surviving visit's values. A conditional section, a hand-written loop or a child-local state key needs a different owner. Put that read on a stable ancestor and pass its result down.

Keep drafts in the editor. For a save that can outlive Back, pass in an action from the root. The [settings example](tests/routes/settings.contract) has four independent edits, one operation in flight and an explicit reload. It sends the loaded revision with each edit. Reload updates the saved snapshot and leaves drafts alone. A forced refresh covers the whole lifted resource family, so this example opens one editor at a time.

Losing a response leaves the write outcome unknown. Prefer retrying with the same operation key and payload if the endpoint supports idempotency. The example exercises a non-idempotent append instead. Its service scopes operation numbers to a single session and can atomically reject a still unseen request. Only use Resolve with that guarantee. A new tab or a page reload needs a new namespace. A durable outbox requires persistence before dispatch.

### Formatted replies and ordered history

Use plain `text` for live editable content. For a formatted response after publication, a service can send ordered runs of `{ text: string, strong: bool, code: bool }`. A Rust producer can call [`exact_markdown::reply_runs`](../markdown/src/reply.rs) on one complete message. It returns literal text for unsupported formatting and declines messages over 2,048 bytes. Render each run as text. Keep the choice of font and weight in the view. A link in a reply grants no action.

The [history example](tests/routes/replies.contract) fetches a page on demand and keeps eight entries. It validates the echoed feed and cursor, sequence order and run bounds before replacing visible state. More fetches the next page. Snapshot explicitly replaces history after expiry. This requires a history API. It cannot subscribe to a server that only sends events. The [browser tests](tests/routed-input-mutation-browser.test.mjs) supply example service responses for all three screens.

For an editor buffer, `exact check --strict --stdin` checks preview admission against that buffer and saved imports. For a web release, also run `exact --static-web build APP --out NEW_DIRECTORY`. A strict preview check alone cannot establish publishability.


## Follow a declared stream

The [reply viewer](tests/fixtures/live-replies/app.contract) follows a same-origin GET. In [app.json](tests/fixtures/live-replies/app.json), `event_streams.event.on_event` names the root action that runs once per decoded event. Set `idle_ms` to the longest expected gap between bytes. Send a comment heartbeat to keep an otherwise quiet connection open. This standalone web beta needs an unkeyed resource without arguments, a pointer, an Accept override or `keep`. Optional `on_open` and `on_end` callbacks take no arguments. Callbacks cannot refresh resources.

For the example, send HTTP 200 with Content-Type `text/event-stream`. End each record with a blank line.

```text
data: {"snapshot":true,"text":"Build started"}

data: {"snapshot":false,"text":"**Tests passed**"}

```

A malformed event stops this reader. Earlier commits remain visible. Refresh explicitly to reconnect. Use a new snapshot or a separate history request to recover a gap. The example preserves order within one connection. It offers no replay guarantee. Other targets refuse the stream declaration. Use the static web build to check this entry.

## Preview a selected Markdown document

Turn on `"web_live_markdown": true` in the manifest and use `text event.text markup="markdown"` outside repeated rows. The publisher includes the shared Rust reader only for a changing binding. The bundled server uses the recorded script digests and `'wasm-unsafe-eval'` on this page. On an external host use its recorded `reader_policies` header. If the reader is unavailable the original text stays visible. Links, images and values above 16 KiB or 512 pieces also stay literal. Use typed runs for feeds.
