---
status: exploring
---
# File-based backup: one node or one app

*Reader: developers.*

This is an idea, not a plan. Nobody has decided to build it. Nothing here is
tested yet. The statements about today's behaviour come from reading the code.

## Summary

Today Roym has its own backup. Each service writes its rows as JSON, and an
import puts them back through the running services. This idea replaces that
with one backup made from the real files: databases, blobs and keys, in one
encrypted file. It has two scopes:

- **Whole node:** for a dead disk or a new machine.
- **One app:** for moving one app to another node, for example to leave a host.

Every app gets backup this way. An app does not write backup code.

## Problem

1. **The Roym archive is costly.** It has about 6,500 lines, plus about 3,200
   lines in test files. New features often have to add to it.
2. **It loses things.** Services get new addresses, so old conversations cannot
   continue. Offering images, the inbox and mutes are not in it. Restored deal
   evidence shows as `failed`.
3. **It covers only Roym.** Other apps have nothing.
4. **The whole-node copy is a manual checklist.** It is in the
   [developer guide](../developer-guide.md#moving-a-substrate-to-a-new-machine).
   It has no command.

## Terms

- **KEK:** the node's master key. It unlocks the data keys. It is never on disk.
- **DEK:** the data key of one service. It is stored in `substrate.db`, locked
  by the KEK.
- **Member master key:** the key whose DID is the service ID. It is the address
  of the service.
- **Signing key:** the key a service signs records with. The node derives it
  from the node key, the owner DID and the service ID.
- **Recovery key:** a random key shown to the person once. It opens the backup.

## What the backup file holds

| | Whole node | One app |
|---|---|---|
| `state.db` and `conversation.db` of each service | all | the app's services |
| Blobs | all | the app's services |
| DEKs | `substrate.db` as it is, plus the KEK or a reminder to keep it | the app's DEKs, locked again with the recovery key |
| Member master keys and the app instance key | all | the app's |
| Node key and controller agreement | yes | no |
| Signing keys | not needed, the node key is there | no (see "Deals in progress") |
| App spec, versions and config | yes | yes |
| Identity key of the person | yes | yes |

The whole file is encrypted under the recovery key. This matters because
`substrate.key`, the identity keys, `substrate.db` and `mailbox.db` are
plaintext on disk.

## Deploying an app with its data

There is no "deploy with data" today, but half of it exists:

- A deploy checks if `state.db` exists for the service ID. If it does not, the
  node calls the app's `init()`. If it does, the node calls `migrate()`.
- An undeploy does not delete the database.

So a deploy already accepts data that is in place. The missing part is a step
that puts it there. A **restore** is then:

1. Check the backup file and the caller's right to deploy this app.
2. Refuse if the node already has data for one of these service IDs.
3. Put the member master keys where the deploy looks for them, so the services
   get the same IDs.
4. Lock each DEK with the new node's KEK and store it. This must happen before
   the database is opened. If the DEK is missing, the node makes a new one, and
   the old database does not open with it.
5. Put the database files and blobs in place.
6. Run a normal deploy of the same app version, by the same owner. It calls
   `migrate()`.
7. Run the "after restore" work below.

If step 6 fails, remove what steps 3 to 5 added.

## Making a safe copy

Pause the app, copy, then resume. During the pause the app takes no calls and
sends nothing, so all its databases show the same moment. Peers see a short
time offline, and their outboxes try again.

For a **move**, do not resume. The app must never run in two places with the
same keys.

## After a restore

### Deals in progress

A peer accepts a progress update only if its signer is the service that signed
the quote. A whole-node restore, or a restore on the same node, keeps the
signing key, so all deals continue. A **move of one app to another node**
changes it.

We accept this. We do not carry the signing key, and we do not add a signed
handover. In Roym, a progress update is the only record a service signs with
its own key alone. Everything else is signed for the person, who enrols the new
key after the restore.

What a move of one app affects:

| Item | After the move |
|---|---|
| Finished deals and their records | stay valid |
| Deals in progress where the other person wrote the quote | continue, the other node writes the progress |
| Deals in progress where the moved person wrote the quote | cannot be updated |
| Quotes sent by the moved person and not accepted yet | must be sent again, because the old signature names the old key |

This happens at **move** time, not at backup time. A normal backup, for example
every night, must not end any deal.

So a move has its own steps:

1. List the affected deals and quotes. Ask the person to finish or cancel them
   first. The old node still has the right key, so peers accept the result. A
   cancel is possible only while no commitment has been claimed.
2. If the person goes on anyway, send one chat message for each open deal:
   "I moved to a new node. This deal cannot be updated here any more."
3. Stop the app, copy, and do not start it again on the old node.
4. On the new node, show those deals as "ended by move", read only.

If the old node is already lost and only a one-app backup exists, steps 1 and 2
are not possible. The new node then shows step 4 and sends the chat message.

### Conversations

Chat keys change with each message. A copy older than the last message has old
session state. The peers still trust the service's messaging signing key, and
it is in the copy. The conversation code already accepts a new session from a
known signing key, and names a restore as a reason.

So after a restore the node should delete all session rows and sealed outgoing
messages, and make new one-time keys. Then it should contact each peer first,
because a peer that still uses the old session is refused until then.

Messages that arrived after the backup are gone here, because the peer thinks
they were delivered. Show one line in the chat: "Restored from a backup of
\<date\>. Later messages may be missing."

### Old copies and deals

A copy from last week does not know this week's deals. It could promise the
same seat or the same EEP (earnest effort promise) twice. The Roym archive has
the same problem. A first step is a clear warning. A better step is to ask the
peers of open deals for their newest records before the app takes new deals.

## Hosted users

A person whose app runs on another person's node cannot read its disk. The
node needs two owner-only calls: make a backup of my app, and restore my app.
The file goes to the owner in parts, already encrypted.

## What goes away

When restore works for Roym in an end-to-end test, delete the `*.export` and
`*.import` methods, the Hub's Backup screen in its current form, and
`roymctl roym backup`. Until then, add nothing more to them.

`roymctl identity export` stays. It is for a person's key alone.

## Possible order

1. **A test first.** Move one app with a conversation and an open deal between
   two test nodes by copying files by hand. The conversation should continue,
   and the deal should fail in the way described above.
2. Whole-node `roymctl` backup and restore.
3. One-app backup and restore for the node owner.
4. The same for hosted users.
5. Delete the Roym archive.

## Doubts and open questions

- **Open format.** Requirement `PRD-POR` asks for "versioned open formats". Is a
  documented SQLite file enough, or do we still need a readable export?
- **App versions.** `migrate()` has no rollback. Should a restore accept only
  the same app version, and upgrade after?
- **Group chats.** Do groups recover after all sessions are deleted? Not checked.
- **Queued calls and mailbox keys.** Which rows outside a service's folder must
  move with it? The outbox, saga and mailbox tables are not checked.
- **Other apps' access policies.** A policy that reads a relation from another
  service names that service's signing DID (`expected_asserter_did`). After a
  move of one app, such policies need the new DID. How does their owner learn
  it?
- **Blobs in S3.** Copy them into the file, or point to the same bucket?
- **Size.** Do large blobs need a backup that copies only what changed?
- **Backlog row to correct.** The row "DB backup/restore has a raw-DEK
  chicken-and-egg gap" says the locked DEK is inside the encrypted database.
  The code keeps it in `substrate.db`, which is not encrypted.
