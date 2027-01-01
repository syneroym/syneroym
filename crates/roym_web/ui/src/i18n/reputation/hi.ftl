# Texts of the reputation screens in Hindi. They load with Hindi.

home-notice-where = इस सौदे के बारे में राय { $name } पर प्रकाशित होगी, जिसे { $owner } चलाता है।
home-notice-elsewhere = यह वह एक्सचेंज नहीं है जहाँ आपको यह मिला था।
home-notice-no-owner = इस सौदे के बारे में राय { $name } पर प्रकाशित होगी। एक्सचेंज यह नहीं बताता कि इसे कौन चलाता है। जो इसे चलाता है, वह राय को प्रकाशित होने से पहले पढ़ सकता है।
home-notice-other-runs = इस सौदे का दूसरा व्यक्ति इस एक्सचेंज को चलाता है। वह अपनी राय लिखने से पहले आपकी राय पढ़ सकता है, और वहाँ से रिकॉर्ड हटा सकता है।
record-label-settled-otherwise = किसी और तरीके से सुलझा
record-label-forgiven = माफ़ किया
record-label-complaint-withdrawn = शिकायत वापस ली
record-giver-done = देने वाला कहता है कि हो गया, { $date }
record-receiver-confirmed = पाने वाले ने { $date } को पुष्टि की
record-version-issued = देने वाले ने इस वादे पर हस्ताक्षर किए
record-version-returned = पाने वाले ने हस्ताक्षर किए कि यह वादा लौट आया और बंद है
record-version-reinstated = पाने वाले ने हस्ताक्षर किए कि यह वादा फिर से मान्य है
record-failed =
    { $side ->
        [giver] देने वाले
       *[receiver] पाने वाले
    } ने हस्ताक्षर किए कि यह विफल रहा: { $reason }, { $date }
record-report = { $state }। यह लिखने वाले की { $date } की रिपोर्ट है
record-nobody-signed = इस पर किसी ने कुछ हस्ताक्षर नहीं किए
record-disputed = विवादित
record-not-received = पाने वाला कहता है कि नहीं मिला
record-may-not-be-due = सौदा { $date } को हुआ था। हो सकता है काम का समय अभी न आया हो।
record-heading =
    { $n }. { $kind }, { $who ->
        [publisher] यह रिकॉर्ड प्रकाशित करने वाले की ओर से
       *[other] दूसरे व्यक्ति की ओर से
    }
record-kind-eep-issue = नया वादा (EEP)
record-no-report = लिखने वाले ने कोई प्रगति रिपोर्ट नहीं भेजी
record-formed =
    { $how ->
        [quote] यह सौदा एक भाव (कोटेशन) से बना।
        [as-listed-confirmed] यह सौदा सूचीबद्ध प्रस्ताव से बना, और बेचने वाले ने इसकी पुष्टि की।
        [as-listed-instant] यह सौदा सूचीबद्ध प्रस्ताव से तुरंत बना। यह कमज़ोर संकेत है।
       *[unknown] यह रिकॉर्ड नहीं बताता कि सौदा कैसे बना।
    }
record-final-soon = सौदा बनने के 10 मिनट के अंदर हर हिस्सा पूरा हो गया।
record-demand-open = एक माँग पर हस्ताक्षर हुए। इस रिकॉर्ड में कोई जवाब नहीं है। डिलीवरी का कोई सबूत नहीं।
record-demand-answer-unchecked = एक माँग पर हस्ताक्षर हुए। इस रिकॉर्ड के साथ एक जवाब है, पर उसकी यहाँ पुष्टि नहीं हुई।
record-list-changed = न मिली चीज़ों की सूची { $date } को बदली
record-withdrawn = वापस लिया गया: { $label }, { $date }
record-answer-earlier = इस रिकॉर्ड के पुराने संस्करण के लिए लिखा गया
record-answer-unread = एक जवाब है। उसे { $name } पर पढ़ें।
record-no-answer = इस रिकॉर्ड में कोई जवाब नहीं है
record-answer-heading = जवाब
record-removed =
    एक्सचेंज के मालिक ने { $date } को { $what ->
        [answer] जवाब हटाया
        [withdrawal] वापसी हटाई
       *[record] यह रिकॉर्ड हटाया
    }
record-failed-check =
    { $what ->
        [answer] जवाब हमारी जाँच में पास नहीं हुआ
        [withdrawal] वापसी हमारी जाँच में पास नहीं हुई
       *[record] यह रिकॉर्ड हमारी जाँच में पास नहीं हुआ
    }: { $code }
record-not-checked = अभी जाँचा नहीं गया
record-read-button = यह रिकॉर्ड जाँचें
outcome-heading = नतीजा प्रकाशित करें
outcome-reading = पढ़ा जा रहा है…
outcome-row-evidence = आपका रिकॉर्ड
outcome-row-response = आपका जवाब
outcome-row-withdrawal = आपके रिकॉर्ड की वापसी
outcome-row-opinion = आपकी राय
outcome-row-opinion-response = उनकी राय पर आपका जवाब
outcome-row-opinion-withdrawal = आपकी राय की वापसी
outcome-row-final-proof = काम पूरा होने की रिपोर्ट
outcome-waiting = भेजने का इंतज़ार है। इसमें कुछ मिनट लग सकते हैं।
outcome-published = प्रकाशित
outcome-answer-published = जवाब प्रकाशित
outcome-taken-back = वापस लिया गया
outcome-final-proof-taken = एक्सचेंज को मिल गई
outcome-unconfirmed = हम पुष्टि नहीं कर सके कि यह प्रकाशित है
outcome-not-published = प्रकाशित नहीं हुआ: { $why }
outcome-earlier-still = पुराना संस्करण अब भी प्रकाशित है
outcome-earlier-maybe = पुराना संस्करण अब भी प्रकाशित हो सकता है
outcome-send-receipt-pending = एक्सचेंज के पास रिकॉर्ड है। उसकी रसीद पर अभी हस्ताक्षर नहीं हुए।
outcome-send-busy = एक्सचेंज व्यस्त है, या दिन की सीमा पूरी हो गई।
outcome-send-unreachable = एक्सचेंज जवाब नहीं दे रहा।
outcome-send-cannot-sign = एक्सचेंज अभी रसीद पर हस्ताक्षर नहीं कर सकता।
outcome-send-no-exchange = इस पते पर कोई एक्सचेंज नहीं है।
outcome-send-receipt-not-valid = एक्सचेंज की रसीद मान्य नहीं है।
outcome-send-lost = इस नोड के पास अब हस्ताक्षर किया रिकॉर्ड नहीं है। इसे फिर बनाएँ।
outcome-send-other-version = एक्सचेंज के पास दूसरा संस्करण है। रिकॉर्ड फिर बनाएँ।
outcome-send-older = एक्सचेंज के पास इस सौदे की नई प्रगति रिपोर्ट है।
outcome-send-withdrawn = आपने अपना रिकॉर्ड वापस ले लिया, इसलिए एक्सचेंज नया संस्करण नहीं लेता।
outcome-send-store-full = एक्सचेंज में और रिकॉर्ड के लिए जगह नहीं है।
outcome-send-members-only = यह एक्सचेंज केवल अपने सदस्यों से रिकॉर्ड लेता है।
outcome-send-no-publication = आप दोनों में से किसी का भी इस एक्सचेंज पर प्रकाशन नहीं है।
outcome-send-signer-removed = एक्सचेंज का मालिक आपसे कोई रिकॉर्ड नहीं लेता।
outcome-send-already-removed = एक्सचेंज ने इस सौदे का रिकॉर्ड हटा दिया, इसलिए वह इसके बारे में नया कुछ नहीं लेता।
outcome-send-no-such-record = एक्सचेंज के पास वह रिकॉर्ड नहीं है जिसके बारे में यह है।
outcome-send-other = एक्सचेंज ने जवाब दिया: { $code }
outcome-refused-in-progress = इस सौदे का एक रिकॉर्ड अभी रास्ते में है।
outcome-refused-too-large = रिकॉर्ड प्रकाशित करने के लिए बहुत बड़ा है।
outcome-refused-snapshot = प्रस्ताव आपने लिखा था, इसलिए रिकॉर्ड में आपकी प्रगति रिपोर्ट होनी चाहिए। इस नोड के पास कोई रिपोर्ट नहीं है।
outcome-refused-not-received = इनमें से एक चीज़ अब सूची में नहीं रख सकते। फ़ॉर्म फिर खोलें।
outcome-refused-signing = इस उपकरण पर हस्ताक्षर करना अभी तैयार नहीं है।
outcome-refused-other = आपके नोड ने इसे ठुकराया: { $code }
outcome-publish = प्रकाशित करें
outcome-publish-again = फिर प्रकाशित करें
outcome-withdraw = वापस लें
outcome-check-again = फिर जाँचें
outcome-answer = जवाब दें
outcome-answer-again = फिर जवाब दें
outcome-look-further = और आगे देखें
outcome-your-record = आपका रिकॉर्ड
outcome-their-record = उनका रिकॉर्ड
outcome-not-found-newest = सबसे नए रिकॉर्डों में नहीं मिला
outcome-none-of-yours = इस एक्सचेंज पर इस सौदे का आपका कोई रिकॉर्ड नहीं दिखता।
outcome-none-of-theirs = इस एक्सचेंज पर इस सौदे का दूसरे व्यक्ति का कोई रिकॉर्ड नहीं दिखता।
outcome-removed-of-person = एक्सचेंज के मालिक ने { $date } को इस व्यक्ति के रिकॉर्ड हटाए
outcome-left-out =
    { $count ->
        [one] { $count } रिकॉर्ड नहीं जोड़ा गया।
       *[other] { $count } रिकॉर्ड नहीं जोड़े गए।
    }
outcome-left-out-ids = कौन से
outcome-form-content = रिकॉर्ड आप दोनों की पहचान बताता है और यह भी कि इस सौदे का हर हिस्सा कैसे खत्म हुआ। इसमें कोई विवरण नहीं दिखता।
outcome-form-no-price = इसमें कोई दाम नहीं दिखता।
outcome-form-promise = इस सौदे में एक वादा (EEP) है। उसकी रकम और वह किसके पास है, यह सार्वजनिक हो जाता है।
outcome-form-public = इसे हर कोई पढ़ सकता है।
outcome-form-report = इसमें विक्रेता की नई प्रगति रिपोर्ट भी होती है, चाहे आप खरीदार हों।
outcome-form-ticked = जिस डिब्बे पर आप निशान लगाते हैं वह तुरंत सार्वजनिक होता है।
outcome-form-not-received = मुझे यह नहीं मिला
outcome-form-unreadable = हम नहीं पढ़ सके कि आपने पहले क्या लिखा था। जो चीज़ नहीं मिली, उस पर फिर निशान लगाएँ।
outcome-form-cannot-keep = { $name }: इसे अब सूची में नहीं रख सकते, इसलिए यह छोड़ा जाएगा।
outcome-publish-confirm = प्रकाशित करें
outcome-withdraw-about = आपका रिकॉर्ड दिखता रहेगा, "वापस लिया गया" के निशान के साथ।
outcome-withdraw-label = आप इसे क्यों वापस ले रहे हैं
outcome-withdraw-confirm = वापस लें
outcome-answer-about = आपका जवाब उनके रिकॉर्ड के पास रहता है। इसे हर कोई पढ़ सकता है।
outcome-answer-records = इस सौदे के हस्ताक्षरित रिकॉर्ड आपके जवाब के साथ जाते हैं।
outcome-answer-text = आपका जवाब
outcome-answer-language = जवाब की भाषा
outcome-answer-bytes = { $max } में से { $bytes } बाइट
outcome-answer-send = जवाब भेजें
outcome-kept = आपके नोड पर रखी गई
outcome-opinion-taken = एक्सचेंज को आपकी राय मिल गई
outcome-opinion-answer-taken = एक्सचेंज को आपका जवाब मिल गया
outcome-not-sent = नहीं भेजा गया: { $why }
outcome-unconfirmed-closed = हम पुष्टि नहीं कर सके कि एक्सचेंज को यह मिला
outcome-earlier-held = एक्सचेंज के पास अब भी पुराना संस्करण है
outcome-earlier-held-maybe = एक्सचेंज के पास अब भी पुराना संस्करण हो सकता है
outcome-send-window-closed = आपका लिखने का समय खत्म हो गया।
outcome-send-opinion-published = राय प्रकाशित हो चुकी है, इसलिए बदली नहीं जा सकती।
outcome-send-rating-lowered = दूसरे व्यक्ति के पढ़ सकने के बाद रेटिंग घटाई नहीं जा सकती।
outcome-send-record-refused = एक्सचेंज ने यह रिकॉर्ड ठुकरा दिया।
outcome-send-record-not-allowed = एक्सचेंज इसकी अनुमति नहीं देता।
outcome-send-agreement-unknown = एक्सचेंज अभी इस सौदे को नहीं जानता।
outcome-send-not-a-party = एक्सचेंज के अनुसार आप इस सौदे में शामिल नहीं हैं।
outcome-send-not-home = यह इस सौदे का एक्सचेंज नहीं है।
outcome-send-request-expired = अनुरोध बहुत पुराना हो गया था। फिर कोशिश करें।
outcome-send-proof = इस सौदे का सबूत एक्सचेंज की जाँच में पास नहीं हुआ।
outcome-send-opinion-withdrawn = आपने अपनी राय वापस ले ली, इसलिए एक्सचेंज नई राय नहीं लेता।
outcome-send-opinion-already-removed = एक्सचेंज ने इस सौदे की राय हटा दी, इसलिए वह इसके बारे में नया कुछ नहीं लेता।
outcome-refused-window-closed = आपका लिखने का समय खत्म हो गया।
outcome-refused-opinion-published = राय प्रकाशित हो चुकी है, इसलिए बदली नहीं जा सकती।
outcome-refused-rating-lowered = दूसरे व्यक्ति के पढ़ सकने के बाद आप रेटिंग घटा नहीं सकते।
outcome-refused-withdrawn = आपने इसे वापस ले लिया, इसलिए आप नया नहीं लिख सकते।
outcome-refused-record = यह रिकॉर्ड इस रूप में स्वीकार नहीं है।
outcome-refused-record-not-allowed = इस सौदे के लिए अभी इसकी अनुमति नहीं है।
outcome-refused-no-such-record = यहाँ बदलने या जवाब देने के लिए कुछ नहीं है।
outcome-refused-not-a-party = आप इस सौदे में शामिल नहीं हैं।
outcome-refused-not-home = यह इस सौदे का एक्सचेंज नहीं है।
outcome-refused-no-home = इस सौदे में कोई एक्सचेंज नहीं लिखा है।
outcome-refused-proof = इस सौदे का सबूत जाँच में पास नहीं हुआ।
outcome-form-opinion-first = आप पहले अपनी राय लिख सकते हैं। दूसरा व्यक्ति यह सूची तुरंत पढ़ सकता है, और फिर आपके बारे में लिख सकता है।
opinion-heading = राय
opinion-no-exchange = इस सौदे में कोई एक्सचेंज नहीं लिखा है। आपकी राय आपके नोड पर रहती है। इसे केवल आप देख सकते हैं।
opinion-yours = आपकी राय
opinion-theirs = उनकी राय
opinion-your-words = आपने जो लिखा
opinion-card-rating = रेटिंग: { $rating }
opinion-card-dates = सौदा { $deal } को हुआ। एक्सचेंज को यह राय { $date } को मिली।
opinion-rating-label = आपकी रेटिंग
opinion-rating-bad = खराब
opinion-rating-fair = ठीक-ठाक
opinion-rating-good = अच्छी
opinion-rating-none = कोई रेटिंग नहीं
opinion-text-label = आपकी राय
opinion-language-label = आपकी राय की भाषा
opinion-write = अपनी राय लिखें
opinion-change = अपनी राय बदलें
opinion-take-back = अपनी राय वापस लें
opinion-delete = अपनी राय मिटाएँ
opinion-answer = उनकी राय का जवाब दें
opinion-answer-again = उनकी राय का फिर जवाब दें
opinion-send = राय भेजें
opinion-keep = राय रखें
opinion-delete-confirm = मिटाएँ
opinion-delete-about = इससे आपकी राय आपके नोड से हट जाती है। यह किसी और के पास नहीं है।
opinion-answer-about = आपका जवाब उनकी राय के पास रहता है। जो उनकी राय पढ़ सकता है, वह आपका जवाब भी पढ़ सकता है।
opinion-form-kept = आपकी राय आपके नोड पर रहती है। इसे केवल आप देख सकते हैं।
opinion-form-who = एक्सचेंज आपकी राय { $name } को तब दिखाता है जब आप दोनों लिख दें, या जब उनका लिखने का समय खत्म हो जाए। उसके कम से कम 7 दिन बाद वह इसे सबको दिखाता है।
opinion-form-change-sealed = एक्सचेंज ने आपकी राय किसी को नहीं दिखाई है, इसलिए आप कुछ भी बदल सकते हैं। अगर यह बदलाव पहुँचने से पहले वह इसे { $name } को दिखा देता है, तो आप रेटिंग घटा नहीं सकते, और सबको आपका पहला संस्करण भी दिखेगा।
opinion-form-change-revealed = { $name } इसे पढ़ सकते हैं। आप रेटिंग वही रख सकते हैं या बढ़ा सकते हैं। अगर आपने कोई रेटिंग नहीं दी थी, तो आप वही रख सकते हैं या "अच्छी" चुन सकते हैं। सब आपका पहला संस्करण भी देखेंगे।
opinion-form-chat = प्रकाशित होने से पहले अपनी राय किसी चैट में न दिखाएँ।
opinion-take-back-sealed = अगर यह पहुँचने तक एक्सचेंज ने आपकी राय किसी को नहीं दिखाई, तो आपकी राय हट जाती है। अगर वह इसे { $name } को दिखा चुका है, तो आपकी राय "वापस ली गई" के निशान के साथ दिखती रहेगी। आप दूसरी नहीं लिख सकते। फिर भी यह लिखी हुई मानी जाती है, इसलिए दूसरी राय आने पर खुल जाती है।
opinion-take-back-read = आपकी राय "वापस ली गई" के निशान के साथ दिखती रहेगी। आप दूसरी नहीं लिख सकते।
opinion-sealed-mine = एक्सचेंज आपकी राय बंद रखता है। वह इसे { $name } को अभी नहीं दिखाता।
opinion-gone = एक्सचेंज के पास अब आपकी राय नहीं है।
opinion-form-off = आप इसे अभी नहीं भेज सकते।
opinion-form-off-withdrawn = आपने अपनी राय वापस ले ली है, इसलिए आप इसे नहीं भेज सकते।
opinion-taken-back-sealed = एक्सचेंज के किसी को दिखाने से पहले आपने अपनी राय वापस ले ली।
opinion-revealed = इस सौदे की राय आपके और { $name } के लिए खुली है। एक्सचेंज इसे और लोगों को अभी नहीं दिखाता।
opinion-published-now = इस सौदे की राय प्रकाशित है। इसे हर कोई पढ़ सकता है।
opinion-publish-latest = अधिक से अधिक { $date } से हर कोई इसे पढ़ सकेगा।
opinion-publish-on = { $date } से हर कोई इसे पढ़ सकेगा।
opinion-resolution-can = तब तक आप अपनी राय बदल या वापस ले सकते हैं।
opinion-other-withdrew = एक्सचेंज के किसी को दिखाने से पहले उन्होंने अपनी राय वापस ले ली।
opinion-other-removed = किसी को दिखाए जाने से पहले एक्सचेंज के मालिक ने उनकी राय हटा दी।
opinion-other-wrote-none = { $name } ने कोई राय नहीं लिखी।
opinion-other-wrote-told = { $name } ने { $exchange } पर इस सौदे के बारे में लिखा है। Roym ने एक्सचेंज को बताया कि सौदा खत्म हो गया। आपका लिखने का समय { $date } को खत्म होगा।
opinion-other-wrote = { $name } ने { $exchange } पर इस सौदे के बारे में लिखा है। आपका लिखने का समय { $date } को खत्म होगा।
opinion-other-wrote-ended = { $name } ने { $exchange } पर इस सौदे के बारे में लिखा है। आपका लिखने का समय { $date } को खत्म हो गया।
opinion-window-soon = लिखने के लिए आपके पास 2 दिन से कम बचे हैं।
opinion-first-ended = आपका लिखने का समय खत्म हो गया, इसलिए अब आप राय नहीं लिख सकते।
opinion-first-ended-on = आपका लिखने का समय { $date } को खत्म हो गया।
opinion-first-maybe-ended = हो सकता है आपका लिखने का समय { $date } को खत्म हो गया हो। अगर { $name } ने लिखा है, तो समय ज़्यादा है। देखने के लिए "फिर जाँचें" दबाएँ।
opinion-first-until = आप कम से कम { $date } तक अपनी राय लिख सकते हैं।
opinion-not-checked = यह राय अभी जाँची नहीं गई
opinion-read-button = यह राय जाँचें
opinion-failed-check = यह राय हमारी जाँच में पास नहीं हुई: { $code }
opinion-removed = एक्सचेंज के मालिक ने { $date } को यह राय हटाई
opinion-revised = खुलने के बाद बदली गई
opinion-first-version = पहला संस्करण
opinion-answer-earlier = इस राय के पुराने संस्करण के लिए लिखा गया
opinion-before-end = काम पूरा होने से पहले लिखी गई
opinion-after-end =
    { $days ->
        [one] काम पूरा होने के { $days } दिन बाद लिखी गई
       *[other] काम पूरा होने के { $days } दिन बाद लिखी गई
    }
opinion-read-cannot-sign = यह नोड राय के बारे में पूछ नहीं सकता, क्योंकि इस उपकरण पर हस्ताक्षर करना अभी तैयार नहीं है।
record-read-busy = एक्सचेंज व्यस्त है। बाद में फिर कोशिश करें।
evidence-list-open = इस व्यक्ति के बारे में रिकॉर्ड और राय
evidence-list-totals = एक्सचेंज के अनुसार: { $records } रिकॉर्ड, { $withdrawn } वापस लिए गए, { $disputed } में चीज़ें न मिलने की बात
evidence-list-disputed-first = विवादित पहले
evidence-list-sort-loaded = यह केवल यहाँ लोड हुए रिकॉर्डों को क्रम में रखता है।
evidence-list-shown = यहाँ दिखाए गए: { $count }
evidence-list-twice = एक्सचेंज ने यह रिकॉर्ड दो बार भेजा
evidence-list-more = और रिकॉर्ड
evidence-list-opinion-by = { $name } की राय
opinion-list-heading = राय
opinion-list-totals = एक्सचेंज के अनुसार: { $opinions } राय: { $good } अच्छी, { $fair } ठीक-ठाक, { $bad } खराब, { $unrated } बिना रेटिंग। { $withdrawn } वापस ली गईं।
opinion-list-low-first = कम रेटिंग पहले
opinion-list-twice = एक्सचेंज ने यह राय दो बार भेजी
opinion-list-more = और राय

## Asking contacts about a person

contact-ask-warning = हर संपर्क देखता है कि आपने पूछा। सवाल उस व्यक्ति का नाम नहीं लेता, पर बदले हुए सॉफ़्टवेयर वाला कोई नाम का अनुमान लगा सकता है।
contact-ask-reading = आपके संपर्क पढ़े जा रहे हैं…
contact-ask-no-contacts = पूछने के लिए कोई संपर्क नहीं है। पहले कोई संपर्क जोड़ें।
contact-ask-send = पूछें
contact-ask-limit = एक व्यक्ति के बारे में आप ज़्यादा से ज़्यादा 20 संपर्कों से पूछ सकते हैं।
contact-ask-not-sent = भेजा नहीं गया। आप फिर से पूछ सकते हैं।
contact-ask-waiting = अभी कोई जवाब नहीं। इससे उस व्यक्ति के बारे में कुछ पता नहीं चलता।
contact-ask-no-answer = कोई जवाब नहीं। इससे उस व्यक्ति के बारे में कुछ पता नहीं चलता।
contact-ask-answered = जवाब मिला
contact-ask-count = { $asked } में से { $answered } संपर्कों ने जवाब दिया।
contact-answer-from = आपके संपर्क { $name } से
contact-answer-parts = { $of } में से { $arrived } भाग पहुँचे।
contact-answer-lost = { $name } ने जवाब दिया। बहाली के बाद जवाब दिखाया नहीं जा सकता। आप फिर से पूछ सकते हैं।
contact-answer-deal-made = सौदा { $date } को हुआ
contact-answer-opinion = { $name } की राय
contact-answer-written = { $date } को लिखी गई
contact-answer-heading =
    { $n }. { $kind }, { $who ->
        [contact] { $name } की ओर से
       *[other] दूसरे व्यक्ति की ओर से
    }
contact-refused-subject-is-owner = आप अपने बारे में नहीं पूछ सकते।
contact-refused-contact-is-subject = किसी व्यक्ति से उसी के बारे में नहीं पूछ सकते।
contact-refused-not-a-contact = यह व्यक्ति ऐसा संपर्क नहीं है जिसे संदेश भेजा जा सके।
contact-refused-already-asked = आप इस संपर्क से पहले ही पूछ चुके हैं। जवाब का इंतज़ार करें।
contact-refused-too-many-contacts = आप इस व्यक्ति के बारे में 20 संपर्कों से पहले ही पूछ चुके हैं।
contact-refused-too-many-questions = आपने पिछले एक दिन में इस संपर्क से 10 सवाल पूछे हैं। बाद में फिर कोशिश करें।
contact-refused-question-unknown = यह सवाल आपके नोड पर नहीं है।
contact-refused-question-expired = इस सवाल का जवाब देने का समय खत्म हो गया है।
contact-refused-question-closed = यह सवाल अब और जवाब नहीं लेता।
contact-refused-item-not-allowed = यह सौदा या राय इस सवाल के लिए नहीं भेजी जा सकती।
contact-refused-bad-count = कार्डों की संख्या पहले भेजे गए कार्डों से मेल नहीं खाती।
contact-refused-opinion-not-published = दूसरे लोग यह राय अभी नहीं पढ़ सकते।
contact-refused-opinion-withdrawn = आपने यह राय वापस ले ली है।
contact-refused-home-exchange-silent = एक्सचेंज अभी जवाब नहीं दे रहा।
contact-refused-answer-too-large = यह भेजने के लिए बहुत बड़ा है।

## Answering a contact

contact-notice-heading = आपके संपर्कों के सवाल
contact-question-about = { $asker } आपसे { $subject } के बारे में पूछते हैं।
contact-question-choose = चुनें कि क्या भेजना है
contact-question-progress = आपने { $of } में से { $sent } भेजे।
contact-question-deal-shows = सौदा दिखाता है कि आपने और इस व्यक्ति ने सौदा किया, किस तरह की चीज़ें दी गईं, और वह कैसा रहा। उसमें कोई कीमत और कोई विवरण नहीं होता।
contact-question-opinion-shows = राय में आपकी रेटिंग, आपके शब्द और सौदा दिखता है।
contact-question-keeps = { $asker } इसे रख सकते हैं और दूसरों को दिखा सकते हैं।
contact-question-choose-all = भेजें दबाने से पहले वह सब चुनें जो आप भेजना चाहते हैं। कार्डों की संख्या बाद में बढ़ नहीं सकती।
contact-question-deal = सौदा { $date } को हुआ
contact-question-at-exchange = आपकी राय { $name } पर है
contact-question-send-deal = सौदा भेजें
contact-question-send-opinion = अपनी राय भेजें
contact-question-sent-deal = सौदा भेज दिया गया।
contact-question-sent-opinion = आपकी राय भेज दी गई।
contact-question-unsent-deal = सौदा नहीं भेजा गया।
contact-question-unsent-opinion = आपकी राय नहीं भेजी गई।
contact-question-did-not-go = यह नहीं गया। आप फिर से कोशिश कर सकते हैं।
contact-question-send-again = फिर से भेजें
contact-question-send = भेजें
contact-question-nothing = कुछ न भेजें
contact-question-nothing-more = और कुछ न भेजें
contact-question-no-deals = दिखाने के लिए आपके पास कोई सौदा नहीं है।
contact-standing-about = { $name } के बारे में
contact-standing-no-match = इस सवाल वाले व्यक्ति के साथ आपका कोई सौदा नहीं है। कुछ भी वापस नहीं भेजा जाता।
contact-standing-about-the-asker = यह सवाल पूछने वाले के अपने बारे में है। कुछ नहीं भेजा जाता।
contact-standing-answered = आपने इस सवाल का जवाब दे दिया है।
contact-standing-declined = आपने और न भेजना चुना।
contact-standing-off = आपकी सुरक्षा सेटिंग कहती है कि ऐसे सवालों का जवाब न दें। कुछ नहीं भेजा जाता।
contact-standing-expired = इस सवाल का जवाब देने का समय खत्म हो गया है।
contact-standing-not-a-contact = भेजने वाला आपके संपर्कों में नहीं था। कुछ नहीं भेजा जाता।
contact-standing-too-many = इस संपर्क ने बहुत सारे सवाल पूछे। कुछ नहीं भेजा जाता।
view-about = { $name } के बारे में क्या पता है
view-shown-heading = वे क्या दिखाते हैं
view-shown-stated = भाग लेने वाले का अपना कथन
view-shown-on = { $date } को दिखाया गया
view-total-note = वादों का कुल जोड़ जारी करने वाले का कथन है और जाँचा नहीं गया है।
view-shown-chosen = भाग लेने वाले ने चुने
view-shown-deal-made = सौदा { $date } को बना
view-shown-commitment =
    { $n }. { $kind }, देने वाला: { $who ->
        [subject] यह व्यक्ति
       *[other] दूसरा व्यक्ति
    }
view-shown-others = इन सौदों में अलग-अलग लोग: { $count }
view-shown-nothing = उनका दिखाया हुआ यहाँ अब कुछ नहीं है।
view-contacts-heading = आपके संपर्क
view-published-heading = एक्सचेंजों पर प्रकाशित
view-published-at = { $name } पर प्रकाशित
view-lookup-note = यहाँ पढ़ा गया हर एक्सचेंज देख सकता है कि आपने इस व्यक्ति के बारे में खोजा। उनके मित्र एक्सचेंज देख सकते हैं कि किसी ने इस व्यक्ति के बारे में खोजा।
view-no-exchange = पढ़ने के लिए आपके पास कोई एक्सचेंज नहीं है।
view-publishers = यहाँ जाँचे हुए रिकॉर्ड या राय वाले अलग-अलग लोग: { $count }
view-closed-group = एक्सचेंज की सूची कहती है कि { $counted } में से { $inside } राय देने वाले ज़्यादातर आपस में ही लेन-देन करते हैं।
view-closed-group-failed = यह जाँचा नहीं जा सका कि राय देने वाले ज़्यादातर आपस में ही लेन-देन करते हैं या नहीं।
view-warn-nobody = यहाँ पढ़े गए रिकॉर्ड के पीछे कोई ऐसा नहीं है जिस पर आप भरोसा करते हैं। सावधान रहें।
view-warn-incomplete = यहाँ पढ़ी गई चीज़ों की पूरी जाँच नहीं हो सकी।
view-warn-many-in-day = यहाँ के 5 से ज़्यादा सौदे एक ही दिन में एक ही व्यक्ति के साथ बने।
view-opinions-heading = राय
view-already-shown = यह ऊपर पहले से दिखाया गया है।
view-friend-heading = इसके मित्र { $name } के ज़रिए
view-friend-asked-by = पूछने वाले: { $names }।
view-friend-no-group-check = इन रिकॉर्ड की बंद समूह के लिए जाँच नहीं हुई।
view-friend-no-answer = इसने जवाब नहीं दिया: { $reason }।
view-friend-not-all = इस मित्र के पास जो कुछ है, वह सब यहाँ नहीं पढ़ा गया।
view-friend-read-there = वहाँ पढ़ें
contact-answer-opinions-heading = राय
show-heading = मेरा रिकॉर्ड दिखाएँ
show-warning = वे देखेंगे कि आपने यह सौदा किसके साथ, किस दिन और किस श्रेणी में किया, और हर हिस्सा कैसे खत्म हुआ। उनका हब इसे 90 दिन तक दिखाता है, और वे इसकी प्रति रख सकते हैं। संदेश हटाने से यह वापस नहीं आता।
show-standing-choice = मेरे सभी सौदों की संख्याएँ
show-deal-choice = { $other } के साथ सौदा, { $date } को बना
show-more = पुराने सौदे
show-send = भेजें
show-not-sent = यह नहीं भेजा गया। फिर कोशिश करें।
show-refused-not-a-direct-chat = यह आप सिर्फ़ एक व्यक्ति के साथ वाली चैट में दिखा सकते हैं।
show-refused-deal-not-formed = इस सौदे पर अभी दोनों पक्षों ने हस्ताक्षर नहीं किए हैं।
show-refused-answer-too-large = यह सौदा एक कार्ड में दिखाने के लिए बहुत बड़ा है।
show-refused-outstanding-unknown = आपका नोड बकाया वादे नहीं गिन सका। बाद में फिर कोशिश करें।
show-refused-too-many-currencies = आपके वादे इतनी मुद्राओं में हैं कि एक कार्ड में नहीं आ सकते।
show-refused-nothing-to-show = आपका ऐसा कोई सौदा नहीं है जिस पर दोनों पक्षों ने हस्ताक्षर किए हों।
