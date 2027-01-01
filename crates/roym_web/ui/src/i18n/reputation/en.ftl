# Texts of the reputation screens. They load only when such a screen opens,
# through `loadReputationTexts()`. A text that the main script draws stays in
# `../en.ftl`.

home-notice-where = Opinions about this deal will be published at { $name }, run by { $owner }.
home-notice-elsewhere = This is not the exchange where you found this.
home-notice-no-owner = Opinions about this deal will be published at { $name }. The exchange does not say who runs it. Whoever runs it can read an opinion before it is published.
home-notice-other-runs = The other person in this deal runs this exchange. They can read your opinion before they write theirs, and they can remove records there.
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
record-formed =
    { $how ->
        [quote] The deal was made from a quote.
        [as-listed-confirmed] The deal was made from a listed offer, and the seller confirmed it.
        [as-listed-instant] The deal was made at once from a listed offer. This is a weak sign.
       *[unknown] This record does not say how the deal was made.
    }
record-final-soon = Every part ended less than 10 minutes after the deal was made.
record-demand-open = A demand was signed. This record shows no answer. No proof of delivery.
record-demand-answer-unchecked = A demand was signed. There is an answer beside this record, but it was not confirmed here.
record-list-changed = The list of things not received changed on { $date }
record-withdrawn = Taken back: { $label }, { $date }
record-answer-earlier = Written for an earlier version of this record
record-answer-unread = There is an answer. Read it at { $name }.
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
outcome-heading = Publish the outcome
outcome-reading = Reading…
outcome-row-evidence = Your record
outcome-row-response = Your answer
outcome-row-withdrawal = Taking your record back
outcome-row-opinion = Your opinion
outcome-row-opinion-response = Your answer to their opinion
outcome-row-opinion-withdrawal = Taking your opinion back
outcome-row-final-proof = Report that the work ended
outcome-waiting = Waiting to send. This can take a few minutes.
outcome-published = Published
outcome-answer-published = Answer published
outcome-taken-back = Taken back
outcome-final-proof-taken = The exchange has it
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
outcome-form-content = The record names both of you and says how each part of this deal ended. It shows no description.
outcome-form-no-price = It shows no price.
outcome-form-promise = This deal has a promise (EEP). Its amount and its holder become public.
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
outcome-answer-records = Signed records of this deal go with your text.
outcome-answer-text = Your answer
outcome-answer-language = Language of the answer
outcome-answer-bytes = { $bytes } of { $max } bytes
outcome-answer-send = Send the answer
outcome-kept = Kept on your node
outcome-opinion-taken = The exchange has your opinion
outcome-opinion-answer-taken = The exchange has your answer
outcome-not-sent = Not sent: { $why }
outcome-unconfirmed-closed = We could not confirm that the exchange has it
outcome-earlier-held = The exchange still has an earlier version
outcome-earlier-held-maybe = The exchange may still have an earlier version
outcome-send-window-closed = Your time to write has ended.
outcome-send-opinion-published = The opinion is published, so it cannot be changed.
outcome-send-rating-lowered = A rating cannot be lowered after the other person can read it.
outcome-send-record-refused = The exchange refused this record.
outcome-send-record-not-allowed = The exchange does not allow this.
outcome-send-agreement-unknown = The exchange does not know this deal yet.
outcome-send-not-a-party = The exchange says that you are not part of this deal.
outcome-send-not-home = This is not the exchange of this deal.
outcome-send-request-expired = The request was too old. Try again.
outcome-send-proof = The proof of this deal did not pass the exchange's check.
outcome-send-opinion-withdrawn = You took your opinion back, so the exchange takes no new one.
outcome-send-opinion-already-removed = The exchange removed the opinion of this deal, so it takes nothing new about it.
outcome-refused-window-closed = Your time to write has ended.
outcome-refused-opinion-published = The opinion is published, so it cannot be changed.
outcome-refused-rating-lowered = You cannot lower your rating after the other person can read it.
outcome-refused-withdrawn = You took it back, so you cannot write a new one.
outcome-refused-record = This record is not allowed as it is.
outcome-refused-record-not-allowed = This is not allowed for this deal now.
outcome-refused-no-such-record = There is nothing here to change or answer.
outcome-refused-not-a-party = You are not part of this deal.
outcome-refused-not-home = This is not the exchange of this deal.
outcome-refused-no-home = This deal names no exchange.
outcome-refused-proof = The proof of this deal did not pass the check.
outcome-form-opinion-first = You can write your opinion first. The other person can read this list at once, and can then write about you.
opinion-heading = Opinions
opinion-no-exchange = This deal names no exchange. Your opinion is kept on your node. Only you can see it.
opinion-yours = Your opinion
opinion-theirs = Their opinion
opinion-your-words = What you wrote
opinion-card-rating = Rating: { $rating }
opinion-card-dates = Deal made on { $deal }. The exchange got this opinion on { $date }.
opinion-rating-label = Your rating
opinion-rating-bad = Bad
opinion-rating-fair = Fair
opinion-rating-good = Good
opinion-rating-none = No rating
opinion-text-label = Your opinion
opinion-language-label = Language of your opinion
opinion-write = Write your opinion
opinion-change = Change your opinion
opinion-take-back = Take your opinion back
opinion-delete = Delete your opinion
opinion-answer = Answer their opinion
opinion-answer-again = Answer their opinion again
opinion-send = Send your opinion
opinion-keep = Keep your opinion
opinion-delete-confirm = Delete
opinion-delete-about = This removes your opinion from your node. Nobody else has it.
opinion-answer-about = Your answer stands next to their opinion. Who can read their opinion can also read your answer.
opinion-form-kept = Your opinion stays on your node. Only you can see it.
opinion-form-who = The exchange shows your opinion to { $name } when both of you have written, or when their time to write has ended. At least 7 days after that, it shows it to everyone.
opinion-form-change-sealed = The exchange has shown your opinion to nobody, so you can change anything. If it shows it to { $name } before it gets this, you cannot lower your rating, and everyone will also see your first version.
opinion-form-change-revealed = { $name } can already read it. You can keep your rating or raise it. If you gave no rating, you can only keep that or choose Good. Everyone will also see your first version.
opinion-form-chat = Do not show your opinion in a chat before it is published.
opinion-take-back-sealed = If the exchange still shows your opinion to nobody when it gets this, your opinion is removed. If it already shows it to { $name }, your opinion stays visible, marked as taken back. You cannot write another one. It still counts as written, so the other opinion opens when it arrives.
opinion-take-back-read = Your opinion stays visible, marked as taken back. You cannot write another one.
opinion-sealed-mine = The exchange keeps your opinion closed. It does not show it to { $name } yet.
opinion-gone = The exchange does not have your opinion any more.
opinion-form-off = You cannot send this now.
opinion-form-off-withdrawn = You took your opinion back, so you cannot send this.
opinion-taken-back-sealed = You took your opinion back before the exchange showed it to anyone.
opinion-revealed = The opinions of this deal are open to you and { $name }. The exchange does not show them to other people yet.
opinion-published-now = The opinions of this deal are published. Everyone can read them.
opinion-publish-latest = Everyone can read them from { $date } at the latest.
opinion-publish-on = Everyone can read them from { $date }.
opinion-resolution-can = Until then you can change your opinion or take it back.
opinion-other-withdrew = They took their opinion back before the exchange showed it to anyone.
opinion-other-removed = The exchange's owner removed their opinion before it was shown to anyone.
opinion-other-wrote-none = { $name } did not write an opinion.
opinion-other-wrote-told = { $name } wrote about this deal at { $exchange }. Roym told the exchange that the deal ended. Your window to write ends on { $date }.
opinion-other-wrote = { $name } wrote about this deal at { $exchange }. Your window to write ends on { $date }.
opinion-other-wrote-ended = { $name } wrote about this deal at { $exchange }. Your window to write ended on { $date }.
opinion-window-soon = You have less than 2 days left to write.
opinion-first-ended = Your time to write has ended, so you cannot write an opinion now.
opinion-first-ended-on = Your time to write ended on { $date }.
opinion-first-maybe-ended = Your time to write may have ended on { $date }. It is longer when { $name } wrote. Press “Check again” to see.
opinion-first-until = You can write your opinion at least until { $date }.
opinion-not-checked = This opinion is not checked yet
opinion-read-button = Check this opinion
opinion-failed-check = This opinion did not pass our check: { $code }
opinion-removed = The owner of the exchange removed this opinion on { $date }
opinion-revised = Changed after it was opened
opinion-first-version = First version
opinion-answer-earlier = Written for an earlier version of this opinion
opinion-before-end = Written before the work ended
opinion-after-end =
    { $days ->
        [one] Written { $days } day after the work ended
       *[other] Written { $days } days after the work ended
    }
opinion-read-cannot-sign = This node cannot ask about opinions, because signing is not ready on this device.
record-read-busy = The exchange is busy. Try again later.
evidence-list-open = Records and opinions about this person
evidence-list-totals = The exchange says: { $records } records, { $withdrawn } taken back, { $disputed } with things not received
evidence-list-disputed-first = Disputed first
evidence-list-sort-loaded = This sorts only the records that are loaded here.
evidence-list-shown = Shown here: { $count }
evidence-list-twice = The exchange sent this record twice
evidence-list-more = More records
evidence-list-opinion-by = Opinion by { $name }
opinion-list-heading = Opinions
opinion-list-totals = The exchange says: { $opinions } opinions: { $good } good, { $fair } fair, { $bad } bad, { $unrated } with no rating. { $withdrawn } taken back.
opinion-list-low-first = Low ratings first
opinion-list-twice = The exchange sent this opinion twice
opinion-list-more = More opinions

## Asking contacts about a person

contact-ask-warning = Each contact sees that you asked. The question does not name the person, but somebody with changed software can guess the name.
contact-ask-reading = Reading your contacts…
contact-ask-no-contacts = You have no contacts to ask. Add a contact first.
contact-ask-send = Ask
contact-ask-limit = You can ask at most 20 contacts about one person.
contact-ask-not-sent = Not sent. You can ask again.
contact-ask-waiting = No answer yet. This says nothing about the person.
contact-ask-no-answer = No answer. This says nothing about the person.
contact-ask-answered = Answered
contact-ask-count = { $answered } of { $asked } contacts answered.
contact-answer-from = From your contact { $name }
contact-answer-parts = { $arrived } of { $of } parts arrived.
contact-answer-lost = { $name } answered. The answer cannot be shown after a restore. You can ask again.
contact-answer-deal-made = Deal made on { $date }
contact-answer-opinion = The opinion of { $name }
contact-answer-written = Written on { $date }
contact-answer-heading =
    { $n }. { $kind }, from { $who ->
        [contact] { $name }
       *[other] the other person
    }
contact-refused-subject-is-owner = You cannot ask about yourself.
contact-refused-contact-is-subject = You cannot ask a person about themselves.
contact-refused-not-a-contact = This person is not a contact that can get a message.
contact-refused-already-asked = You asked this contact already. Wait for the answer.
contact-refused-too-many-contacts = You asked 20 contacts about this person already.
contact-refused-too-many-questions = You asked this contact 10 questions in the last day. Try again later.
contact-refused-question-unknown = This question is not on your node.
contact-refused-question-expired = The time to answer this question has ended.
contact-refused-question-closed = This question takes no more answers.
contact-refused-item-not-allowed = You cannot send this deal or opinion for this question.
contact-refused-bad-count = The number of cards does not fit what was sent already.
contact-refused-opinion-not-published = Others cannot read this opinion yet.
contact-refused-opinion-withdrawn = You took this opinion back.
contact-refused-home-exchange-silent = The exchange does not answer now.
contact-refused-answer-too-large = This is too large to send.

## Answering a contact

contact-notice-heading = Questions from your contacts
contact-question-about = { $asker } asks you about { $subject }.
contact-question-choose = Choose what to send
contact-question-progress = You sent { $sent } of { $of }.
contact-question-deal-shows = A deal shows that you and this person made a deal, what kinds of things were given, and how it went. It holds no price and no description.
contact-question-opinion-shows = An opinion shows your rating, your words and the deal.
contact-question-keeps = { $asker } can keep it and show it to others.
contact-question-choose-all = Choose everything that you want to send before you press Send. The number of cards cannot grow later.
contact-question-deal = Deal made on { $date }
contact-question-at-exchange = Your opinion is at { $name }
contact-question-send-deal = Send the deal
contact-question-send-opinion = Send your opinion
contact-question-sent-deal = The deal was sent.
contact-question-sent-opinion = Your opinion was sent.
contact-question-unsent-deal = The deal was not sent.
contact-question-unsent-opinion = Your opinion was not sent.
contact-question-did-not-go = This did not go. You can try again.
contact-question-send-again = Send again
contact-question-send = Send
contact-question-nothing = Send nothing
contact-question-nothing-more = Send nothing more
contact-question-no-deals = You have no deal to show.
contact-standing-about = About { $name }
contact-standing-no-match = You have no deal with the person in this question. Nothing is sent back.
contact-standing-about-the-asker = This question is about the person who asked. Nothing is sent.
contact-standing-answered = You answered this question.
contact-standing-declined = You chose not to send more.
contact-standing-off = Your Safety settings say not to answer such questions. Nothing is sent.
contact-standing-expired = The time to answer this question has ended.
contact-standing-not-a-contact = The sender was not in your contacts. Nothing is sent.
contact-standing-too-many = This contact asked too many questions. Nothing is sent.
view-about = What is known about { $name }
view-shown-heading = What they show
view-shown-stated = Stated by the participant
view-shown-on = Shown on { $date }
view-total-note = The total of promises is stated by the issuer and not checked.
view-shown-chosen = Chosen by the participant
view-shown-deal-made = Deal made on { $date }
view-shown-commitment =
    { $n }. { $kind }, from { $who ->
        [subject] this person
       *[other] the other person
    }
view-shown-others = Different people in these deals: { $count }
view-shown-nothing = They showed nothing that is still here.
view-contacts-heading = Your contacts
view-published-heading = Published at exchanges
view-published-at = Published at { $name }
view-lookup-note = Each exchange read here can see that you looked up this person. Their friend exchanges can see that somebody looked up this person.
view-no-exchange = You have no exchange to read from.
view-publishers = Different people with a checked record or opinion here: { $count }
view-closed-group = The exchange's list says that { $inside } of { $counted } reviewers mostly trade with each other.
view-closed-group-failed = It could not be checked whether the reviewers mostly trade with each other.
view-warn-nobody = Nobody whom you trust stands behind the records read here. Be careful.
view-warn-incomplete = What was read here could not be checked completely.
view-warn-many-in-day = More than 5 of the deals here were made with the same person on one day.
view-opinions-heading = Opinions
view-already-shown = This is already shown above.
view-friend-heading = Through its friend { $name }
view-friend-asked-by = Asked by { $names }.
view-friend-no-group-check = These records were not checked for a closed group.
view-friend-no-answer = It did not answer: { $reason }.
view-friend-not-all = Not everything that this friend holds was read here.
view-friend-read-there = Read there
contact-answer-opinions-heading = Opinions
show-heading = Show my record
show-warning = They will see who you made this deal with, the day, the category and how each part ended. Their Hub shows this for up to 90 days, and they can keep a copy. Deleting the message does not take it back.
show-standing-choice = Numbers about all my deals
show-deal-choice = Deal with { $other }, made on { $date }
show-more = Older deals
show-send = Send
show-not-sent = It was not sent. Try again.
show-refused-not-a-direct-chat = You can show this only in a chat with one person.
show-refused-deal-not-formed = Both parties have not signed this deal yet.
show-refused-answer-too-large = This deal is too large to show in one card.
show-refused-outstanding-unknown = Your node could not count the promises outstanding. Try again later.
show-refused-too-many-currencies = You have promises in too many currencies to show in one card.
show-refused-nothing-to-show = You have no deal that both parties signed.
