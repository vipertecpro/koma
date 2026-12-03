# Realtime: a Pusher client of our own

Messages need to feel live: a new message appears without a refresh, you see someone typing, and
"Seen" turns up under what you sent. This chapter builds the base every live feature stands on: a
WebSocket server that speaks the Pusher protocol, a small client written for Koma, and the rules
that decide who may listen to what.

## Three facts, checked against the docs

An earlier review made three claims. Each was checked in the Laravel for Rust 0.1.5 docs before
anything was built on it:

| Claim | What the docs say |
|---|---|
| The built-in Reverb server is for local use | True. `websockets.md` says "This server is for local development" and, under Production, that `reverb:start` "runs in a single process, keeps all connections and channel state in memory, and does not scale across multiple servers". |
| Laravel Echo needs pusher-js | True. `broadcasting.md` installs Echo with `npm install @laravel/echo-react laravel-echo pusher-js`. pusher-js is on Koma's banned list, so Echo is out. |
| There's no push channel for Firebase | True. Notifications deliver over mail, SMS, Slack and package channels; nothing in 0.1.5 speaks to Firebase or APNs. Phones hear about messages while the app is open (this chapter) and the notifications track decides what happens when it isn't. |

## The Pusher protocol in one screen

Reverb, Pusher, Soketi and Ably's Pusher adapter all speak the same protocol over a WebSocket.
Every frame is JSON with an `event`, usually a `channel`, and `data`, which is itself a JSON
string:

```json
{"event":"pusher:connection_established","data":"{\"socket_id\":\"925559207.1\",\"activity_timeout\":30}"}
```

The conversation from the client's side:

1. Open `wss://host:port/app/{key}?protocol=7`. The server answers `pusher:connection_established`
   with a **socket ID** and how long it tolerates silence.
2. For a **private** (`private-…`) or **presence** (`presence-…`) channel, ask the app to sign the
   socket ID and channel name. The app checks who you are and returns `{"auth": "key:signature"}`,
   an HMAC made with the secret only the server holds. Public channels need no signature.
3. Send `pusher:subscribe` with the channel and the signature. The server checks the HMAC itself
   (it never sees Koma's database or sessions) and answers `pusher_internal:subscription_succeeded`.
4. Events then arrive on the channel. Presence channels also send the member list and
   `member_added` / `member_removed`, and accept **client events** (`client-typing`) that go
   straight to the other subscribers without touching the app.
5. Either side sends `pusher:ping` after a quiet spell; the other answers `pusher:pong`.

Koma uses only step 2's private channels, one per fan, and turns client events off. The section on
channels below explains why.

## The client: `packages/ui/src/realtime.ts`

About 300 lines with no dependencies, shared by the website and the app's web view. The pieces
worth reading:

**Signing.** The client never knows how to sign; it is handed an `authorize(socketId, channel)`
function. The website POSTs to `/broadcasting/auth` with its session
([`resources/js/realtime.ts`](../resources/js/realtime.ts)); the app POSTs to its own PHP, which
asks Koma with the phone's token. A subscription that comes back while the connection was
replaced is dropped, because its signature names the old socket ID.

Signing usually fails for a passing reason: a network blip, an expired XSRF cookie, a `429`. So a
failed signature emits `subscription_error` and asks again, after 1, 2, 4, 8 and 16 seconds, as
long as the same connection and the same channel last. After six tries it stops until the next
reconnect. Meanwhile the channel isn't subscribed, and the pages poll (below).

**Heartbeat.** Every frame received resets a timer set to the server's `activity_timeout`. When it
fires, the client pings; if nothing arrives within 30 seconds the line is dead. A dead TCP
connection never finishes its close handshake, so the client doesn't wait for `onclose`: `drop()`
detaches the socket and reconnects at once.

**Reconnecting.** Close codes carry meaning in the protocol: 4000–4099 mean "never try again"
(a wrong key, an origin the server refuses), 4200–4299 mean "come straight back", anything else
backs off. The backoff doubles from one second to thirty, and the client waits a random point in
the upper half of that window:

```ts
const base = Math.min(MAX_BACKOFF, 1000 * 2 ** this.attempts);
const delay = code >= 4200 && code < 4300 ? 0 : base / 2 + (base / 2) * random();
```

The jitter matters on the server's side: after a restart, a thousand clients that all waited
exactly two seconds would arrive in the same millisecond. After reconnecting, the client signs and
subscribes to every channel again, since the new socket has a new ID.

**Trusting the sender.** The client also handles presence channels and client events, for later
features such as watch parties. On a presence channel Reverb stamps each client event with the
sender's `user_id`, taken from the signed member data, and the client copies that stamp over
anything the payload claims, so a browser can't speak as someone else.

**React.** [`useRealtime.ts`](../packages/ui/src/useRealtime.ts) keeps one connection per page,
counts how many components hold each channel (the last to leave unsubscribes), and offers
`useResume`, which reconnects at once and refetches when a page comes back into view.
`reconnect()` only acts when the client has given up (`unavailable` with no socket), so a resume
never tears down a connection that's still being made.

`useSubscribed(channel)` is `true` only while the connection is up **and** that channel's
subscription succeeded. Pages decide whether to poll with it, not with the connection state: a
socket that's connected but couldn't sign the channel hears nothing, so it must count as no socket.

The tests ([`realtime.test.ts`](../packages/ui/src/realtime.test.ts), `npm test`) drive the client
with a fake socket and fake timers: the URL, signing, presence members, sender stamps, ping and
pong, the exact backoff delays, fatal errors, signing again after a failure, and unsubscribing.

## Signals, never bodies

Every subscriber on a channel receives the same payload, and the socket server sees all of it. So
Koma's broadcasts say *that* something happened, never *what* was written:

```json
{"event":"message.sent","channel":"private-users.7","data":"{\"conversation_id\":12,\"message_id\":4810}"}
```

The page then fetches the message over HTTPS, through the same membership check as every other
request. This has three payoffs: a hosted socket service never holds a message body, a channel
that's somehow over-shared leaks nothing readable, and the HTTP route stays the single place where
"may you read this?" is answered.

## Who may listen: `src/routes/channels.rs`

```rust
pub fn routes(channel: &mut Channels) {
    channel.via("reverb");
    channel.private("users.{user}", own_channel);
}

async fn own_channel(Params(user): Params<i64>, Authenticated(me): Authenticated<User>) -> bool {
    me.id == user
}
```

There is one channel: `private-users.{id}`, a fan's own. Only that fan may subscribe, and
everything live reaches them there: new messages, requests, typing, read receipts and unread counts.

The obvious design is a channel per conversation, and it has a flaw. A signature is checked once,
when the socket subscribes; the server never asks again. Remove someone from a group and their open
socket keeps hearing the group's channel until it disconnects, which could be hours. So Koma works
out who should hear about something **when it happens**: the server reads the conversation's
current members and sends one signal to each member's own channel. A removed member stops hearing
the moment the database says so, and a request nobody has accepted yet hears nothing at all.

The same reasoning turns client events off (`REVERB_APP_ACCEPT_CLIENT_EVENTS_FROM=none`). Typing
indicators go through the app (`POST /messages/{id}/typing`), so the membership check, the throttle
and, later, blocking all apply to them like everything else. A typing signal is tiny and sent at
most every few seconds, so the round trip costs little.

Both doors mount the same channels as an ordinary handler, `channels::grants()`: the website's
`POST /broadcasting/auth` in `src/routes/web.rs`, with sessions and CSRF, and the app's
`POST /api/v1/broadcasting/auth` in `src/routes/api.rs`, behind the token guard. One set of rules,
two doors. The website's door isn't registered with the framework's `routing.channels`, because
that route can't take middleware, and both need two:

- the `channel-grants` bucket (30 a minute per fan, shared by both doors). A page asks once per
  connection and again after each reconnect, so only a script runs into it;
- `realtime_grants`, which refuses with a `403` while the `reverb` connection has no key or secret,
  as in production today. Without it the framework fails inside the handler with a `500`. Clients
  are told `realtime: null` and don't ask, but a stale tab or a script may; the page's `authorize`
  throws on the `403`, the channel stays unsubscribed, and `useSubscribed` keeps the page polling.

`channel.via("reverb")` signs with the Reverb (Pusher) credentials whatever
`BROADCAST_CONNECTION` says. A developer can send broadcasts to the log and keep subscriptions
working, and the tests check real signatures without a server running.

[`tests/realtime.rs`](../tests/realtime.rs) proves a fan can't join another fan's channel, through
either door, and that guests and made-up channel names get nothing.
[`tests/messages.rs`](../tests/messages.rs) proves signals reach only a conversation's current
members: not someone who left, was removed, or hasn't accepted a request.

One gap remains, and it's the same one the per-conversation design would have had, only smaller.
A socket that subscribed to `private-users.7` stays subscribed after that fan is banned, signs out
or has the token revoked, until the socket closes. Reverb has no way to revoke a subscription from
the app. What it keeps hearing is ids (`conversation_id`, `message_id`), and every fetch for the
content goes through a session or token that no longer works, so nothing readable leaks.

## The page side

`HandleInertiaRequests` shares `realtime` (key, host, port, scheme, path) with signed-in pages, or
`null` while broadcasts go to the log or nowhere; pages then simply don't connect. The Content
Security Policy adds the socket's origin to `connect-src`, so the browser allows the connection
and nothing else. Requests from the page carry the tab's socket ID (`X-Socket-ID`, through
Inertia's `socketId.resolveUsing`), so a broadcast sent `to_others()` skips the tab that caused it.

### When there's no socket

A live connection is an improvement, never a requirement:

- **A dropped socket reconnects** with backoff and jitter, and at once when the tab comes back to
  the front.
- **Missed signals are fetched by cursor.** When the state returns to `connected`, or the tab
  comes back, a page asks the server for what changed since the last thing it holds. A
  conversation asks for every message after its newest one. See
  [chapter 23](23-messages.md#live-and-without-a-live-connection).
- **No socket at all** (realtime off, the server down, a network that blocks WebSockets, or a
  channel that couldn't be signed): pages poll instead, every 10 to 30 seconds depending on the
  page, and only while the tab is visible. Everything else is plain HTTP, so the website keeps
  working.

## The app

The phone app is being rebuilt natively (NativePHP's SuperNative screens, with no web view), so it
doesn't run this JavaScript client. It reaches messages through `/api/v1` and stays current
without a socket. While it's in front it polls `GET /api/v1/conversations/pulse`, a version and
the unread totals from one index range, and asks again on resume. When the version moves, it
reloads the list or catches the open conversation up with `?after=`. Chapter 23 lists the
endpoints.

`POST /api/v1/broadcasting/auth` stays. It signs a subscription with the phone's token, and a
native socket (through a plugin) can use it later. Messages arriving while the app is closed are
the notifications track's job.

## Running it locally

```ini
BROADCAST_CONNECTION=reverb
REVERB_APP_ID=koma
REVERB_APP_KEY=any-random-key
REVERB_APP_SECRET=any-random-secret
REVERB_HOST=koma.test
REVERB_PORT=8080
REVERB_SCHEME=https
REVERB_SERVER_TLS_CERT="~/Library/Application Support/Herd/config/valet/Certificates/koma.test.crt"
REVERB_SERVER_TLS_KEY="~/Library/Application Support/Herd/config/valet/Certificates/koma.test.key"
REVERB_APP_ACCEPT_CLIENT_EVENTS_FROM=none
```

Then `laravel reverb:start --debug` next to `laravel dev`. Herd serves Koma over HTTPS, and a page
served over HTTPS may only open `wss://`, so Reverb borrows Herd's certificate for the site.

## What it costs

`benchmarks/scenarios.txt` signed a subscription as a signed-in fan (`channel_auth`), which is the
work every page load adds: a session lookup and one HMAC. The scenario is retired now that grants
have a bucket, since one client would measure the limiter. On the development Mac it served about
22,500 signatures a second with a p95 of 2.8 ms (`benchmarks/results/2026-12-03-channel_auth+…`),
inside the house budget of 60 ms and 1,000 a second.

A first run measured 1,500 a second with a p95 of 63 ms. That build came from the build directory
every copy of koma shared at the time, so it may not have been this copy's code at all. Since then
each copy builds in its own directory (`.cargo/config.local.toml`, rulebook section 6), and the
numbers above come from that.

## Production: the owner's decision

The code is the same for every option below; switching is configuration only.

| Option | What it takes | Trade-offs |
|---|---|---|
| **A. `reverb:start` behind a proxy** on a server Koma controls | nginx or Caddy terminates TLS and forwards `/app` to Reverb on loopback; set `REALTIME_HOST/PORT/SCHEME` to the proxy's public address | No vendor and no quota. But the docs call this server local-only: one process, state in memory, no scaling across servers, no supervisor. A restart drops every connection (clients come back within seconds, with jitter). |
| **B. A hosted Pusher-compatible service**: managed Reverb on Laravel Cloud, or Pusher Channels | Point `REVERB_HOST` at the service's API host and `REALTIME_HOST` at its socket host (Pusher: `api-mt1.pusher.com` and `ws-mt1.pusher.com`, port 443, `https`) | The documented production path; TLS, scaling and uptime are theirs. Costs grow with connections and messages, and quotas cap a busy live chat (the plan's worry for M7). Because Koma sends signals rather than bodies, the provider never holds message text. |

**Recommendation: B, managed Reverb on Laravel Cloud, for messages now.** It is what the framework
documents for production, messages send a handful of tiny signals per conversation, and nothing
private passes through it. Revisit at M5/M7, when calls and live streaming bring a server with a
public IP anyway: at that point a production-grade Pusher-protocol server (Laravel's own Reverb
for PHP, or Soketi) can run beside the media server under option A's proxy, with no change to
Koma's code. Until the owner decides, nothing is deployed and local development uses `reverb:start`.

The variables, for either option:

| Variable | Used by | Meaning |
|---|---|---|
| `BROADCAST_CONNECTION=reverb` | server | Publish to the Pusher-protocol server (anything else turns realtime off for pages) |
| `REVERB_APP_ID`, `REVERB_APP_KEY`, `REVERB_APP_SECRET` | server | The app's credentials; the secret never leaves the server |
| `REVERB_HOST`, `REVERB_PORT`, `REVERB_SCHEME` | server | Where Koma publishes events |
| `REALTIME_HOST`, `REALTIME_PORT`, `REALTIME_SCHEME`, `REALTIME_PATH` | browsers and the app | Where clients connect, when that differs from where Koma publishes |
| `REVERB_APP_ACCEPT_CLIENT_EVENTS_FROM=none` | Reverb (option A) | Refuse client events; a hosted service has the same switch in its dashboard |
