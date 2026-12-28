# Hub text in English. This file is the fallback for every language: a
# message that another language lacks is shown from here.
#
# To add a message: write `id = text` on one line (or an indented block),
# add the same id to every other .ftl file, and call `t("id")` with the id
# as a literal. A message never starts or ends with a space; Fluent removes
# it. Pass codes and ids as strings, because a number argument is shown
# with digit grouping.

language-picker-label = Language
language-not-saved = This browser does not let the Hub save the language, so it stays as it is.

age-moments = moments ago

money-input-invalid = "{ $input }" is not an amount like { $example } for this currency

# Errors. `$detail` is the service's own English text.
error-service-unavailable = { $detail }
error-service-timeout = { $detail }
error-permission = { $detail }
error-quota = { $detail }
error-not-signed-in = { $detail }
error-not-owner = { $detail }
error-no-owner = { $detail }
error-not-local = this installation refused a request that did not come from you
error-method-not-found = { $detail }
error-invalid-input = { $detail }
error-internal = { $detail }
error-service = { $detail }
error-translation = The translation service refused. { $detail }
error-network = Could not reach this installation: { $detail }
error-http = HTTP error { $code }

# Failures shown beside an action. `$detail` is already worded by the Hub.
login-failed = Sign-in failed: { $detail }
exchanges-search-failed = The search failed: { $detail }. Press { $button } to try again.
exchanges-search-not-started = This installation could not start the search. Press { $button } to try again.
messages-quote-expired = This offer has expired. Ask for a new one.
messages-accept-failed = Could not agree: { $detail }
messages-accept-extension-unknown = This deal needs a part of Roym that this device does not have. Update Roym, then agree.
contacts-upsert-failed = Upsert failed: { $detail }
safety-block-failed = Block failed: { $detail }
safety-report-failed = Report failed: { $detail }
safety-save-failed = Save failed: { $detail }
backup-export-failed = Export failed: { $detail }
backup-import-failed = Import failed: { $detail }
profile-error = Error: { $detail }

# Sentences that the Rust side also holds (crates/roym_core). A test reads
# this file and checks that each one appears here word for word, on one
# line. Do not wrap them or change a word without changing the Rust side.
payment-notice = This records what each side says about the payment. Roym does not see the money move and cannot confirm that it did.
progress-notice = This status comes from the system of the person who wrote the offer. It is not a signed statement by either person.
payment-claimed = The payer says they paid.
payment-acknowledged = The payee confirms they received the payment.
fulfilment-claimed = The person doing the work says it is done.
fulfilment-acknowledged = The person receiving the work confirms it is done.
track-unconfirmed = No confirmation was recorded before the window closed.
one-payment-notice = Each payment in this offer is paid once. A deposit is its own payment.

group-owner-can-read-notice = The owner of this group makes and shares the group's key, so the owner can read every message sent while they own it. Adding or removing a member is shown to everyone in the group.
group-key-trust-notice = Each member's messages are signed with a key this installation first saw when they joined. That is a weaker check than a signed record, so messages here are never marked as verified.
group-delivery-notice = "Not yet delivered to every member" means at least one member has not received it directly. Members also pass messages to each other, so a member may still receive it later.
group-join-boundary-notice = You can read messages sent after you joined. Messages from before you joined are not shared with you.
group-removed-notice = You were removed from this group. You can still read what you received before. You cannot read or send new messages.
group-restored-notice = This group's history was restored from a backup. This installation is not a member, so it cannot send or receive new messages here. Ask the owner to add your new address.
group-add-unreachable = Could not reach this person to add them. Someone you have not talked to before must be online when you add them.
group-hidden-notice = A hidden group is not shown. New messages are held for up to 30 days, and you stay a member until the owner removes you.
group-transcript-check-notice = Members who see the same code hold the same messages in the same order.
group-cards-not-allowed = Cards are sent only in a 1:1 conversation.

# Group lines
group-session-ended-notice = Your session ended, for example because this installation restarted. Log in again.
group-delivery-pending = Not yet delivered to every member
group-delivery-delivered = Delivered to every member
group-delivery-failed = Not delivered to every member
group-event-created = { $author } created the group
group-event-added = { $author } added { $subject }
group-event-removed = { $author } removed { $subject }
group-event-updated = { $author } updated the group

record-text-by-author = Translated by the author from { $language }.
record-text-original = Original text, in { $language }.
record-text-original-binds = The original text, in { $language }, is what binds.
record-text-show-original = Show the original
record-text-show-translation = Show the author's translation
translation-translate-button = Translate into { $language }
translation-machine-note = Machine translation into { $language } by { $engine }.
translation-machine-note-remote = Machine translation into { $language } by { $engine }, sent off this device.
translation-failed = Could not translate. { $detail }
translation-unavailable = Translation is not available.
translation-unsupported-pair = The translation service cannot translate from { $source } to { $target }.
translation-too-long = The text is too long for the translation service.
translation-engine-failed = The translation service failed. { $detail }
chat-text-not-stated = Language not stated

# Cards. A label that is followed by a value of another kind (a link, a
# time) has no `$value`: the card draws the value after it.
card-unknown-title = Unknown Card ({ $type } v{ $version })
card-unknown-body = This client does not understand this card type or version.
card-refused-title = Unverified { $type } card (v{ $version })
card-refused-notice = This node received a card of this type, but could not verify it. It is shown so you know it was sent, but cannot be agreed to or acted upon.
card-refused-reason = Reason: { $reason }

# The terms shared by the quote and the agreement receipt
terms-scope-label = Scope:
terms-total = Total: { $amount }
terms-tax = Tax: { $amount }
terms-fees = Fees: { $amount }
terms-timing-before = Payment before the work
terms-timing-after = Payment after the work
terms-payee-label = Payee, as agreed in this offer:
terms-schedule-label = Schedule:
terms-range-separator = { " - " }
terms-location = Location: { $where }
terms-address-label = Address given in this offer:
terms-cancellation-label = Cancellation terms:
terms-refund-label = Refund terms:
terms-dispute-label = Dispute path:

quote-title = Offer
quote-expiry-label = Expires:
quote-expires-expired = Expires: { $date } (expired)
quote-expired-notice = This offer expired on { $date }. Ask for a new one.

receipt-title = Agreement Receipt
receipt-pair-complete = Both parties have signed these terms.
receipt-pair-half-recipient = Only the person the offer was sent to has signed so far.
receipt-pair-half-author = Only the person who wrote the offer has signed so far.
receipt-role-author = Signed by: the person who wrote the offer
receipt-role-recipient = Signed by: the person the offer was sent to
receipt-quote-to = Offer to: { $did }
receipt-quote-by = Offer by: { $did }
receipt-quote-record = Offer record: { $id }
receipt-expiry-label = Offer expires:

request-title = Request
request-categories = Categories: { $categories }
request-listing = Listing: { $id }
request-window-label = Window:
request-notice-label = Notice:

progress-title = Agreement progress
progress-status = Status: { $state }
progress-state-agreed = Agreed
progress-state-closed = Closed
progress-state-cancelled = Cancelled
progress-state-not-formed = Not formed
progress-state-scheduled = Scheduled
progress-state-in-progress = In progress
progress-state-completed = Completed
progress-state-conflict = Conflict
progress-state-ended-unconfirmed = Ended, unconfirmed

commitment-state-promised = Promised
commitment-state-payment-requested = Payment requested
commitment-state-claimed = Claimed
commitment-state-fulfilled = Fulfilled
commitment-state-acknowledged = Acknowledged
commitment-state-issued = Issued
commitment-state-closed = Closed by return
commitment-state-reinstated = Given back
commitment-state-ended-unconfirmed = Ended, unconfirmed
commitment-state-failed = Failed
commitment-state-cancelled = Cancelled
commitment-reason-reservation-lost = The slot was given to someone else
commitment-reason-other-commitment-failed = Another part of the deal failed
commitment-reason-eep-claimed = Another deal already claimed this promise

eep-card-title = Earnest effort promise
eep-sentence-v1 = I will make an earnest effort to accept this promise against what I offer when it is redeemed, at my listed prices, as far as my circumstances then allow.
eep-face-value = Face value: { $amount }
eep-expiry-label = Valid until:
eep-version-line = Version { $version }
eep-cause-issued = Issued in this deal
eep-cause-returned = Returned to the issuer
eep-cause-reinstated = Given back to you
eep-cause-split = Closed by a split
eep-cause-split-part = Made by a split
eep-not-transferable = Not transferable
eep-state-live = Live
eep-state-expired = Expired
eep-state-closed = Closed
eep-revocation-not-checked = Revocation not checked
eep-revocation-revoked = Revoked: { $reason }
eep-no-mailbox-warning = This issuer has no mailbox: a demand reaches it only while you are both online, and others cannot check when you acknowledged this promise.
eep-life-label = Life
eep-life-months = { $count } months
eep-life-option = { $count } months
eep-transferable-label = Transferable
eep-offering-not-checked = Offering rule not checked
eep-wallet-held = Earnest effort promises I hold
eep-wallet-issued = Earnest effort promises I issued
eep-wallet-empty = Nothing here yet.
eep-wallet-title = Wallet
eep-wallet-open = Open
eep-error-no-active-offering = You need an active offering before you can promise an earnest effort promise.
eep-error-currency-not-offered = None of your active offerings is priced in this currency.
eep-error-terms-mismatch = The promise does not match this deal.
eep-error-not-held = You do not hold this promise as live.
eep-error-return-to-counterparty = The other person would close this promise at once, so this deal cannot be cancelled.
eep-error-claimed = Another deal already claimed this promise.
eep-error-expired = This promise has expired.
eep-error-closed = This promise is already closed.
eep-error-version-superseded = A later version of this promise exists.
eep-error-not-holder = The promise names another holder.
eep-error-unknown = This node does not know the promise.

commitment-you-give = You give: { $description }
commitment-other-gives = { $name } gives: { $description }
commitment-declared-value = Declared value: { $amount }

role-giver = Giver
role-receiver = Receiver

receipt-read-in = { $name } read this in { $language }
receipt-read-in-mt = { $name } read this in { $language }, machine translation

progress-conflict-slot-taken = Another booking took this slot first.
progress-conflict-eep-claimed = Another deal already claimed this promise.
progress-conflict-eep-expired = This promise has expired.
progress-conflict-eep-closed = This promise is already closed.
progress-conflict-version-superseded = A later version of this promise exists.
progress-conflict-eep-terms-mismatch = The promise does not match this deal.
progress-conflict-not-holder = The promise names another holder.
progress-conflict-eep-unknown = This node does not know the promise.
progress-conflict-slot-unavailable = The listing owner removed this slot.
progress-cancel-reason = Cancellation reason: { $reason }

payment-request-title = Payment Request
payment-ack-title = Payment Acknowledgement
payment-amount = Amount: { $amount }
payment-note = Note: { $note }
payment-observed-label = Observed:
payment-method = Method: { $method }
payment-reference = Reference: { $reference }
payment-corrected = This is a corrected statement.

fulfilment-title = Fulfilment Receipt

# Places and audiences of a listing
place-editor-at-giver = At my place
place-editor-at-receiver = At their place
place-remote = Remote
place-card-at-giver = At the offer author's place
place-card-at-receiver = At the counterparty's place
audience-anyone = Anyone
audience-members = Members
audience-referral = Referral
audience-past-counterparties = People I have worked with before

# The Hub shell: title, session bar, tabs, sign-in box and card gallery
hub-title = Roym Hub
session-logged-in = Logged in: { $did } ({ $auth })
session-logout = Log out
session-anonymous = Not logged in
tab-error = Could not load this tab: { $detail }
tab-profile = Profile
tab-contacts = Contacts
tab-messages = Messages
tab-groups = Groups
tab-listings = Listings
tab-exchanges = Exchanges
tab-memberships = Memberships
tab-synorg = SynOrg
tab-safety = Safety
tab-statement = Statement
tab-backup = Backup
tab-wallet = Wallet
tab-components = Components
login-title = Sign in
login-auth-unreachable = Could not reach the auth service on this node.
login-no-method = This node has no browser login method enabled.
login-intro = Load a session key file produced by `roymctl session delegate --as <name> --registry-url <registry>`. The key stays in this browser and cannot be read back by page code.
login-with-stored = Sign in with this browser's key
login-signing-in = Signing in...
login-stored-gone = The stored key is gone; load a session key file.
login-load-file = Load session key file
gallery-home-title = Roym Hub Home
gallery-did = Authenticated DID: { $did }
gallery-contacting = Contacting profile service...
gallery-ping-response = Profile ping response: { $response }
gallery-ping-failed = Profile ping failed: HTTP { $status }
gallery-ping-error = Profile ping error: { $error }
gallery-heading = Card Gallery (Sample Cards)

# Shown where a time from another node is not a date
date-invalid = Invalid Date

# Lines of the Exchanges and SynOrg screens that show a time
exchanges-signed-age = Signed { $age }
synorg-credential-expires = expires { $date }
synorg-until = until { $date }
synorg-until-lifted = until lifted

## Shared

error-unexpected = { $detail }
error-no-detail = RPC error

## Sign-in

login-error-odd-hex = odd-length hex string
login-error-key-length = temporary secret key must be 32 bytes
login-error-challenge = challenge failed: HTTP { $status }
login-error-no-assertion = auth service did not return an assertion to sign
login-error-http = HTTP { $status }
login-error-service = { $detail }
login-error-methods = methods failed: HTTP { $status }

common-saved = Saved.
common-save-failed = Save failed: { $detail }
common-remove = Remove

## Profile

profile-title = Profile
profile-display-name = Display Name:
profile-text-language = Text language
profile-languages-heading = Languages you speak
profile-languages-add = Add a language
profile-languages-move-up = Move up
profile-languages-remove = Remove
profile-conversation-address = Conversation Address:
profile-save = Save Profile
profile-saving = Saving...
profile-saved = Saved record { $record } (issuer: { $issuer })

## Contacts

contacts-title = Contacts
contacts-search-placeholder = name to look for
contacts-search-button = Search
contacts-search-empty = No contact has this name.
contacts-load-failed = Could not load contacts.
contacts-add-heading = Add / Import Contact
contacts-did-placeholder = Person DID
contacts-address-placeholder = Conversation Address (required if no profile envelope)
contacts-envelope-placeholder = Paste Profile Envelope JSON (optional)
contacts-upsert-button = Upsert Contact
contacts-envelope-invalid = Profile envelope is not valid JSON

## Set-up

setup-title = Signing Certificate Required
setup-intro = This installation has no active record-signing certificate enrolled. To enrol, run `roymctl roym enrol-signing --master <identity> --registry-url <registry>` from your terminal. The browser cannot do this because it holds no master key.
setup-missing = Missing signing certificates for: { $services }
setup-check-again = Check again

## Backup

backup-title = App Data Backup & Restore
backup-intro = This exports and imports application data. It never exports or touches your identity secret key.
backup-separate-note = Each bundle below is signed by you when it is exported, and is refused on import if it was changed. An encrypted backup of everything, including your identity, is made with `roymctl roym backup create`.
backup-evidence-note = The exchange's evidence records are not in this file; `roymctl roym backup create` saves them.
backup-bundle-profile = Profile, contacts, and safety records
backup-bundle-conversation = Conversations and messages
backup-bundle-catalog = Listings
backup-bundle-scheduling = Scheduling: available times and booked slots
backup-bundle-transaction = Requests, offers, and agreements
backup-bundle-membership = Membership credentials and decisions
backup-bundle-exchange = This installation's SynOrg exchange, if it runs one
backup-bundle-obligation = EEPs you issued and hold
backup-export = Export
backup-import = Import
backup-reading = Reading file...
backup-importing = Importing...
backup-imported = Imported: { $count } record(s).
backup-imported-unknown = Imported: bundle record(s).
backup-reservations-failed = Some booked slots could not be restored. Import the Scheduling file, then import the Requests, offers, and agreements file again.

## Safety

safety-title = Safety & Blocklist
safety-policy-unavailable = Could not load this node's safety policy.
safety-block-placeholder = Person DID or Address to block
safety-block-button = Block
safety-blocked-line = Blocked: { $who }
safety-block-list-failed = Could not load block list.
safety-report-heading = Report a person, listing, or message
safety-kind-person = person
safety-kind-listing = listing
safety-kind-message = message
safety-subject-placeholder = Subject DID or id
safety-category-impersonation = impersonation
safety-category-fraud = fraud
safety-category-harassment = harassment
safety-category-unsafe-service = unsafe-service
safety-category-illegal-content = illegal-content
safety-details-placeholder = What happened (optional)
safety-file-report = File report
safety-report-row = { $category } - { $kind } { $subject } [{ $status }]
safety-status-open = open
safety-status-withdrawn = withdrawn
safety-withdraw = Withdraw
safety-reports-load-failed = Could not load reports.
safety-subject-required = A subject is required.
safety-recorded = Recorded { $id } ({ $status })
safety-limit-heading = First-contact rate limit
safety-limit-intro = How many strangers may start a conversation with you inside one window. An ongoing conversation is never limited.
safety-window-placeholder = window (seconds)
safety-max-placeholder = max new contacts per window
safety-save-limit = Save limit
safety-limit-load-failed = Could not load the current limit.
safety-whole-numbers = Both values must be whole numbers.

## Listings

listing-screen-title = Listings
listing-your-heading = Your listings
listing-load-failed = Could not load listings: { $detail }
listing-empty = No listings yet.
listing-version = v{ $count }
listing-history-button = History
listing-history-line = #{ $n } { $id } (supersedes { $previous })
listing-history-first = #{ $n } { $id } (first version)
listing-history-failed = History failed: { $detail }
listing-withdraw = Withdraw
listing-withdraw-failed = Withdraw failed: { $detail }
listing-edit = Edit
listing-editing = Editing: { $title }
listing-new = New listing
listing-edit-failed = Could not load the listing: { $detail }
listing-edit-missing = the listing was not found
listing-edit-unreadable = the listing has no readable content
listing-publish-heading = Publish to an exchange
listing-publish-button = Publish here
listing-published = Published.
listing-not-published = Not published: { $reason }
listing-editor-heading = New / edit a listing
listing-save-button = Save listing
listing-saved = Saved { $id } as version { $version } ({ $record })
listing-availability-heading = Availability (for slot bookings)
listing-add-slot = Add slot
listing-slot-line = { $start } - { $end } (x{ $capacity })
listing-slots-load-failed = Could not load slots: { $detail }
listing-verify-heading = Check a listing someone sent me
listing-verify-placeholder = Paste a listing envelope JSON
listing-verify-button = Check
listing-verify-bad-json = That is not valid JSON.
listing-verified = Verified.
listing-verify-issuer = Issuer: { $issuer }
listing-verify-address = Conversation address: { $address }
listing-verify-status = Status: { $status }
listing-not-verified = Not verified -- treat as unknown.
listing-check-failed = Check failed: { $detail }
listing-label-title = Title
listing-label-slug = Slug
listing-label-summary = Summary
listing-label-categories = Categories
listing-label-address = Conversation address
listing-label-status = Status
listing-label-mode = Mode
listing-label-lead-time = Lead time (s)
listing-label-cancellation-window = Cancellation window (s)
listing-label-max-per-booking = Max per booking
listing-label-currency = Currency
listing-label-model = Model
listing-label-amount = Amount
listing-label-methods = Methods
listing-label-payee = Payee
listing-label-tax-included = tax included
listing-label-unit = Unit
listing-label-pack-size = Pack size
listing-label-condition = Condition
listing-label-sku = SKU
listing-label-duration = Duration (s)
listing-label-includes = Includes
listing-label-excludes = Excludes
listing-label-prerequisites = Prerequisites
listing-label-where = Where
listing-label-disclosure = Address disclosure
listing-label-service-area = Service area
listing-label-open-to = Open to
listing-label-group-did = Group DID
listing-label-fulfilment-receipt = issues a fulfilment receipt
listing-label-warranty = Warranty (s)
listing-label-retention = Retention (s)
listing-label-start = Start
listing-label-end = End
listing-label-capacity = Capacity
listing-text-language = Text language
listing-translations-heading = Translations by you
listing-translation-add = Add a translation
listing-translation-remove = Remove
listing-label-translation-title = Title in this language
listing-label-translation-summary = Summary in this language (optional)
listing-deal-translations-heading = Deal texts in this language
listing-service-translation-heading = Service list ({ $list }) in this language
listing-service-translation-includes = includes
listing-service-translation-excludes = excludes
listing-service-translation-prerequisites = prerequisites
listing-placeholder-slug = slug (optional; derived from the title)
listing-placeholder-title = title
listing-placeholder-summary = summary
listing-placeholder-address = conversation address (optional; taken from your profile)
listing-placeholder-lead-time = lead time (seconds)
listing-placeholder-cancellation-window = cancellation window (seconds)
listing-placeholder-max-per-booking = max per booking
listing-placeholder-currency = currency (ISO-4217, e.g. EUR)
listing-placeholder-amount = amount, e.g. 35.50
listing-placeholder-fees = fees, e.g. 2.50 (optional)
listing-placeholder-payee = payee (informational only)
listing-placeholder-pack-size = pack size
listing-placeholder-sku = SKU (optional)
listing-placeholder-duration = duration (seconds)
listing-placeholder-includes = includes, comma separated
listing-placeholder-excludes = excludes, comma separated
listing-placeholder-prerequisites = prerequisites, comma separated
listing-placeholder-area = service area label (optional)
listing-placeholder-group-did = group DID (required for members)
listing-placeholder-warranty = warranty (seconds)
listing-placeholder-retention = retention (seconds)
listing-placeholder-capacity = capacity
listing-placeholder-exchanges-did = Roym exchange service DID
listing-status-active = active
listing-status-draft = draft
listing-status-withdrawn = withdrawn
listing-mode-enquiry = enquiry
listing-mode-slots = slots
listing-mode-order = order
listing-model-per-hour = per-hour
listing-model-fixed = fixed
listing-model-per-unit = per-unit
listing-model-quote-only = offer-only
listing-condition-new = new
listing-condition-used = used
listing-condition-refurbished = refurbished
listing-disclosure-on-agreement = on-agreement
listing-disclosure-public = public
listing-block-booking = booking
listing-block-price = price
listing-block-product = product
listing-price-fees = Fees
listing-accepts-heading = What you accept in return
listing-accepts-money = Money
listing-accepts-eep = EEPs
listing-accepts-goods = Goods or services
listing-accepts-goods-categories = Which categories do you accept?
listing-accepts-money-needs-price = A price is needed when you accept money.
listing-error-price-required = A price is needed when the listing accepts money.
listing-error-accepts-duplicate-kind = Each kind of exchange can be chosen once.
listing-error-intent-too-large = This listing is { $bytes } bytes, over the { $max }-byte limit. Shorten the texts or lists.
listing-block-service = service
listing-block-location = location
listing-block-relationship = relationship
listing-block-service-record = service_record
listing-attributes-heading = Details of this listing
listing-attribute-unset = —
listing-attribute-yes = Yes
listing-attribute-no = No
listing-variants-heading = Kinds and sizes
listing-variant-add = Add a kind
listing-variant-remove = Remove
listing-variant-label = Name
listing-variant-label-in = Name in { $lang }
listing-variant-label-language = { $lang } label
listing-variant-label-translations = Labels in your other languages
listing-variant-id = Code
listing-variant-amount = Amount
listing-variant-sku = Your code (SKU)
listing-price-from-lowest = From the lowest kind
listing-error-variant-id = A kind's code is 1 to 32 characters of a-z, 0-9 and "-".
listing-error-variant-label-required = Every kind needs a name.
listing-error-variant-amount = Every kind needs an amount.
listing-error-variant-label-translations = A listing with translations needs this kind's label in every translation language.
listing-error-variants-price-model = A listing with kinds needs a fixed price, not offer-only.
listing-error-attribute-twice = A kind cannot set an attribute that the listing already sets.
listing-error-attribute-value = A value does not have the type its attribute allows.
listing-error-attribute-number = This number must be a whole number that JavaScript can hold exactly.
listing-error-variant-price = The price must be the lowest kind's amount.
request-agree-as-listed-variant = Agree as listed: { $id }, kind { $variant }
listing-field-lead-time = lead time
listing-field-cancellation-window = cancellation window
listing-field-max-per-booking = max per booking
listing-field-pack-size = pack size
listing-field-duration = duration
listing-field-warranty = warranty
listing-field-retention = retention
listing-field-capacity = capacity
listing-error-coordinate = "{ $input }" is not a coordinate in degrees
listing-error-whole = { $field } must be a whole number of seconds or units
listing-error-required = { $field } is required
listing-error-currency = unknown currency '{ $currency }'
listing-error-amount-required = an amount is required unless the model is offer-only
listing-error-quote-only-amount = an offer-only listing must not carry an amount
listing-error-members-group = a members-only listing needs the group DID
listing-error-title-required = a title is required
listing-error-translation-title-required = a translation title is required
listing-error-translation-same-language = a translation cannot use the listing's own language
listing-error-translation-duplicate = two translations cannot use the same language
listing-error-slot-times = a slot needs a start and an end time
listing-error-slot-order = a slot's end must be after its start
listing-error-slot-capacity = a slot needs a capacity of at least 1

## Messages

messages-title = Messages
messages-open-placeholder = A conversation address (from a listing or a contact)
messages-open-button = Open conversation
messages-open-failed = Could not open: { $detail }
messages-search-placeholder = Search your messages
messages-search-button = Search
messages-search-empty = No messages found.
messages-search-failed = Search failed: { $detail }
common-load-failed = Could not load: { $detail }
messages-conversations-empty = No conversations yet.
messages-count = { $count } messages
messages-compose-placeholder = Write a message
messages-send-button = Send
messages-send-failed = Send failed: { $detail }
messages-languages-label = Message languages
messages-languages-add = Add a language
messages-languages-move-up = Move up
messages-languages-remove = Remove
request-toggle-button = Send a request
request-text-language = Text language
request-description-placeholder = Describe what you need
request-listing-placeholder = Listing ID (optional)
# Held by the Rust crate too: a test reads this file and checks this whole
# line. Do not change a word, or wrap the line, without changing the Rust side.
request-data-use-notice = This request is signed by you and sent to the person or business you chose. They keep a copy. It carries the area you gave, not your exact address; an address is disclosed only inside a quote you accept.
request-submit-button = Submit request
request-description-required = Description is required
request-send-failed = Could not send request: { $detail }
messages-load-failed = Could not load messages: { $detail }
messages-state-pending = pending
messages-state-deposited = deposited
messages-state-delivered = delivered
messages-state-failed = failed
messages-state-hint-deposited = The other side is offline. The message waits in their mailbox.
messages-refused-rate-limited = Not accepted: this person limits messages from new contacts. Try again later.
messages-refused-other = Not accepted: { $reason }.
quote-superseded-notice = This offer answers an earlier version of your request.
messages-unfiled-card = Unfiled card
messages-message-deleted = (message deleted)
messages-no-body = (no body)
messages-retry-button = Retry
messages-delete-button = Delete
quote-request-button = Make an offer
messages-accept-button = Agree
messages-waiting-for-other-side = Waiting for the other side to confirm...
messages-accept-mt-warning = You read a machine translation. The original, in { $language }, is what binds.
messages-accept-mt-confirm = Agree to the original terms
messages-decline-button = Decline
messages-decline-note = They will see that you declined. To ask for changes, send a message instead.
messages-decline-note-placeholder = Optional note
messages-decline-confirm = Confirm Decline
messages-decline-failed = Decline failed: { $detail }
commitment-failure-title = This part of the deal cannot go ahead
commitment-failure-reservation-lost = The slot was given to someone else.
commitment-failure-eep-claimed = The other deal already claimed this promise.
decline-title = Declined
quote-superseded = Superseded by a newer offer
quote-expired = The offer expired before agreement formed
progress-fork = Conflicting agreement progress was received
common-cancel = Cancel
quote-text-language = Text language
quote-scope-placeholder = Scope of work
quote-give-label = What you give
quote-give-placeholder = What you give
quote-payment-description = Payment
quote-currency-placeholder = Currency (e.g. EUR, USD)
quote-amount-placeholder = Total amount (e.g. 45.00)
quote-tax-placeholder = Tax included (optional, e.g. 5.00)
quote-fees-placeholder = Fees included (optional, e.g. 0.00)
quote-payee-placeholder = Payee name or company
quote-timing-after = Payment after work
quote-timing-before = Payment before work
# Held by the Rust crate too: a test reads this file and checks this whole
# line. Do not change a word, or wrap the line, without changing the Rust side.
quote-address-disclosure-notice = This address becomes part of a signed record that both parties keep and can export. It cannot be removed from a record already signed.
quote-address-placeholder = Service address
quote-cancellation-placeholder = Cancellation terms
quote-default-cancellation = 24 hours notice required for full refund
quote-refund-placeholder = Refund terms
quote-default-refund = Full refund if work not completed
quote-dispute-placeholder = Dispute path
quote-default-dispute = Small claims court or informal mediation
quote-hours-placeholder = Expires in hours
quote-send-button = Send offer
quote-scope-required = Scope is required
quote-currency-required = Currency is required
quote-currency-unknown = Unknown currency code "{ $currency }"
quote-amount-required = Amount is required
quote-payee-required = Payee is required
quote-failed = Offer failed: { $detail }
quote-size-line = Size: { $used } KiB of { $limit } KiB
quote-size-over = (exceeds card limit)
quote-size-mailbox = This offer is large. The other person gets it only while both devices are online.
# The next two notes are shown before a delete runs. They match the `note`
# that the conversation service returns for `conversation.delete-message`.
# The Hub must not claim that the other side's copy is gone.

messages-delete-note-sent = The local copy is removed and a deletion record kept. A request to delete it was sent to the other side; whether their client honours it is theirs to decide, and this cannot check. This installation's own message store still holds what it received.
messages-delete-note-received = The local copy is removed and a deletion record kept. This is a message you received; the other side's copy is theirs.
messages-delete-ask-peer = Also ask them to delete their copy
messages-delete-confirm = Delete this copy
messages-delete-failed = Delete failed: { $detail }

## Groups

group-login-again = Log in again
group-message-deleted = This message was deleted.
group-retry-button = Retry
group-delete-button = Delete
group-profile-named = { $author } named the group “{ $name }”
group-name-placeholder = Group name
group-new-button = New group
group-name-label = Group Name
group-hidden-summary = Hidden groups ({ $count })
group-list-empty = No groups yet.
group-unnamed = Unnamed group
group-message-count = { $count } messages
group-unhide-button = Unhide
group-load-failed = Could not load group: { $detail }
group-compose-placeholder = Write a message...
group-send-button = Send
group-languages-label = Message languages
group-languages-add = Add a language
group-languages-move-up = Move up
group-languages-remove = Remove
group-rename-placeholder = New name
group-rename-button = Rename
group-owner-line = Owner: { $owner }
group-owner-line-you = Owner: { $owner } (you)
group-members-heading = Members ({ $count })
group-owner-badge = (owner)
group-address-placeholder = Address or Person DID
group-add-member-button = Add member
group-key-changed = Group key changed here: { $date } (epoch { $epoch })
group-transcript-check = Transcript check: { $digest }
group-sync-button = Sync now
group-hide-button = Hide this group

## Membership words

# Held by the Rust crate too: a test reads this file and checks this whole
# line. Do not change a word, or wrap the line, without changing the Rust side.
membership-no-instant-removal = A group's decision reaches copies other people already hold only when they next check. Nobody can promise it is removed everywhere at once.
# Held by the Rust crate too: a test reads this file and checks this whole
# line. Do not change a word, or wrap the line, without changing the Rust side.
membership-withheld-revocation = This shows every withdrawal the group has published. It cannot show one the group chose not to publish.
membership-unknown-no-answer = Membership: unknown ({ $source } gave no answer this node could use)
membership-valid = Member of { $name }, checked on your node. Group withdrawals checked { $age }.
membership-none = No membership shown by { $source }
membership-unknown = Membership: unknown ({ $reason })
membership-refused = Membership evidence did NOT check out -- treat as unknown
membership-expired = Membership expired on { $date }
membership-out-of-scope = Membership does not cover this listing: { $outside }
membership-refusal-none = This group has no membership on record for you.
membership-this-group = this group
membership-publish-not-admitted = this group did not admit this listing. { $why }
membership-never-checked = never checked
membership-checked = checked { $age }

membership-revoked = Membership revoked: the group withdrew it on { $date }.{ $has_reason ->
        [yes] { " " }Reason given: { $reason }
       *[no] { "" }
    }
membership-suspended =
    { $scope ->
        [intent] This listing is suspended
       *[membership] Membership suspended
    } by the group under its rule "{ $rule }", since { $since }, { $until ->
        [date] until { $date }
       *[lifted] until the group lifts it
    }.{ $has_reason ->
        [yes] { " " }Reason given: { $reason }
       *[no] { "" }
    }

## Memberships

memberships-title = Memberships
memberships-intro = Each line is a listing owner's membership in a group, as this node worked it out from the group's own signed statements. It is the copy you hold, not a live answer.
memberships-load-failed = Could not load memberships: { $detail }
memberships-empty = No memberships checked yet. One appears here after a search returns a result from a group the listing owner belongs to.
membership-row-source = Source exchange: { $label }
membership-row-member = Listing owner: { $did }
membership-last-error = Last check failed: { $error }
membership-check-again = Check again
membership-checked-now = Checked just now.
membership-unreachable = Could not reach this exchange; this is the copy you already held.
membership-check-failed = Could not check: { $detail }

## Exchanges

exchanges-check-again = Check membership again
exchanges-membership-alone = Membership on its own, not tied to this listing: { $words }
exchanges-check-failed = Could not check: { $detail }
exchanges-checked-now = Checked just now.
exchanges-unreachable = Could not reach this exchange. Showing what was { $checked }.
exchanges-source-error-not-started = this installation was busy and did not start the call
exchanges-source-error-timed-out = the exchange did not answer in time
exchanges-source-error-not-found = no exchange answers at that address
exchanges-source-error-refused = the exchange refused the request
exchanges-source-error-unreadable = the exchange's answer could not be read
exchanges-source-error-busy = This exchange is busy. Try again later.
exchanges-title = Exchanges
exchanges-intro = An exchange is a place you choose to search. It is optional: you can always reach a listing owner directly from a link they send you. Your node checks every result itself -- an exchange is never trusted.
exchanges-yours-heading = Your exchanges
exchanges-load-failed = Could not load your exchanges: { $detail }
exchanges-empty = No exchanges added yet.
exchanges-last-error = last error: { $reason }
exchanges-answered-recently = answered recently
exchanges-remove-failed = Remove failed: { $detail }
exchanges-add-heading = Add an exchange
exchanges-add-help = Paste the exchange service DID a friend, a referral or a well-known list gave you. There is no central list of exchanges.
exchanges-add-did-placeholder = did:key:... (exchange service DID)
exchanges-add-label-placeholder = your label for it (optional)
exchanges-add-button = Add exchange
exchanges-added-note = Added. Note: { $probe }.
exchanges-added-silent = Added, but the exchange did not answer a check just now.
exchanges-added = Added.
exchanges-add-failed = Could not add: { $detail }
exchanges-search-heading = Search your exchanges
exchanges-search-in = Search in
exchanges-search-in-all = All my exchanges
exchanges-browse-failed = Could not read this exchange: { $detail }
exchanges-search-text-placeholder = words to look for (optional)
exchanges-search-help = Every word must appear in the title, summary, categories or an author translation, in any order. A word in Latin letters also finds the same word written in Devanagari or Tamil, and common spellings meet: "nal wala" finds "naal waala". Results are never ranked by payment. Choose For you to move people you know and nearby offerings up in the page.
exchanges-search-button = Search
exchanges-search-translate-button = Translate search
exchanges-search-translate-target = Language to search in
exchanges-searching = Searching...
exchanges-no-sources = You have not added any exchanges. Add one above, or reach a listing owner by a direct link.
exchanges-searched = { $count } exchanges searched.
exchanges-more-than-returned = More results exist; narrow the search.
exchanges-results-heading = Results
exchanges-no-results = No results.
exchanges-untitled = (untitled)
exchanges-hit-categories = Categories: { $categories }
exchanges-hit-remote = Remote
exchanges-sort-heading = Sort
exchanges-sort-for-you = For you
exchanges-sort-relevance = Relevance
exchanges-sort-newest = Newest
exchanges-hit-offered-by = Offered by: { $issuer }
exchanges-signature-ok = signature: checked on your node
exchanges-signature-bad = signature: did NOT check out -- treat as unknown
exchanges-revocation = revocation: { $status }
exchanges-revocation-good = good
exchanges-revocation-unknown = unknown
exchanges-seen-at = Seen at: { $from }
exchanges-versions-differ = Two exchanges disagree about which version of this offer is current. The newer signed version is shown.
exchanges-engage-button = Ask
exchanges-engage-gone = The full listing is no longer in this run.
exchanges-engage-failed = Could not open: { $detail }
exchanges-truncated = More results exist; narrow the search.
exchanges-refused-heading = Refused evidence
exchanges-refused-intro = One or more exchanges served these, but their signatures did not check out on your node. They are shown so you know an exchange served them. They are never treated as real offers.
exchanges-refused-fallback = signature did not verify
exchanges-served-by = Served by: { $sources }
exchanges-refused-truncated = More refused evidence was served than is shown here.

## SynOrg

synorg-title = Your SynOrg
synorg-intro = A SynOrg is a group you run: its exchange holds the listings owners publish to it, and anyone can search it. Creating settings is what turns this installation into one.
synorg-settings-load-failed = Could not load settings: { $detail }
synorg-status-running = This installation runs the SynOrg "{ $name }".
synorg-status-none = This installation runs no SynOrg yet.
synorg-settings-edit = Edit settings
synorg-settings-create = Create your SynOrg
synorg-name-placeholder = name
synorg-rules-placeholder = the rules a person reads before deciding to trust this group
synorg-support-placeholder = support contact
synorg-dispute-placeholder = how a dispute is handled
synorg-retention-placeholder = how many days a publication is kept
synorg-save-button = Save settings
synorg-retention-invalid = Retention must be a whole number of days.
synorg-label-name = Name
synorg-label-rules = Rules
synorg-label-categories = Categories
synorg-label-support = Support contact
synorg-label-dispute = Dispute path
synorg-label-retention = Retention (days)
synorg-limit-heading = Publication limit
synorg-limit-intro = How many listings one listing owner may publish here inside one window. Taking a listing down never counts against this.
synorg-limit-window-placeholder = window (seconds)
synorg-limit-max-placeholder = max publications per window
synorg-limit-save = Save limit
synorg-limit-whole = Both values must be whole numbers.
synorg-roster-heading = Members
synorg-roster-note = The roster is local. It is never served over the wire.
synorg-member-did-placeholder = member DID
synorg-roster-note-placeholder = note (optional)
synorg-roster-add = Add member
synorg-roster-not-removed = Not removed: { $detail }
synorg-roster-load-failed = Could not load members: { $detail }
synorg-roster-add-failed = Add failed: { $detail }
synorg-published-heading = Published here
synorg-published-empty = Nothing published here yet.
synorg-published-by = by { $issuer }
synorg-unpublished = removed from future search
synorg-publications-load-failed = Could not load publications: { $detail }
synorg-members-heading = Memberships and decisions
synorg-members-load-failed = Could not load memberships: { $detail }
synorg-issue-heading = Issue a membership credential
synorg-issue-help = A listing owner gives you their DID outside this app. The credential you sign here is what lets them publish to this group, and what a searcher's node checks.
synorg-issue-button = Issue credential
synorg-issue-enter-did = Enter the member's DID.
synorg-issue-choose-category = Choose at least one category.
synorg-issue-days-range = Days must be a whole number from 1 to 730.
synorg-issued = Issued.
synorg-issue-failed = Not issued: { $detail }
synorg-label-member-did = Member DID
synorg-covers-label = Covers:
synorg-label-valid-days = Valid for (days)
synorg-suspend-heading = Suspend a member
synorg-suspend-rule-placeholder = which of your rules
synorg-reason-placeholder = reason
synorg-suspend-days-placeholder = days (empty = until you lift it)
synorg-suspend-button = Suspend
synorg-suspend-required = A member DID and the rule are required.
synorg-suspend-days-min = Days must be a whole number of at least 1.
synorg-suspended = Suspended.
synorg-suspend-failed = Not suspended: { $detail }
synorg-label-rule = Rule
synorg-label-reason = Reason
synorg-label-how-long = For how long
synorg-credentials-heading = Credentials you have issued
synorg-credentials-empty = None issued yet.
synorg-credential-covers = covers { $categories }
synorg-credential-status-revoked = revoked
synorg-credential-status-current = current
synorg-credential-status-replaced = replaced
synorg-revoke-button = Revoke
synorg-revoke-failed = Not revoked: { $detail }
synorg-decisions-heading = Suspensions and lifts
synorg-decisions-empty = No decisions yet.
synorg-decision-lifted = lifted a suspension
synorg-decision-suspended-membership = suspended the whole membership
synorg-decision-suspended-listing = suspended one listing ({ $id })
synorg-decision-rule = rule: { $rule }
synorg-lift-button = Lift
synorg-lift-failed = Not lifted: { $detail }

synorg-membership-heading = Membership
synorg-exchange-heading = Exchange
synorg-setup-both-button = Set up both
synorg-setup-both-help = Create both the membership authority and the exchange, with the exchange accepting this authority's members.
synorg-setup-both-missing-authority = The membership authority did not report its address.
synorg-exchange-save-button = Save exchange settings
synorg-policy-mode-label = Who may publish
synorg-policy-open = Anyone
synorg-policy-members = Members of this authority
synorg-policy-authority-label = Authority { $name }
synorg-policy-own-authority = This node's membership authority
synorg-policy-authorities-heading = Authorities
synorg-policy-authority-row = { $label } ({ $issuer }) at { $address }
synorg-authority-none = No authority is listed yet.
synorg-authority-own-tag = This node
synorg-authority-last-read = Last read
synorg-authority-never-read = Not read yet
synorg-authority-stale = Stale: not read for over a day, so it lists no members.
synorg-authority-reading = Reading now
synorg-authority-problem = Last problem: { $problem }
synorg-authority-remove = Remove
synorg-authority-remove-failed = Could not remove: { $detail }
synorg-authority-add-heading = Add an authority from another node
synorg-authority-address-placeholder = Address of the authority
synorg-authority-check = Check
synorg-authority-found = The authority calls itself { $name }. Its full DID is:
synorg-authority-confirm = Add this authority
synorg-authority-add-failed = Could not add: { $detail }
synorg-authority-check-failed = Could not check this address: { $detail }
synorg-authority-needs-exchange = Save the exchange settings first, then add authorities.
synorg-exchange-address = Address of this exchange: { $address }
synorg-exchange-address-help = Give this address to an authority so it can add your exchange as a reader.
synorg-problem-not-a-reader = This exchange is not on the authority's reader list.
synorg-problem-no-authority = That node has no membership authority.
synorg-problem-issuer-mismatch = The authority answered with another DID.
synorg-problem-answer-too-large = The answer was too large.
synorg-problem-bad-answer = The answer was not valid.
synorg-problem-too-many-rows = The authority has too many members.
synorg-problem-too-many-pages = The read needed too many pages.
synorg-problem-not-found = The authority could not be found.
synorg-problem-timed-out = The authority did not answer in time.
synorg-problem-refused = The authority refused the call.
synorg-problem-store-failed = This node could not store the answer.
synorg-problem-unreachable = The authority could not be reached.
synorg-refusal-authority-unreachable = The authority at { $address } could not be reached ({ $reason }). Check the address and try again.
synorg-refusal-issuer-mismatch = The authority at { $address } named another DID than the one you confirmed.
synorg-refusal-duplicate-authority = Each authority DID may be listed once.
synorg-refusal-not-own-authority = An authority of your own identity must run on this node.
synorg-readers-heading = Exchanges that may read this authority
synorg-readers-help = An exchange on another node can list your members only after you add its address here. Ask its owner for the address.
synorg-readers-removal-note = An exchange that you remove keeps its last copy of your members for up to one day. Then it stops listing them.
synorg-readers-empty = No exchange may read this authority yet.
synorg-readers-address-placeholder = Address of the exchange
synorg-readers-label-placeholder = Label
synorg-readers-add = Add reader
synorg-readers-add-failed = Could not add: { $detail }
synorg-readers-remove-failed = Could not remove: { $detail }
synorg-readers-load-failed = Could not load the readers: { $detail }
synorg-hidden-heading = Hidden listings
synorg-hidden-empty = No hidden listings.
synorg-hide-intent-label = Listing id
synorg-hide-intent-placeholder = listing id to hide
synorg-hide-rule-label = Listing rule
synorg-hide-rule-placeholder = which rule it breaks
synorg-hide-days-placeholder = days (empty = until you lift it)
synorg-hide-button = Hide listing
synorg-hide-required = A listing id and the rule are required.
synorg-hide-days-min = Days must be a whole number of at least 1.
synorg-hide-done = Hidden.
synorg-hide-failed = Not hidden: { $detail }
synorg-unhide-button = Unhide
synorg-unhide-failed = Not shown again: { $detail }

## Category picker

category-picker-filter-placeholder = Type to find a category
category-picker-remove = Remove { $label }
category-picker-own-code = Use the code “{ $code }”
category-picker-no-match = No category matches.
category-picker-full = You can choose up to { $max } categories.

## Extensions

ext-details-heading = Extra terms
ext-not-checked = Not checked on this device
ext-poll-widget-single = Poll
ext-poll-widget-single-option = Your choice
ext-scheduling-slot-intent-id = Listing code:
ext-scheduling-slot-slot-id = Slot code:
ext-scheduling-step-started = Work started

## Widgets

widget-poll-count =
    { $count ->
        [one] { $count } vote
       *[other] { $count } votes
    }
widget-poll-your-choice = You chose: { $choice }
widget-votes-visible = Everyone in this chat can see each vote.
widget-answer-send = Send answer
widget-answers-heading = Answers
widget-unknown-heading = A widget this app does not know: { $type }
widget-refused = This widget cannot be shown: { $reason }
widget-too-large = This widget is too large for this app.
widget-answer-failed = Could not send answer: { $detail }
widget-poll-button = Poll
widget-poll-question = Question
widget-poll-option = Option { $n }
widget-poll-add-option = Add option
widget-poll-remove-option = Remove option
widget-poll-send = Send poll
widget-poll-needs-two = A poll needs at least two options.
widget-poll-options-differ = Options must be different.
widget-send-failed = Could not send poll: { $detail }

# --- agree as listed, the owner's side ---
listing-as-listed-heading = Agree as listed
listing-acceptance = Acceptance
listing-acceptance-confirm = Confirm each request first
listing-acceptance-instant = Agree at once
listing-instant-needs-signing = Agree at once needs this device's signing certificate.
listing-not-limited = This offering never runs out
listing-instant-cap = Open instant agreements at most
listing-quote-valid-hours = Offer valid for (hours)
listing-payment-timing = Payment
listing-payment-timing-none = Not set
listing-payment-timing-before = Before the work
listing-payment-timing-after = After the work
listing-deal-cancellation = Cancellation terms
listing-deal-refund = Refund terms
listing-deal-dispute = Dispute path
listing-error-deal-terms-required = Fill the cancellation, refund and dispute texts together, or leave all three empty.
listing-error-deal-translations = Fill the cancellation, refund and dispute texts in every translation language.
listing-error-quote-valid-hours = Offer validity must be 1 to 168 hours.
as-listed-waiting-confirm = This offering waits for you to confirm each request.
as-listed-answer-in-progress = This answer is being signed. The owner should try again in a moment.
as-listed-accept-failed = This device could not agree to the offer. Read it before you agree.
as-listed-tap-not-complete = This offering cannot be agreed as listed. Ask the owner for an offer.
as-listed-cap-reached = This offering is waiting for you: it reached its limit of { $cap } open instant agreements.
as-listed-counterparty-holds-one = This person already has an open instant agreement for this offering.
as-listed-signing-not-ready = Signing is not ready on this device, so this offering waits.
as-listed-slot-check-failed = The slot service did not answer, so this offering waits.
as-listed-confirm-button = Confirm
decline-code-consent-expired = The consent to this offering ended before an answer.
decline-code-offering-withdrawn = The offering was withdrawn.
decline-code-no-such-slot = That slot no longer exists.
decline-code-slot-not-in-listing = That slot is not in the offering.
decline-code-want-closed = This want is closed.
decline-code-want-unknown = This want is not available.
as-listed-not-complete = This offering cannot be answered as listed. Answer with an offer.
request-agree-as-listed = Agree as listed: { $id }

# --- agree as listed, the counterparty's side ---
as-listed-cancel-open = Cancel unconfirmed instant agreements
as-listed-cancel-note = These instant agreements are not confirmed yet. Cancel them?
as-listed-cancel-confirm = Cancel them
as-listed-cancel-item = Agreement { $id }
as-listed-cancelled = Cancelled { $count }.
as-listed-loading = Reading the offering…
as-listed-bad-offering = The offering does not verify on this node.
as-listed-slot-offering = This offering books a slot. Ask first.
as-listed-price = Price: { $amount }
as-listed-will-be-paid-to = Will be paid to { $payee }
as-listed-cancellation = Cancellation: { $text }
as-listed-refund = Refund: { $text }
as-listed-dispute = Dispute: { $text }
as-listed-payment-timing = Payment: { $timing }
as-listed-quote-valid = The owner's offer stays valid for { $hours } hours
as-listed-tap-holds = This consent holds for { $hours } hours
as-listed-mt-warning = This offering is shown in a machine translation. Read the original before you agree.
as-listed-send-button = Agree and send
as-listed-sent-waiting = Sent. Waiting for the owner's answer.
as-listed-send-failed = Could not send: { $detail }
as-listed-variant-heading = Choose a kind
as-listed-scope-offering = Offering: { $title }
as-listed-scope-variant = Kind: { $label }
as-listed-scope-original-note = Shown in the seller's language; the original text is what binds.
ask-about = About: { $title }
ask-about-variant = About: { $title }, { $variant }
exchanges-agree-as-listed-button = Agree as listed
exchanges-open-shop-button = Open shop
exchanges-open-button = Open
exchanges-hit-price = Price: { $amount }
exchanges-hit-price-unit = Price: { $amount } per { $unit }
exchanges-hit-price-model = Price: { $model }
price-model-per-hour = per hour
price-model-per-unit = per unit
price-model-quote-only = by quote

# --- deals and statement ---
deal-you-give = You give: { $amount }
deal-you-receive = You receive: { $amount }
deal-diff-you-give-more = You give { $amount } more than you receive
deal-diff-you-receive-more = You receive { $amount } more than you give
deal-giver-me = I give
deal-giver-them = They give
deal-kind-service = Service
deal-kind-goods = Goods
deal-kind-money = Money
deal-kind-eep = EEP from the buyer
deal-kind-eep-back = EEP back
quote-eep-return-line = Gives back an EEP of { $amount } (version { $version })
quote-eep-return-required = Choose the promise to give back.
quote-eep-change-suggest = Give { $amount } back as a new EEP
wallet-eep-cause-returned = Returned in a deal
wallet-eep-cause-given-back-to-you = Given back to you
wallet-eep-cause-given-back = Given back
deal-row-when = When
deal-add-line = Add a line
deal-remove-line = Remove
deal-more-terms = More terms
deal-save-defaults = Save as my defaults
deal-saved-defaults = Saved
deal-row-value-hint = What this is worth in { $currency }. Used only for the totals.
deal-from-secs-placeholder = From
deal-to-secs-placeholder = To
deal-error-value-required = Value is required for each commitment
deal-error-window-required = Both dates are required for the time window
deal-error-window-order = The start date must not be after the end date
deal-version = Version { $n }
deal-changes-heading = Changes since version 1
deal-changes-side-give = You give: { $before } → { $after }
deal-changes-side-receive = They give: { $before } → { $after }
deal-changes-added = Added: { $description }
deal-changes-removed = Removed: { $description }
deal-changes-changed = Changed: { $description }
deal-changes-changed-detail = Changed: { $description } ({ $before } → { $after })
deal-suggest-changes = Suggest changes
deal-suggest-prefix = About offer version { $n }:
deal-send-new-version = Send a new version
deal-action-delivered = I delivered
deal-action-paid = I paid
deal-action-received = Received
deal-claimed-giver = You said you delivered
deal-waiting-other-node = Sent. Waiting for the other person's node.
deal-settle-note-placeholder = How it was handed over (optional)
deal-settle-confirm = Confirm
deal-close-give-all = I gave everything
deal-close-receive-all = I received everything
deal-close-not-started = Not started yet
deal-close-sign-button = Sign
deal-unconfirmed-claimed = The giver says it delivered; the receiver did not confirm.
deal-unconfirmed-unrecorded = Nobody recorded anything.

# --- statement ---
statement-title = Statement
statement-period-this-month = This month
statement-period-last-month = Last month
statement-period-this-year = This year
statement-from-label = From:
statement-to-label = To:
statement-show = Show
statement-error-period = Start date must be before end date
statement-fetch-failed = Could not export statement: { $detail }
statement-download-csv = Download CSV
statement-download-json = Download JSON
statement-no-rows = No settled commitments in this period.
statement-direction-given = Given
statement-direction-received = Received
statement-open-heading = Open at end of period
statement-open-none = No commitments open at end of period.
statement-totals-heading = Totals
statement-totals-none = No totals in this period.
statement-kind-goods-or-service = Goods or service
statement-eep-not-available = Not available on this node
statement-eep-unavailable = Could not be read: { $reason }
quote-history-failed = Could not load earlier versions: { $detail }
agreement-load-failed = Failed to load agreement: { $detail }


# Message forwarding: the mode, the first-message question, the forward line.
forward-mode-label = Forward mode
forward-mode-signed = Signed
forward-mode-not-forwardable = Not forwardable
forward-mode-group-notice = Any member can show this message to anyone, with your name.
forward-first-title = Can others forward your messages with your name?
forward-first-signed-explain = Signed: each message carries a signed proof that you wrote it and when. Anyone can check it, and a forward shows your name.
forward-first-not-forwardable-explain = Not forwardable: the message carries no proof, and the Hub gives no forward action for it.
forward-first-to-whom-note = A signed message proves who wrote it and when. It does not say who it was sent to.
forward-first-skip = Skip
forward-settings-heading = Forwarding of my messages
forward-settings-explain = Your default choice for each new message. You can change it for one message in the composer; the default stays.
forward-settings-failed = Could not save the setting: { $detail }
forward-button = Forward
forward-picker-title = Forward to
forward-picker-empty = There is no other chat to forward to.
forward-picker-load-failed = Could not load your chats: { $detail }
forward-refused = Could not forward: { $detail }
forward-line = Forwarded. First written by { $author } on { $date }. Forwarded { $count } { $count ->
        [one] time.
       *[other] times.
    }
forward-line-many = Forwarded. First written by { $author } on { $date }. Forwarded many times.
forward-author-you = you
forward-not-in-contacts = …{ $short } (not in your contacts)
forward-tag-not-forwardable = Not forwardable (the author chose this)
forward-tag-no-origin = Cannot be forwarded (no signed origin)
forward-origin-not-checked = origin could not be checked
forward-signed-tag = Signed
forward-send-not-forwardable = Send as not forwardable
forward-renew-signing = Renew signing
record-forward-listing-heading = Forwarded offering
record-forward-profile-heading = Forwarded profile
record-forward-quote-heading = Forwarded quote
record-forward-categories = Categories: { $categories }
record-forward-quote-parties = Between { $author } and { $counterparty }
record-forward-quote-currency = Currency: { $currency }
record-forward-quote-expiry = Expires: { $date }
record-forward-quote-commitment = Commitment { $id }: { $kind } from { $giver }
record-forward-quote-hidden = Amounts and details are hidden in a forward.
record-forward-not-checked = This record could not be checked.
record-forward-unreadable = This forwarded record could not be read.
record-forward-sent = Forwarded.
record-forward-no-envelope = This record is no longer on this node.
contacts-show-profile = Show profile
contacts-profile-heading = Profile
contacts-no-profile = This contact has no profile to show.
messages-delete-signed-note = The signed origin stays with everyone who has this message, and copies that others already forwarded stay too.

## Images and the shop address

exchanges-hit-show-photo = Show photo
exchanges-hit-photo-unavailable = Photo not available
listing-images-heading = Images
listing-image-add = Add image
listing-image-remove = Remove
listing-image-alt = Short description of the picture
listing-image-too-many = At most 8 images.
listing-image-unreadable = This picture cannot be read. Try another one.
listing-image-missing = Image missing
listing-image-uploading = Uploading the picture...
listing-label-shop-address = Shop address
listing-active-visible-note = An active listing, and its images, can be seen by anyone who has your shop address.
profile-shop-address = Shop Address:
listing-shop-address-required = Add your shop address to your profile (roymctl roym address prints it).
listing-error-storage-full = This node's image storage is full.
listing-error-image-type = That picture is not a JPEG, PNG or WebP.
listing-error-image-too-large = That picture is too large. The limit is 2 MB.
listing-error-image-metadata = That picture still carries location or other metadata. Choose it again so it is drawn again.
listing-error-image-unknown = That image is not stored on this node. Add it again.

## The shop

shop-heading = Your shop
shop-name = Shop name
shop-about = About
shop-link-from-mine = Link from my listing
shop-link-panel-heading = Link from one of my listings
shop-link-own = My listing
shop-link-relation = Relation
shop-link-summary = { $relation } to { $title }
shop-link-save = Save link
shop-link-saved = Link saved.
shop-link-too-many = This listing already has 16 links.
shop-link-republish = Publish again to update exchanges.
shop-link-none = You have no draft or active listings.
shop-link-load-failed = Could not read your listings: { $detail }
shop-translations-heading = By you, in other languages
shop-translation-language = Language
shop-translation-remove = Remove
shop-language = Language
shop-sections = Sections
shop-section-add = Add section
shop-section-remove = Remove
shop-section-name = Section name
shop-featured = Featured listings
shop-save = Save shop
shop-saved = Shop saved.
shop-visible-note = Once you save your shop, its name, about text, sections and images can be seen by anyone who has your shop address.
shop-list-truncated = Showing the first { $count } listings.
shop-error-featured-too-many = At most 8 featured listings.
shop-error-name = A shop needs a name of 1 to 128 bytes.
shop-error-intent-unknown = A section or a featured row names a listing that is not one of your active offerings.
shop-no-owner = This shop has no address.
shop-no-storefront = This person has not saved a shop page. Their offerings are below.
shop-section-loading = Reading this section…
shop-section-failed = Could not read this section: { $detail }
shop-section-missing-one = 1 offering in this section is no longer offered.
shop-section-missing = { $count } offerings in this section are no longer offered.
shop-all-offerings = All offerings
shop-load-failed = Could not read this shop: { $detail }
shop-no-offerings = No offerings match.
shop-hidden = { $count } result(s) were not shown.
shop-truncated = Only part of this shop was read. Choose a category or a price to narrow it.
shop-skipped-currency = { $count } offering(s) in another currency were not shown.{ $atLeast }
shop-at-least = at least
shop-more = More
shop-show-photo = Show photo
shop-photo-unavailable = This photo could not be read.
shop-open-button = Open
shop-ask-button = Ask
shop-agree-button = Agree as listed
shop-result-unreadable = This result could not be read.
shop-filter-heading = Filter
shop-search = Search
shop-search-placeholder = Search this shop
shop-filter-all-categories = All categories
shop-filter-category = Category
shop-filter-price = Price
shop-filter-currency = Currency
shop-filter-min = Lowest
shop-filter-max = Highest
shop-filter-apply = Apply price
shop-filter-bad-currency = Enter a currency code such as INR.
shop-filter-in-return = What I can give
shop-filter-in-return-currency = Money
shop-filter-in-return-eep = EEPs
shop-filter-in-return-goods = Goods or services
shop-filter-include-unpriced = Include offerings without a price
shop-facet-at-least = at least { $count }
shop-filter-sort = Sort
shop-sort-relevance = Best match
shop-sort-newest = Newest
shop-sort-price-asc = Price: low to high
shop-sort-price-desc = Price: high to low
shop-sort-needs-price = Choose a currency first.
shop-unit-price = { $amount } per { $unit }
shop-price-from = from { $amount }
shop-yes = Yes
shop-no = No
shop-offering-back = Back to the list
shop-offering-withdrawn = This offering is no longer offered.
shop-offering-not-found = This offering could not be found.
shop-offering-unreachable = This shop could not be reached.
shop-attributes = Details
shop-variants = Kinds
shop-links = Related listings
shop-link-show = Show
shop-link-failed = This link could not be shown.
listing-links-heading = Related listings
listing-link-add = Add a related listing
listing-link-remove = Remove
listing-link-relation-related = Related
listing-link-relation-accessory = Accessory
listing-link-relation-alternative = Alternative
listing-link-relation-part-of = Part of
listing-link-target = Related listing
listing-error-link-unknown = A related listing is not one of your active offerings.
listing-error-link-target = A listing cannot link to itself. Pick a different listing.

demand-redeem-button = Redeem with this issuer's promise
demand-form-title = Send a request to redeem
demand-eep-label = Promise
demand-variant-label = Kind
demand-note-label = Note (optional)
demand-note-warning = The note may be shown to others.
demand-send = Send
demand-send-failed = Could not send the request: { $detail }
demand-wallet-sent = My requests
demand-wallet-received = Requests to answer
demand-answer-by = Answer by:
demand-no-mailbox = This issuer has no mailbox; the request reaches it only while both nodes are online.
demand-check-proof = Check proof
demand-proof-stored = Stored by the mailbox at { $time }.
demand-proof-failed = Could not check the proof: { $detail }
demand-open-quote = Open the quote
demand-answer-with-quote = Answer with a quote
demand-decline = Decline
demand-decline-reason = Reason (optional)
demand-decline-confirm = Send decline
demand-decline-failed = Could not send the decline: { $detail }
demand-hint-open-offering = To redeem, open one of this issuer's offerings.
demand-state-sent = Sent
demand-state-deposited = Stored at the mailbox
demand-state-delivered = Delivered
demand-state-call-failed = The issuer's service answered with an error
demand-state-undeliverable = Not delivered
demand-state-received = Received
demand-state-quoted = Answered with a quote
demand-state-declined = Declined
demand-state-unanswered = No answer
demand-state-answered-late = Answered late
demand-level-received-not-answered = Received, not answered
demand-level-stored-service-error = Stored, the issuer's service answered with an error
demand-level-stored-never-collected = Stored, never collected
demand-level-received-no-proof = Received by the issuer's node, no proof
demand-level-could-not-reach = Could not reach the issuer
demand-level-no-proof = No proof of delivery
demand-level-weaker = Weaker than a signed decline.
demand-code-version-unknown = The promise version is unknown
demand-code-version-superseded = A later promise version exists
demand-code-eep-closed = The promise is closed
demand-code-eep-expired = The promise has expired
demand-code-eep-claimed = Another deal claimed the promise
demand-code-demand-late = The request arrived after its answer date
demand-code-offering-withdrawn = The offering is withdrawn
demand-code-split-limit = The split is over a limit
demand-code-not-holder = The promise names another holder
demand-error-open = You already have an open request for this promise.
demand-error-answered = This request is already answered.
demand-error-offering-invalid = This offering cannot be used for a request.
demand-error-variant-unknown = This offering has no such kind.
demand-error-answers-missing = Choose a request to answer.
demand-error-decline-cap = The issuer already declined this request too many times today.
quote-price-above = Above the listed price: listed { $listed }, quoted { $quoted }
quote-price-within = At or below the listed price.
quote-price-not-checked = Price not checked.
quote-exchange-same = Exchange: { $exchange }. You got this promise in a deal from the same exchange.
quote-exchange-differs = Check before you accept: you got this promise in a deal from { $exchange }. This quote does not name that exchange.
quote-exchange-added = Check before you accept: this quote names an exchange. The deal in which you got this promise named none.
quote-exchange-none = This quote names no exchange, like the deal in which you got this promise.
quote-exchange-not-checked = Roym cannot check the exchange of this quote. The deal in which this promise was made is not on your node.
quote-category-differs = Check before you accept: the category of this quote is not the category of the offering you chose.
quote-category-differs-want = Check before you accept: the category of this quote is not the category of your want.
quote-category-differs-named = Check before you accept: the category of this quote is not { $category }, the category of the offering you chose.
quote-category-differs-want-named = Check before you accept: the category of this quote is not { $category }, the category of your want.
quote-answers-demand = Answers your request
demand-variant-any = Any kind
demand-no-address = Set your conversation address in your profile first.
demand-proof-missing = No kept proof for this request.
wallet-eep-fork = Two versions of this promise exist. The issuer signed both.
wallet-eep-split = Ask to split
wallet-eep-split-part = Part { $n }
wallet-eep-split-add = Add a part
wallet-eep-split-send = Ask the issuer
wallet-eep-split-count = Use { $min } to { $max } parts, each more than zero.
wallet-eep-split-sum-mismatch = The parts must add up to { $amount }.
wallet-eep-split-asked = Asked the issuer to split this promise.
wallet-eep-split-failed = Could not ask for the split: { $detail }
wallet-holdings-ask = Ask for my promises again
wallet-holdings-title = Ask an issuer for the promises you hold
wallet-holdings-issuer = Ask { $issuer }
wallet-holdings-asked = Asked { $issuer } for your promises.
wallet-holdings-failed = Could not ask: { $detail }
eep-state-claimed = In a redemption
wallet-eep-stated-total = Promises outstanding, stated by you: { $count }, { $amount }
wallet-limits-title = Holding limits
wallet-limit-row = { $issuer }: held { $held }, limit { $limit }
wallet-limit-none = { $issuer } ({ $currency }): no limit
wallet-limit-add = Add a limit
wallet-limit-change = Change
wallet-limit-remove = Remove
wallet-limit-save = Save
wallet-limit-invalid = Enter a limit greater than zero.
quote-limit-projected = With this quote you would hold { $amount } from this person.
quote-limit-over = This is over your limit of { $limit }.
quote-limit-set = Set a limit
statement-eep-at-start = At the start
statement-eep-at-end = At the end
statement-eep-caught-up = Caught up
statement-eep-conflict = Conflict

membership-unknown-authority = Membership: unknown authority (no trusted authority vouches for this membership)
membership-no-credential = Membership: no credential shown
membership-row-issuer = Authority: { $issuer }
exchanges-trust-heading = Trusted authorities
exchanges-trust-empty = You have not trusted any authority yet.
exchanges-trust-issuer = Issuer: { $issuer }
exchanges-trust-address = Address: { $address }
exchanges-trust-remove = Remove
exchanges-trust-remove-failed = Could not remove: { $detail }
exchanges-trust-offer = This authority calls itself { $name } (reported by the authority). Trust it?
exchanges-trust-offer-exchange-label = The exchange calls it { $label }.
exchanges-trust-offer-did = Authority DID: { $issuer }
exchanges-trust-confirm = Trust this authority
exchanges-trust-added = Trusted { $name }.
exchanges-trust-add-failed = Could not trust: { $detail }
exchanges-trust-already = This authority is already trusted: { $name }.

# --- wants and bids ---
tab-wants = Wants
wants-title = Your wants
wants-intro = Describe what you need. Only people you share it with can see it until you publish it.
wants-new = New want
wants-empty = You have no wants yet.
wants-untitled = Untitled want
wants-load-failed = The wants could not be loaded: { $detail }
want-state-open = Open
want-state-closed = Closed
want-state-past-close = Past its close time
want-published-heading = Published to
want-published-withdrawn = Withdrawn
want-published-stopped = Withdrawal stopped after five tries
want-publish-button = Publish
want-publish-heading = Publish to exchanges
want-publish-none = No exchange sources are added yet.
want-publish-none-ticked = Tick at least one exchange.
want-publish-submit = Publish to ticked exchanges
want-published = Published to { $count } exchanges.
want-publish-failed = Publishing failed: { $detail }
want-publish-friends = Also passes wants to: { $names }
want-publish-friends-unread = Could not read which friend exchanges get wants.
want-find-button = Find offerings
want-find-notice = This sends the want's category, area, budget and what you give to every exchange you use.
want-find-none = No offerings match this want.
want-find-failed = Could not find offerings: { $detail }
want-bids-button = Bids
want-close-button = Close want
want-close-confirm = Close this want and decline its open bids?
want-close-done = The want is closed.
want-close-pending = Closing, { $count } still to answer.
want-close-failed = Closing failed: { $detail }
want-editor-heading = Write a want
want-editor-submit = Save want
want-title-placeholder = Need a bag of rice
want-summary-placeholder = One line about the need
want-description-placeholder = Describe what you need, without a street address
want-field-title = Title
want-field-summary = Summary
want-field-categories = Categories
want-field-description = Description
want-field-area = Area
want-field-area-label = Named place
want-area-named = Named place
want-area-circle = Circle
want-area-label-placeholder = Near the market
want-area-lat-placeholder = Centre latitude
want-area-lon-placeholder = Centre longitude
want-area-radius-placeholder = Radius in metres (at least 1000)
want-field-lat = Latitude
want-field-lon = Longitude
want-field-radius = Radius in metres
want-address-warning = Do not write a street address. Everyone can read a published want.
want-field-window-earliest = Window starts (unix seconds)
want-field-window-latest = Window ends (unix seconds)
want-window-earliest-placeholder = Earliest unix seconds
want-window-latest-placeholder = Latest unix seconds
want-field-close = Close time (unix seconds)
want-close-placeholder = Unix seconds when no more bids are taken
want-field-gives = Gives in return
want-gives-currency = Money
want-gives-eep = EEP
want-gives-goods = Goods or service
want-gives-categories-placeholder = Goods or service categories, comma separated
want-field-budget = Set a budget
want-field-budget-currency = Budget currency
want-budget-currency-placeholder = INR रुपया
want-field-budget-max = Maximum amount
want-budget-max-placeholder = Maximum in major units
want-save-failed = The want was not saved: { $detail }
want-error-title = Write a title for the want.
want-error-required = Fill in the want fields first.
want-error-description = Write a description.
want-error-categories = Choose between 1 and 8 categories.
want-error-gives = Choose one thing to give in return.
want-error-area = Choose a named place or a circle of at least 1 km, rounded to 0.01 degrees.
want-error-close-time = Choose a close time after now.
want-error-window = The window must end after it starts.
want-error-budget = Enter a valid budget currency and amount.
want-bids-heading = Bids
want-bids-empty = No bids yet.
want-bids-truncated = More bids exist than this page shows.
want-bids-load-failed = Bids could not be loaded: { $detail }
want-bid-bidder = Bidder: { $bidder }
want-bid-version = Quote version { $n }
want-bid-decline-code = Declined: { $code }
want-bid-totals = You give { $gives } and receive { $receives }.
want-bid-accept = Accept
want-bid-decline = Decline
want-bid-suggest = Suggest changes
want-bid-suggest-prefix = Please change:
want-bid-open-chat = Open chat
want-bid-state-open = Open
want-bid-state-accepting = Accepting
want-bid-state-accepted = Accepted
want-bid-state-declined = Declined
want-bid-state-expired = Expired
want-bid-state-not-formed = Not formed
want-bid-notice-kind = The want does not give that kind in return.
want-bid-notice-earlier = This bid answers an earlier version of the want.
home-notice-none = Opinions about this deal cannot be published, because it names no exchange.
home-notice-where = Opinions about this deal will be published at { $name }, run by { $owner }.
home-notice-elsewhere = This is not the exchange where you found this.
home-notice-checking = Opinions about this deal will be published at { $name }. Checking who runs it…
home-notice-unchecked = Opinions about this deal will be published at { $name }. We could not check who runs it.
home-notice-no-owner = Opinions about this deal will be published at { $name }. The exchange does not say who runs it.
home-notice-other-runs = The other person in this deal runs this exchange. They can remove records there.
record-label-settled-otherwise = settled in another way
record-label-forgiven = forgiven
record-label-complaint-withdrawn = complaint taken back
record-giver-done = The giver says done, { $date }
record-receiver-confirmed = The receiver confirmed on { $date }
record-version-issued = The giver signed this promise
record-version-returned = The receiver signed that this promise came back and is closed
record-version-reinstated = The receiver signed that this promise is valid again
record-failed =
    { $side ->
        [giver] The giver
       *[receiver] The receiver
    } signed that it failed: { $reason }, { $date }
record-report = { $state }. This is the writer's report of { $date }
record-nobody-signed = Nobody signed anything about this
record-disputed = Disputed
record-not-received = The receiver says not received
record-may-not-be-due = The deal was made on { $date }. The work may not be due yet.
record-heading =
    { $n }. { $kind }, from { $who ->
        [publisher] the person who published this record
       *[other] the other person
    }
record-kind-eep-issue = A new promise (EEP)
record-no-report = The writer sent no progress report
record-list-changed = The list of things not received changed on { $date }
record-withdrawn = Taken back: { $label }, { $date }
record-answer-earlier = Written for an earlier version of this record
record-no-answer = This record shows no answer
record-answer-heading = Answer
record-removed =
    The owner of the exchange removed { $what ->
        [answer] the answer
        [withdrawal] the taking back
       *[record] this record
    } on { $date }
record-failed-check =
    { $what ->
        [answer] The answer
        [withdrawal] The taking back
       *[record] This record
    } did not pass our check: { $code }
record-not-checked = Not checked yet
record-read-button = Check this record
outcome-open = Publish the outcome
outcome-heading = Publish the outcome
outcome-no-exchange = Opinions and outcomes of this deal cannot be published, because it names no exchange.
outcome-reading = Reading…
outcome-row-evidence = Your record
outcome-row-response = Your answer
outcome-row-withdrawal = Taking your record back
outcome-waiting = Waiting to send. This can take a few minutes.
outcome-published = Published
outcome-answer-published = Answer published
outcome-taken-back = Taken back
outcome-unconfirmed = We could not confirm that this is published
outcome-not-published = Not published: { $why }
outcome-earlier-still = An earlier version is still published
outcome-earlier-maybe = An earlier version may still be published
outcome-send-receipt-pending = The exchange has the record. Its receipt is not signed yet.
outcome-send-busy = The exchange is busy, or a daily limit is reached.
outcome-send-unreachable = The exchange does not answer.
outcome-send-cannot-sign = The exchange cannot sign a receipt now.
outcome-send-no-exchange = There is no exchange at this address.
outcome-send-receipt-not-valid = The receipt from the exchange is not valid.
outcome-send-lost = This node does not have the signed record any more. Make it again.
outcome-send-other-version = The exchange holds another version. Make the record again.
outcome-send-older = The exchange holds a newer progress report of this deal.
outcome-send-withdrawn = You took your record back, so the exchange takes no new version.
outcome-send-store-full = The exchange has no room for more records.
outcome-send-members-only = This exchange takes records only from its members.
outcome-send-no-publication = Neither of you has a publication at this exchange.
outcome-send-signer-removed = The owner of the exchange takes no records from you.
outcome-send-already-removed = The exchange removed the record of this deal, so it takes nothing new about it.
outcome-send-no-such-record = The exchange does not hold the record that this is about.
outcome-send-other = The exchange answered: { $code }
outcome-refused-in-progress = A record of this deal is still on its way.
outcome-refused-too-large = The record is too large to publish.
outcome-refused-snapshot = You wrote the quote, so your progress report must be in the record. This node has none.
outcome-refused-not-received = You cannot list one of these things any more. Open the form again.
outcome-refused-signing = Signing is not ready on this device.
outcome-refused-other = Your node refused this: { $code }
outcome-publish = Publish
outcome-publish-again = Publish again
outcome-withdraw = Withdraw
outcome-check-again = Check again
outcome-answer = Answer
outcome-answer-again = Answer again
outcome-look-further = Look further
outcome-your-record = Your record
outcome-their-record = Their record
outcome-not-found-newest = Not found among the newest records
outcome-none-of-yours = This exchange shows no record of this deal from you.
outcome-none-of-theirs = This exchange shows no record of this deal from the other person.
outcome-removed-of-person = The owner of the exchange removed records of this person on { $date }
outcome-left-out =
    { $count ->
        [one] { $count } record was not added.
       *[other] { $count } records were not added.
    }
outcome-left-out-ids = Which ones
outcome-form-content = The record says how each part of this deal ended. It shows no price and no description.
outcome-form-public = Everyone can read it.
outcome-form-report = It also holds the seller's latest progress report, even when you are the buyer.
outcome-form-ticked = A box that you tick is public at once.
outcome-form-not-received = I did not receive this
outcome-form-unreadable = We could not read what you listed before. Tick again each thing that you did not receive.
outcome-form-cannot-keep = { $name }: you cannot list this any more, so it is left out.
outcome-publish-confirm = Publish
outcome-withdraw-about = Your record stays visible, marked as taken back.
outcome-withdraw-label = Why you take it back
outcome-withdraw-confirm = Take it back
outcome-answer-about = Your answer stands next to their record. Everyone can read it.
outcome-answer-text = Your answer
outcome-answer-language = Language of the answer
outcome-answer-bytes = { $bytes } of { $max } bytes
outcome-answer-send = Send the answer
record-read-busy = The exchange is busy. Try again later.
evidence-list-open = Records about this person
evidence-list-totals = The exchange says: { $records } records, { $withdrawn } taken back, { $disputed } with things not received
evidence-list-disputed-first = Disputed first
evidence-list-sort-loaded = This sorts only the records that are loaded here.
evidence-list-shown = Shown here: { $count }
evidence-list-twice = The exchange sent this record twice
evidence-list-more = More records
want-bid-notice-home = The bid names an exchange where the want was not published.
want-bid-notice-overflow = The totals overflow and are not shown in full.
want-bid-notice-category = This bid names another category than your want.
exchanges-kind-offerings = Offerings
exchanges-kind-wants = Wants
want-hit-circle = Circle at { $lat }, { $lon } within { $radius } m
want-hit-area = Area: { $area }
want-hit-window = Window: { $earliest } to { $latest }
want-hit-close = Closes { $date }
want-hit-gives = Gives in return: { $gives }
want-hit-budget = Budget: { $amount }
want-hit-source = Found on { $source }
want-hit-issuer = Posted by { $issuer }
want-hit-bid = Bid
quote-bid-on = Bid on: { $want } — found on { $exchange }
quote-your-bid-on-want = Your bid on a want
quote-answers-your-want = Answers your want: { $title }
quote-answers-your-want-no-title = Answers your want
quote-want-unavailable = This want is no longer available, so the bid cannot be revised.
tab-matches = Matches
want-field-notify = Tell me about new offerings
want-first-matches-heading = First matches
listing-field-notify = Tell me about matching wants
matches-title = Matches
matches-role-wanter = For your want
matches-role-offerer = For your offering
matches-exchange = Exchange: { $exchange }
matches-exchange-via = Found at { $exchange }, sent by { $sender }
matches-open-button = Open
matches-seen-label = Seen
matches-mark-seen-button = Mark seen
matches-mute-button = Stop matches for this
matches-unmute-button = Turn matches back on
matches-action-failed = That did not work: { $detail }
matches-load-failed = Matches could not be loaded: { $detail }
matches-empty = No matches yet.
matches-muted-heading = Muted
matches-muted-label = Muted
matches-muted-load-failed = Muted intents could not be loaded: { $detail }
matches-muted-empty = No muted intents.
matches-show-more = Show more
matches-new-matches = New matches

exchanges-friends-too = Also search friend exchanges
exchanges-found-through = Found at { $friend }, through { $asked }
exchanges-friend-line-more = { $friend } has more results.
exchanges-friend-line-error = { $friend }: { $reason }
exchanges-friend-line-not-asked = { $friend } was not searched.
exchanges-friends-after-own = Results from friend exchanges come after this exchange's own results.
exchanges-search-friend = Search this friend
synorg-friends-heading = Friend exchanges
synorg-friends-help = This exchange can pass searches on to up to { $max } friend exchanges.
synorg-friends-none = No friend exchanges.
synorg-friends-add-address = did:key:... (friend exchange address)
synorg-friends-add-label = your label for it (optional)
synorg-friends-add-button = Add friend
synorg-friends-bad-address = Paste an address that starts with did:key:.
synorg-friends-full = You can add up to { $max } friends.
synorg-friends-check = Check
synorg-friends-check-ok = It answers: { $name }
synorg-friends-check-failed = No answer: { $detail }
synorg-friends-remove = Remove
synorg-friends-ask-too = Ask friends too
synorg-friends-note-old-wants = A want that is already published is not sent to a new friend.
synorg-friends-note-wants = Wants go to friends even when searches do not.
synorg-friends-save-note = Save the exchange settings to keep these changes.
