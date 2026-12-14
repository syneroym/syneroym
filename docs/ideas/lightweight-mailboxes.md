---
status: exploring
---
# Lightweight mailboxes: knocks and availability windows

*Reader: developers.*

This is an idea, not a plan. Nobody has decided to build it.

## Summary

A service on a phone or a battery device sleeps most of the time. Today its
mailbox ([ADR-0026](../decisions/0026-receiver-chosen-mailbox.md)) holds whole
sealed messages for it. This idea adds a light second mode: the mailbox holds
only a **knock**, a small note that says "this peer wants to reach you".

With knocks:

- A mailbox can run on a cheap, low-compute node. It stores one small row per
  sender, not every message.
- Two sides can arrange to be online at the same time. So calls that the
  current mailbox cannot carry still get through: calls that return data,
  calls made on behalf of another caller, large payloads, and the first
  contact in Conversation.
- A phone can tell its owner "someone wants to reach you" with a local
  notification. No push service of any kind is involved.

Knocks do not replace the current mailbox. A service chooses `full`, `knock`,
or both.

## Problem

1. **The current mailbox is heavy.** It stores sealed messages up to 64 KiB
   each, keeps a queue per receiver for 30 days, and does fair eviction. In
   practice it runs on a node of someone else, from the registry's open list or
   by passport.
2. **It carries only fire-and-forget calls.** A call must opt in, carry an
   idempotency key, return no data, carry no `on_behalf` proof, and be at most
   64 KiB sealed. Every other call needs both sides online together. Two
   phones that sleep at different times may never be online together.
3. **Nothing wakes a sleeping phone.** The receiver pulls its mailbox at start,
   every 60 seconds while it runs, and on `security.mailbox-pull-now`. When the
   OS has suspended the app, nothing runs at all. The deferred backlog has the
   row "Who wakes a sleeping phone is open".

## Terms

- **Knock:** a signed, sealed note from a sender service to a receiver service,
  left at the receiver's mailbox. It carries a hint code and, optionally, an
  availability window. It carries no call data.
- **Hint code:** one value from a fixed list that says why the sender knocks,
  for example `message-waiting`, `call-waiting`, `quote-waiting`,
  `first-contact`, `awake`. A fixed list, not free text, keeps knocks small and
  keeps spam out of notifications.
- **Availability window:** a promise "I can be reached directly from T1 until
  T2". It is a promise about the future, not a record of the past.
- **Mailbox mode:** `full` (the current mailbox, which holds sealed messages),
  `knock`, or both.
- **Eligible call:** a call that the current mailbox may hold (see Problem,
  point 2).
- **Wake channel:** a way to make a sleeping device check its mailboxes: the
  app open in the foreground, or a background run on a timer.
- **Push service:** a server that keeps a connection to a device and can wake
  an app on it, for example APNs (Apple), FCM (Google), a Web Push service of a
  browser vendor, or a UnifiedPush server. This idea uses none of them.

## Goals and non-goals

Goals:

- A mailbox mode that needs little storage and compute.
- A way to bring two sleeping devices online together, for any kind of call.
- Phones, and also headless battery devices such as a Raspberry Pi on solar.
- No central server, neither run by Syneroym nor by a platform vendor.

Non-goals:

- Replacing the `full` mode.
- Any push service: APNs, FCM, Web Push or UnifiedPush. See "Wake channels"
  for why.
- Waking a device sooner than its own timer or its owner allows. A knock waits
  until the device checks.
- Content inside a knock. A knock never carries call data.

## Design

### 1. Modes: the mailbox offers, the service asks

- A mailbox advertises the modes it offers: `full`, `knock`, or both. A
  low-compute mailbox may offer only `knock`.
- A service declares the modes it wants in its manifest.
- Deploy refuses a mismatch, for example a service that wants `full` with a
  mailbox that offers only `knock`.
- The signed service record states the modes the service gets, in the existing
  `mailbox` field. A sender reads it there.
- Quotas apply to each mode. A knock-only mailbox can hold many more receivers
  for the same storage.

### 2. The knock

A knock holds:

| Field | Meaning |
| --- | --- |
| sender | The sender service's member master DID and its instance certificate, as in a deposit today |
| receiver | The receiver service |
| hint code | Why the sender knocks |
| window | Optional `{ from, until }` |
| created at, expires at | When the knock was made and when it becomes meaningless |
| signature | By the sender's instance key |

- The hint code and the window are sealed to the receiver's mailbox key, the
  same key that seals deposits today (ADR-0026, A2). The mailbox sees only the
  sender, the receiver and the times, as with a deposit.
- The mailbox keeps **one row per (sender, receiver) pair**. A new knock from
  the same sender replaces the older one. So storage grows with the number of
  peers, not the number of messages.
- The mailbox takes the sender identity from the verified caller, never from
  the request body, as for deposits.
- A knock gets no delivery receipt. It is a hint, not a message. The real call
  still goes directly, or through a `full` deposit.

### 3. The sender's rule

The sender's choice depends on the receiver's modes and on the call:

| Receiver modes | Eligible call | Other call (returns data, `on_behalf`, large, first contact) |
| --- | --- | --- |
| `full` only | Deposit (today) | Direct retries only (today) |
| `knock` only | Knock. Keep the call in the outbox. Retry directly inside the receiver's window. | Same as the eligible call |
| `full` and `knock` | Deposit. The deposit also counts as a knock with hint `message-waiting`. | Knock. Keep the call in the outbox. Retry directly inside the receiver's window. |

A sender that is itself a sleeper puts its own window in the knock, so the
receiver knows when it can call back.

### 4. The receiver: checking and answering knocks

When the device wakes for any reason, it pulls knocks for every service it
hosts, in the same pass as the current mailbox pull.

Each knock is checked like a deposit: the signature and the sender's
certificate must verify, and the sender must not be revoked. Then the device
sorts knocks into two groups:

- **Known senders** (contacts, or callers the service admits): handled by the
  device policy (section 7).
- **Strangers:** go to a quiet "requests" list. They never cause a
  notification. This stops anyone who can knock from buzzing the owner's phone.

To a known sender, the receiver answers with a knock back that carries hint
`awake` and its own window: "I am awake until T2". This is the "I am awake"
message of the first outline. It goes to the sender's mailbox only. A sender
with no mailbox is always online, so the receiver just calls it directly.

The window tells only admitted peers when the device is online. Strangers get
no window.

### 5. The availability window

- A device opens a window when it comes online: in the foreground, or for a
  short background run.
- While the app is in the foreground, the device keeps extending the window
  and sends a new `awake` knock when the end moves a lot.
- A sender with a call waiting retries directly inside the window. Outside it,
  the sender does not retry. This saves battery on both sides.
- A window is a promise, not a guarantee. A call inside a window can still
  fail, and the outbox retries as it does today.

Example, two phones A and B:

1. A wants to send B a quote request. The call returns data, so it is not
   eligible. A knocks at B's mailbox with hint `quote-waiting` and window
   "A is in the foreground until 14:30".
2. B wakes in the background at 14:10, pulls the knock, and sees that A is a
   contact. B shows a local notification: "A wants to reach you, until 14:30".
3. B's owner opens the app. B is now online and calls A directly inside A's
   window. If A has already gone to sleep, B knocks back with `awake` and its
   own window.
4. A's call reaches B directly while both are online.

### 6. Wake channels

The device always pulls its knocks itself. Nothing outside the device can wake
it. One wake of the device serves every service it hosts.

Wake channels:

1. **The app in the foreground.** The device is online. It needs no wake. The
   waiting room (section 8) keeps it there while a peer is expected.
2. **A background run on a timer.** A native app asks the OS for periodic
   background runs. On Android the shortest period is 15 minutes, and Doze mode
   delays it more. On iOS the OS decides when to run, which can take hours. A
   headless device uses its own timer, for example a real-time clock.

So the delay from a knock to the owner's notification is the time to the next
background run, or until the owner opens the app. This idea accepts that delay.
The availability window makes the most of the time when both sides are online.

A web app in a browser gets no background runs on iOS, and only rare ones in
Chrome on Android. A phone node that runs as a web app (reached over WebRTC)
therefore checks knocks only while the owner has it open.

Not used, and why:

- **APNs and FCM.** Only the holder of the app publisher's key may push. For a
  super-app this means one central gateway for all services, run by whoever
  publishes the app. That goes against the P2P design, and a stranger's mailbox
  can never hold that key.
- **Web Push.** It needs no account, but it runs on the browser vendor's push
  service, which is central again. It must show a visible notification for
  every push, so the mailbox would need an allow list of the receiver's
  contacts. It reaches a web app, not a native app, so a native phone node
  would need a second, "doorbell" web app. That is too complex for what it
  gives.
- **UnifiedPush.** The phone keeps one connection to one push server. A
  separate mailbox for each service would mean one connection for each, or one
  chosen "home" push host that other mailboxes send to. Both are clumsy.

### 7. Device policy

Each device has a policy for knocks from known senders:

| Policy | What happens |
| --- | --- |
| `notify` | Show a local notification to the owner. Default on phones. |
| `auto-online` | Stay online for N minutes and send a window back. Default on headless devices. |
| `ignore` | Keep the knock in the list. Do nothing else. |

The policy can differ by hint code, for example `notify` for `call-waiting`
and `auto-online` for `message-waiting`.

A headless device, such as a Raspberry Pi on solar, has no owner on a screen.
It wakes on its own timer (for example a real-time clock), pulls knocks, and by
default comes online for a window. Notifying the owner on another device is not
part of this idea.

### 8. The waiting room

When the owner opens the app to meet a peer, the phone must not lock its
screen. If it locks, the OS suspends the app and the device goes offline again.

The whole app in the foreground is the waiting room. A small banner shows
"waiting for A, until 14:30". The device keeps the screen on with the official
API of each platform:

| Platform | API |
| --- | --- |
| Web, including the Hub | Screen Wake Lock API: `navigator.wakeLock.request('screen')` |
| iOS native | `UIApplication.isIdleTimerDisabled = true` |
| Android native | `FLAG_KEEP_SCREEN_ON` |

Navigation, recipe and video apps use these APIs, and store review accepts
them. No hidden video or game is needed to keep the screen on.

Rules:

- Hold the lock only while a peer is expected and the window is open.
- Release it when the peer arrives, when the window ends, or at a maximum wait
  time.
- Dim the screen while waiting.
- If the owner locks the phone or switches app, the lock ends. The device falls
  back to background runs on a timer.

## Abuse and privacy

- **Notification spam.** Strangers never cause a notification (section 4).
- **Mailbox quotas.** A knock-only mailbox limits receivers, senders per
  receiver, and the knock rate per sender. A repeated knock replaces the old
  row, so a flood costs one row.
- **What the mailbox learns.** It learns who knocks at whom and when, the same
  as for deposits today (ADR-0026, Decision 9). The hint code and the window
  are sealed.
- **Presence.** A window shows when a device is online. Only admitted peers get
  it.
- **Fake knocks.** A knock is signed by the sender's instance key, so a mailbox
  cannot invent one. The worst a mailbox can do is drop or delay knocks, as
  with deposits.

## What this reuses

- The mailbox role, its `register` and pull, verified caller identity, quotas
  and the `mailbox` record field ([ADR-0026](../decisions/0026-receiver-chosen-mailbox.md)).
- The mailbox key derived from the member master, and the sealed message
  format (ADR-0026, A2).
- The receiver's pull loop and `security.mailbox-pull-now`.
- The outbox with retries ([ADR-0023](../decisions/0023-durable-async-primitives.md)).
- Node-local wake for work after a pull ([ADR-0031](../decisions/0031-node-local-wake.md)).
- The mobile edge milestone (M10), which brings a native substrate to phones.

## Open questions

1. **Native node or web-app node on the phone.** A native node (M10) gets
   background runs on a timer. A web-app node, reached over WebRTC, needs no
   app store but checks knocks only while it is open. Which one does the phone
   build use, or both?
2. **The hint code list.** Which codes, and who owns the list: the platform, or
   each app?
3. **Numbers.** Knock lifetime, quotas for each mode, the shortest window, the
   maximum wait time in the waiting room.
4. **Record size.** The modes add a few bytes to the `mailbox` field. The
   record must still fit the 1000-byte limit of a BEP44 DHT item.

## Facts to verify before building

- How often iOS really runs background refresh for an app that the owner
  opens only a few times a day. This sets the real delay from knock to
  notification on iOS.
- Some iOS versions had a bug where the Screen Wake Lock did not work in a
  home-screen web app. Which versions?
- Safari may delete the storage of a web site that is not used for some days.
  Are home-screen web apps exempt? A web-app node keeps its keys and data
  there.
