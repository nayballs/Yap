# Web search and opening apps

Chat's and the Voice Assistant's two ways of reaching outside Yap: looking things up on the web (Yap's own search and the cloud models' own) and opening apps installed on this PC. Their Settings page is in [frontend-settings.md](./frontend-settings.md) (Voice Assistant).

[Architecture index](./README.md) · [CLAUDE.md](../../CLAUDE.md)

- **`web.rs`** — **looking things up on the web** (2026-10-18; Settings →
  Voice Assistant → Web search, `web_search` off by default; design in
  yap-private `docs/web-search-research.md` §7). **Backends** (`search`):
  a cloud model's **own search** (`web/native.rs`, below) by default, else
  Yap's own (`own_search`): **Exa** (`POST https://api.exa.ai/search`, `x-api-key`, its guide's
  recommended `{query, type: "auto", contents: {highlights: true}}` +
  `numResults: 5`, + `userLocation`: the person's country, ISO "GB", from
  About you — `ai/about_you.rs`, `Settings.country`; 2026-10-21) or **Tavily** (`POST https://api.tavily.com/search`,
  Bearer, `{query, max_results: 5, include_images: true,
  include_image_descriptions: true}`, + `country`: Tavily's lower-case name,
  "united kingdom", when it lists the person's — `about_you::tavily_country`),
  the search cache keyed by the country too; keys in `web_search_keys` (service →
  key, like `pp_api_keys`, never logged); with no key — or when the service
  fails (its error kept as `note`, said in the chip: 401/403 wrong key, Exa
  402 / Tavily 432 out of free searches, 433, 429, offline), or when it
  found nothing ("Exa found nothing." as the note) — **Yap's free sources
  by kind of question** (below), whose catch-all is the **keyless
  lookup**: the game's own MediaWiki (`GAME_WIKIS`: bg3.wiki, warcraft.wiki.gg,
  minecraft.wiki, terraria.wiki.gg, stardewvalleywiki.com, zeldawiki.wiki,
  uesp.net, the RuneScape wikis…; any `*.wiki.gg` named in the question) —
  **never Fandom** (2026-11-01, the maintainer's call: `wiki::allows_automated`,
  the one rule for the text lookup, `api_for_host`, the host spotting and an
  article's pictures; Fandom's Terms of Use: "not use any robot, spider,
  scraper or other automated means to access the Services for any purpose
  without our express written permission", and it answers scripted fetches
  HTTP 402, checked 1 Nov 2026 — Elden Ring, Cyberpunk 2077, The Witcher,
  Fallout, Genshin Impact and Valheim left `GAME_WIKIS` and fall back as any
  game without a wiki does: Wikipedia, else the provider's search or the
  person's search key; no other wiki added in their place until its own
  terms are checked; a page the model reads from search results through
  `read_page` is unchanged) — else Wikipedia in the person's language (`wiki_language`:
  the speech language, else About you's — Windows' unless changed —, else English; English again when it
  finds nothing), through `api.php` (`generator=search` + `inprop=url`, then
  TextExtracts on Wikipedia, `action=parse` HTML elsewhere → `fragment_text`
  with dom_query, infoboxes/navboxes/footnotes out → `best_passages` by
  keyword); `wiki_terms` drops the game's names and question words ("Where
  do I find Gale in Baldur's Gate 3?" → "Gale"), `wiki_retry` tries fewer.
  A keyed game question gets the wiki's best article first too. Descriptive
  User-Agent (`USER_AGENT`, contact URL), one request at a time per host
  250 ms apart, ≤ 5 results, ~700 chars each, 10-minute cache (keyed by
  the question too: it picks the free source, the weather's place and the
  provider's summary — 18 Nov 2026, "Tarnwick" searched for a price was
  kept as "prices aren't covered" for "What is Tarnwick?"). Never a
  key-less scrape of a search engine's result pages (Google, Bing,
  DuckDuckGo, Brave, Mojeek, Startpage, nor any of them through SearXNG:
  their `robots.txt` and terms forbid it, checked 31 Oct 2026).
  **Free sources by kind of question** (`web/sources.rs`, 2026-11-01; design:
  yap-private `docs/web-search-without-keys-2026-10.md` §3.1 and §4): with no
  key, or when the service fails, `own_search` calls `sources::free_search`,
  which reads the kind of question (`sources/route.rs`, `route`, pure: a
  cheap rule on **the model's own query first** — its choice of what to
  search — and on the person's question only when the query says nothing,
  or for the game it names; in the person's languages where Yap has them —
  Wikipedia's language and English; the weather, prices, the news and
  "where is" also in French, German, Spanish, Italian, Portuguese and Dutch,
  as `command_screen.rs` has its rules; precedence: weather > a game Yap
  knows a wiki for > code > programming > papers > a place; a programming
  word that's also an ordinary one — "rust", "go", "python" — only beside a
  word that says so) and asks that kind's sources (`sources_for`), their
  results together as the usual numbered `Hit`s (≤ 5, each page once):
  **the weather** → Open-Meteo (`sources/weather.rs`: its own geocoder for
  the place `place_in` reads from the words — "weather in Glenbrackie
  today" → "Glenbrackie", weather and time words off both ends, never the
  middle: "Stoke on Trent" —, a place in the person's country first, else
  the biggest, a "Paris, Texas" hint; then the forecast, now and seven
  days, in the person's units: °F, mph and inches in the US, mph in the UK,
  °C, km/h and mm elsewhere, a question naming the other unit gets it;
  Open-Meteo's "mp/h" written "mph"; its source the place's page on
  open-meteo.com; "Weather data by Open-Meteo.com (CC BY 4.0)." in the
  result; no place named → the model asks which, no search, no button;
  **free for non-commercial use only**: apps "without subscriptions or ads"
  — a paid Yap tier would need Open-Meteo's commercial plan; < 10,000 calls
  a day, 600 a minute); **where a place is** → OpenStreetMap's Nominatim
  then Wikipedia (`sources/places.rs`: `place_terms` without "where is",
  "the address of"… from both ends, and the words never in a name —
  "location", "located", "address"… — from the middle too (Nominatim finds
  nothing for "Eden Project location Cornwall UK"; "on" stays: "Stoke on
  Trent"), nothing found → once more with the name alone (`place_head`:
  "Eden Project"); its usage policy: at most one request a second — Yap
  1.1 s —, a real User-Agent, results cached a day, no autocomplete, no
  bulk, "Map data © OpenStreetMap contributors (ODbL)." in each result,
  `NOMINATIM` the one address to switch at its request); **programming** →
  the Stack Exchange API (`sources/stack.rs`: Stack Overflow's questions by
  relevance with at least one answer, then their answers — the accepted
  one, else the best scored —, the question short and the answer longer,
  code kept as text; keyless 300 requests a day per IP, its `backoff`
  honoured, every answer gzipped) then GitHub's issues (`sources/github.rs`:
  an error, a panic, a crash, "E0499" → `search/issues … is:issue`, else
  `search/repositories` with the words that say what and a named language
  as `language:`, the longest two words alone when nothing matched; "an
  alternative to Notion" as "Notion alternative" by stars — AppFlowy, not
  an awesome-list or an archived project — and every other search by best
  match, as stars put unrelated popular projects above a specific one;
  unauthenticated 10 a minute, a 403/429's `x-ratelimit-reset` honoured;
  code search needs a login, so never), Wikipedia only when both found
  nothing; **code** (a library, a crate, a repository, an open-source
  alternative) → GitHub's repositories; **papers** → the arXiv API then
  Wikipedia (`sources/arxiv.rs`: its words as `all:` terms joined with AND,
  three by relevance, the Atom feed read with dom_query; one request every
  three seconds — Yap 3.1 s —, never implying arXiv's endorsement; its
  "Thank you to arXiv for use of its open access interoperability." in
  Settings); **a game, facts, anything else** → the keyless lookup above.
  **What none of them covers** — prices and shopping (`asks_about_prices`
  and the other languages' words), the news, reviews and rankings
  ("best … 2026"), timetables and opening hours, travel — tickets, fares,
  "trains from … to …" (`TRAVEL`, 1 Nov 2026: a tester's "train tickets from
  … to Perth" got a wiki's wrestling pages) —, local businesses ("near
  me"), recipes — is **never searched or guessed**: the result has no
  results and the model is told (`Handoff::line`) to say in one sentence
  that Yap can't search the whole web here, adding nothing from memory —
  no figures, nothing about whether or when it came out, no shops to try
  (`NOTHING_REMEMBERED`: the on-device 4B said a card out for two years
  "hasn't been released yet") — and not to search again; a covered kind that also asks one of those (a
  game item's cost: in-game gold, or the real price) still asks its source,
  with the same offer. **News** stays with the provider's search or a
  search key: the research names no concrete set of publishers' feeds whose
  terms clearly allow an app's use (only an undated archived BBC page), so
  none are read; Wikidata isn't added either (the keyless lookup stays as
  it was). **"Search beside the chat"** (1 Nov 2026; the person's own
  browser beside it, "Open in Brave": `SearchInBrowser.svelte`) — the search
  in the panel's page tab, on the person's engine — (`BrowserSearch {query, url,
  engine}`): offered when a search wasn't covered, or found nothing and the
  turn read nothing else from the web (`Turn::browser_search`; a small
  model's fixed pipeline, `Handoff::small_line`, the same) — kept with the
  answer (`chats::ChatMessage::browser_search`), a button under it that
  opens the search in the person's own browser (`open_external`) on
  Settings' engine (`web_search_browser`: DuckDuckGo by default — the
  research's recommendation —, Google, Bing, Brave Search, Ecosia,
  Startpage); Yap never reads that page. Chips: `Searched the web: "q"
  (Open-Meteo)`, `(Stack Overflow, GitHub)`, `(OpenStreetMap, Wikipedia)`,
  `Didn't search the web for "q": Yap's free sources don't cover prices`,
  `…: no place to look up`. **Polite** (`sources/polite.rs`): each host's
  pace (`Pacer`, pure: a gap, a budget a minute; a turn more than 8 s off
  skips the source for that search), a host that says wait (`Retry-After`,
  a 429 / 503, a rate limit's 403, Stack Exchange's `backoff`) left alone
  until then (≤ 1 h), answers cached per address for as long as the source
  allows (Open-Meteo's forecast 15 min, a place a day, the others an hour;
  ≤ 300 kept; `clear_caches` empties them for the evaluations), Yap's
  User-Agent, `Accept-Encoding: gzip` (unzipped here, ≤ 4 MB), every
  request through `Endpoints::route` (test runs: the stand-in web) and its
  own receipt (`Purpose::FreeSource`: privacy-receipts.md). **The six games
  dropped from Fandom** (Elden Ring, Cyberpunk 2077, The Witcher, Fallout,
  Genshin Impact, Valheim) got no wiki: none was found whose terms or API
  policy allow automated use (wiki.gg's terms — indie.io's, revised 1 Apr
  2026 — say "You may not use manual or automated means (e.g., crawling,
  scraping, spidering) to access the Services"; the Independent Fallout
  Wiki, fallout.wiki, publishes no API or bot policy). **`read_page`**: `check_url`
  (http(s), ports 80/443, no user:pass, not `localhost`/`.local`/… or a
  local IP — `is_public`: loopback, private, link-local, CGNAT, ULA,
  mapped/NAT64/6to4 carrying one, documentation, reserved), the host
  resolved and every address checked (`resolve_public`), the connection
  pinned to them (`resolve_to_addrs`, no proxy, no cookies), redirects
  followed by hand (≤ 5, each checked), 10 s, 3 MB, HTML/plain text only;
  `page_text` = dom_smoothie (readability.js port, `TextMode::Formatted`),
  `page_part` ≈ 3,000 tokens a read with `next_offset` (one guarded GET,
  `fetch` with a `Want`: its Accept, receipt purpose, byte cap and allowed
  types). **Pages keep their pictures** (2026-10-31, `chat/pictures.rs`
  shows them; chat-and-assistant.md): `page_images` (on the whole page,
  dom_query, a page read and cached with it as `Page.images`): each
  `<img>`'s address — its lazy one (`data-src`, `data-lazy-src`,
  `data-original`) when `src` is a `data:` placeholder, the widest `srcset`
  candidate (a `<picture>`'s `<source>` too; `best_srcset` parses as the
  HTML standard does, commas in an address kept) — made absolute (the
  page's `<base href>` too), its alt text (else `title`), its figure's
  caption (`<figcaption>`, MediaWiki's `.thumbcaption` / `.gallerytext`,
  WordPress's `.wp-caption-text`), the nearest heading above it (h1–h6 in
  document order), its size (the srcset's width, the height in proportion;
  else `width` / `height`); never page furniture (`is_junk`: not http(s),
  an SVG or icon file, a tracker's host, a word like icon, logo, avatar,
  sprite, emoji, badge, placeholder, pixel, spacer, ad, share or 1x1 in its
  path, class, id or alt text; a known side under 100 px, or under 120 ×
  120) nor the site's `nav`, `footer`, a header outside the article,
  `[role=navigation]`; public addresses only; each once; ≤ 60. `read_page`'s
  first part lists the best five as `"pictures"`. **Searches' pictures**:
  Tavily is asked `include_images` + `include_image_descriptions`
  (`tavily_images`: `[{url, description}]` or plain addresses, no page);
  Exa's answer is read for each result's own `image` (`exa_images`, the
  result's page and title; nothing more is asked); a wiki lookup's article
  read first gets one more polite request (never Fandom, as above;
  Wikipedia / Commons — Wikimedia's API policy allows it with a
  descriptive User-Agent —, `*.wiki.gg` and the independent `GAME_WIKIS`
  are asked) — `wiki_images_url`
  (`generator=images&prop=imageinfo&iiprop=url|size|mime&iiurlwidth=1600`):
  each file's full-size link and size, a 1,600-px rendering for an SVG or
  a file over 10 MB (`parse_wiki_images`; the article's own HTML gives the
  alt text, caption and heading, matched by the file's name in the
  thumbnail's address, those first in the article's order). `Found.images`
  (`FoundImage {image, page}`) → the turn's candidates, the result's
  `"pictures"`. **`fetch_picture`** (show / look): the same guards, `image/*`
  only (never SVG), ≤ 10 MB (`Content-Length` refused before a byte, a
  stream stopped past it), `Purpose::WebPicture` ("A picture from the web").
  **Pages beside the chat** (2026-11-01, `chat/pages.rs`): `browser_navigate`
  and the other `browser_*` tools take a page by the same rule as
  `read_page` (`Turn::allowed`, `check_url`), their state on the turn
  (`Turn::pages`, `TurnPages`); the page itself loads in its own WebView2
  (`chat/pages/view.rs`: its own profile, no Yap IPC, every navigation
  checked by `check_url`, loopback refused), from the stand-in in a test run
  (`pages::view::load_url`); its requests are the page's own (a browser's),
  not Yap's, so they aren't in the network receipts. Every link button opens
  in the browser Settings → General → Links chose (`shell/browsers.rs`).
  **A research turn** (`Turn::research`, 16 Nov 2026: chat-and-assistant.md,
  "Research"): the caps' reach (20 searches, up to 12 reads), Claude's own
  web tools the deeper ones and dropped once a cap or the time or tokens
  are spent, `read_page` beside a provider's own search too (the report
  cites only pages read), and every search and read past a cap refused
  with "write the report now".
  **`Turn`**: only
  links the person gave (their messages, `links_in`), a search this turn
  returned (`allowed`) or an earlier answer's sources (an earlier search
  found them; `with_earlier_sources`: "tell me more about the first one"); no count of searches or reads a turn
  (21 Nov 2026, the maintainer: "We should not cap anything"; before, 3 and 3,
  a call past them answered "you've searched 3 times"): each result fits
  what's left of the model's context, and the loop ends when that's full;
  only a research keeps its own budget —
  **how far a turn looks is its `Reach`** (2026-10-31): a strong model's
  turn that writes a document (`Turn::may_go_deep`, `go_deep`: from
  `turn/run.rs` when the question asks for one, or from the loop at its first
  document tool call) gets `Reach::deep` — 10 searches (`DEEP_SEARCHES`)
  and 3 to 10 page reads, as many `PAGE_TOKENS` parts as two-fifths of the
  model's request holds (`DEEP_READS`; a strong Claude's own web fetch at
  `FETCH_TOKENS` a page, `Reach::deep_paged`: Haiku's 80K holds 4, its
  fetch's `max_uses` then 4, `NativeSearch::deep_fetches`); its cap's
  refusal says "write the document from the pages you read: advice from
  your own knowledge is fine (marked as yours), but a requirement, level,
  number or location no page gave is written as not confirmed, never
  guessed" (2026-10-31, the evening: no longer "fill in the rest"); its
  provider's search sub-call goes deeper too (`NativeSearch::deep`, below).
  **A new document's outline first** (`Turn::outline_first`, 2026-10-31):
  until the turn's first step is done (`outline_settled`) Claude's own web
  tools stay out of the request (`server_tools` → empty) and the loop
  refuses `web_search` / `read_page` unless the step makes the outline too
  (`documents::OUTLINE_FIRST`, no chip; chat-and-assistant.md). Sources
  numbered as they come (`number`; one page however its address is written:
  `normal_url` drops "www.", the fragment, `utm_` parameters and a trailing
  slash, before a query too); **a page read** (`opened`: `read_page`, Claude's
  fetch) is marked `opened` and takes the page's own title (a search's
  result is often titled with the site or the game); **a page read that
  came with none** (Claude Code's `WebFetch` says none; a fetch with no
  title: `page::untitled`, its title its address or its site, "www." or not) can get its
  own afterwards (`title_read_pages`, 16 Nov 2026, Research's report:
  `page_title` reads its first 160 KB with a page read's guards and
  receipt, `title_in` takes its `og:title`, else the `<title>` in its head,
  never an SVG's; a page read here in the last minutes comes from the cache;
  all at once, within a time, one not back keeping its address); `sources_for(reply)` =
  the ones cited (`citations`: [1], [2, 3], [1][4]) or all — **a document's
  turn** (`cited_in`: what its document cites, by `[n]` or a link to the
  page) keeps all, the cited ones marked `cited`, for the Sources row's
  "+N more" (chat-and-assistant.md, "The Sources row"); results carry
  `DATA_NOT_INSTRUCTIONS`. Chips: `Searched the web: "q"` (+ " (bg3.wiki)"
  when keyless, + the service's error), `Read bg3.wiki/wiki/Gale`, `Didn't
  read evil.example/…: not a link from you or the search`. **Does a question
  need the web?** (`needs_web`, conservative): the person asks for it ("look
  up", "search the web", "google"), wants something current ("latest",
  "news", "price of", "coming out", "upcoming", "out yet", "who won", a year
  from last year on — "best indie games 2026"; 2026-10-21), asks about
  **prices** (`asks_about_prices`: price, cost, subscription, fees,
  cheapest, deals, discount, on sale, in stock, sold out, buy, buying,
  purchase, "how much is / does / for…" — not "how much is 15% of 80";
  a tester's "Can you check the Grok subscriptions please, for me?",
  2026-10-21; "…I am thinking of buying it", 2026-10-22), or names a known
  game; never a question about their own things (`about_own_stuff`: "my
  notes", "the meeting", "what did I note / write / say…", "we decided",
  "my list / budget", a note), a request to do something
  ("write…", "add…", "open…", "play…": a search would switch the actions off
  for the turn), nor a question about how the answer before it was made
  (`about_the_answer`: "did you look that up or guess?", "where did you get
  that?", "are you sure?"). `refers_back` spots a follow-up pointing at an
  earlier answer ("the top five in that list", "which of those…", "the
  second one"). **A model on this PC with tools** (`ai_model::runs_here`), a
  question that `needs_web`: its first step **must be a web search**
  (`tools::FirstStep::MustSearch`: `tool_choice: "required"` over all the
  tools — the next step offers the same ones, so a local model re-uses its
  cache, 2026-10-22; llama.cpp enforces "required" with a grammar, and
  ignores a named `{"type": "function", …}` choice: "Wrong type supplied
  for parameter 'tool_choice'" — and
  `tools::MUST_SEARCH_NOTE` in the question's context, saying to search what
  this message asks and leave out earlier messages' words unless it points
  back at them: "Grok subscriptions check account" carried "check" from the
  question before, 2026-10-21 — its own query, with
  the conversation in mind: "Arsenal Football Club match tonight 21 October
  2026 time"; then **`fresh_query`** takes out the words it carried over
  anyway: a word earlier messages had and this question doesn't — not a
  number, not a near-miss of the question's own, "Groc" → "Grok" — unless
  the question points back or shares under two words with the query; **but
  a word the person said before, misheard now, stays** (2026-10-23): the
  Voice Assistant heard a tester's town the second time as "kelp", the
  model searched "weather Kellbrook Fellshire today" — a fictional town and
  county here — and the guard cut it to "weather Fellshire today",
  county-wide storm news; now an earlier word stays when the person's **own** earlier message
  (not the model's answers or searches; its asking — "can you check" — left
  out, `search_query`) has it, that message shares a word with this one,
  and this question has a word the query left out that sounds like it or
  like its start (`fuzzy::sounds_like`: the same first sound, and a sound
  distance ≤ 0.4 or the heard word's three or more sounds beginning it —
  "kelp" / "Kellbrook" = "klp" / "klprk"; a filler like "okay" isn't the
  start of "account")); a server that refuses or answers in words anyway gets **Yap's
  search instead** (`search_query(question)`: the asking — "can you check /
  look up / web search", "please", "for me" — left out sentence by sentence,
  a sentence of nothing else dropped; handed over as the call the
  model would have made: chip, sources, safety rule, 3-search cap). Left to
  decide, Qwen3.5-4B answered a tester's "best RPG games coming out in 2026"
  from memory (2026-10-21). **The forced step's words are never the
  answer** (2026-10-23): llama.cpp's "required" grammar lets Qwen3.5 write
  before its call — and won't let it stop without one — so a tester's
  spoken "Can you tell me the weather today in Kellbrook?…" (a fictional
  town here) was answered aloud from its first sentence, "I can't provide
  weather information…", 0.77 s in, while the step wrote on for 1,961
  tokens and no search ran (replayed on the 4B: words before the call 15
  times in 150, one evaluation turn writing 4,864 tokens until its 30 s
  timeout). Now the step's text goes nowhere (`stream::ChipsOnly`: its
  call's chip only — not the page, not the voice), its words aren't kept
  with its call in the conversation, and it may write
  `tools::MUST_SEARCH_TOKENS` (128; a call is 23–41): cut there with words
  only, Yap searches for it (`web-weather-voice-must-search`, 150 runs: no
  text before a forced step ended; the one that wrote on was cut at 1.0 s,
  the answer's first words at 1.3 s). Cloud models decide for themselves. **Nothing
  in the notes** (`tools::EmptyNotes`, web search on, a question not about
  the person's own things): a `search_notes` that found nothing carries
  `NOTHING_IN_NOTES_HINT` ("search the web for it next (web_search) instead
  of saying there are no notes"), and for a model on this PC a step of
  nothing but empty notes searches is followed by Yap's search for it (once
  a turn) — Qwen3.5-4B searched a tester's notes twice for "Grok
  subscriptions" and stopped. **Prices where the person is** (2026-10-22,
  someone outside the US — About you's region, `about_you::LocalPrices`;
  a tester's "Can you lookup the Grok subscription price for me I am thinking
  of buying it" from a UK PC searched "Grok subscription price 2026": Exa,
  with `userLocation` GB, found x.ai's US page, a US price list and a guide
  in $, and the answer gave the US tiers and offered to "help finding the
  UK pricing"): **a price question's search names the country**
  (`local_query`: "Grok subscription price 2026" → "… UK", every search of
  the turn, the model's — its call rewritten in the conversation too,
  `local_query` post-fix — and Yap's own; not when the query already says
  where or in what money, "… US price", "… GBP"); **results with only
  another country's prices** (`Turn::local_note`, on the pages' text, for a
  money that can be told apart — not a dollar) lead to **one more search
  for theirs** (`local_retry_query`: "… UK £"; Yap runs it straight away
  for a model on this PC, `Turn::take_local_retry`, a cloud model's result
  says `local_prices`: "None of these results gives a UK price (in £).
  Search once more for the UK price, like "…", before you answer."), then
  "These results give UK prices (in £): answer with those…" or "No UK
  prices (in £) here either. Start your answer with one short line saying
  you couldn't find UK prices, then give the prices you found as they are,
  saying which country they're for. Don't offer to look further."; the
  tool models' web line says the same (`price_note`); and an answer's
  offer to look for local prices after a search goes
  (`about_you::strip_price_offer`, in `chat_turn`, post-fix `price_offer`).
  Never a price passed off as theirs: Yap never converts or relabels one
  (the About you block's rule), and an answer's "£8" that this turn's web
  text (`Turn::texts`: results and page parts) gave only as "$8" gets its
  page's sign back (`about_you::restore_price_signs`, post-fix
  `price_sign`; not 0, not an estimate said as one — "about £6", which the
  evals' `prices_keep_their_sign` lets pass too). **Temperatures in the
  person's scale** (2026-10-23, `Settings.units` from About you's region;
  a UK weather answer copied its pages' "35°F (1.5°C), feeling colder at
  30°F"): Yap *does* convert these — a temperature has one right answer in
  each scale, unlike a price — so the web text a model gets puts theirs
  first (`about_you::convert_temperatures`: "35°F" → "2°C (35°F)", a range
  "30–35°F" → "-1 to 2°C (30–35°F)", a page's "48°F (9°C)" → "9°C
  (48°F)"; °C → °F for the US; whole degrees; a decade, "the mid-40s °F",
  stays), in search results (titles, text, a provider's summary) and page
  reads, and the result says `temperatures`: "The user uses °C: Yap has put
  °C before these pages' °F figures, like "20°C (68°F)". Give every
  temperature in °C (the °F in brackets after it at most), converting any
  still in °F." (`about_you::temperature_note`). A question that names the
  other scale ("…in Fahrenheit?" from the UK) leaves the pages as they are
  (`about_you::temperature_units`). **Speeds and distances the same way**
  (2026-10-25, `ai/about_you/units.rs`; Ireland's wind answers had kept their
  pages' mph): **speeds** in mph for the UK and the US ("30 km/h" → "19 mph
  (30 km/h)", "5 m/s" → "11 mph (5 m/s)"), km/h for the rest of the metric
  world ("18 mph" → "29 km/h (18 mph)"; a page's m/s stays — Scandinavia's
  forecasts give m/s; knots always stay); **distances** in miles for the UK
  and the US ("38 km" → "24 miles (38 km)"), km elsewhere ("12 miles" → "19
  km (12 miles)"), km and miles only (metres, feet, yards stay). Ranges, a
  page's own conversion moved first, one already after theirs left; never a
  speed read as a distance ("km/h", "miles per hour"), an area ("km²"), fuel
  use ("miles per gallon"), a decimal comma ("1,5 km"), a road ("A9 miles")
  or a hyphenated "a 5-mile walk". Each kind has its line, under its own key
  in the result (`speeds`, `distances`: "The user uses mph for speeds: Yap
  has put mph before these pages' km/h figures, like "40 mph (64 km/h)"…"),
  and a question naming the other unit leaves that kind alone ("…in km/h?"
  from the UK, "how many miles…" from Ireland: `speed_units`,
  `distance_units`). `units::TheirUnits` puts the three together
  (`for_question`, `convert`, `notes`), as `web::Turn` (search results, page
  reads) and the small models' pipeline use them. **Models
  that can't call tools** (`turn::small_model_answer`): the fixed
  pipeline — `needs_web`, `search_query` (the ask stripped; a price
  question's aimed at the country, and searched once more for local prices,
  `local_prices_again`, their pages first or the "couldn't find" line in
  the prompt; temperatures, speeds and distances in their units first, and
  the same lines),
  `grounded_sources` (≤ 3 sources, ≤ 1,500 tokens) + `grounded_prompt`
  (answer only from them, cite, < 80 words) with the history fitted
  (`fit_history`, ≤ 2,000: the newest that fit, or the newest's start cut
  to fit and marked, `HISTORY_CUT` — 18 Nov 2026: a long answer alone left
  no history at all) for an 8k model; no search → `NOT_SEARCHED_LINE`
  (web on) or `no_search_line` (off). **Every model's answer** then goes
  through `chats::checked_answer` (chat-and-assistant.md):
  `strip_sources_note` (a "(Yap searched the web…)" note always; a
  "Sources:" list the model wrote — numbered or linked items, and only
  after a web search the looser kinds: a bullet ending in its number, a
  site and a quoted title, any bullets to the end — what follows the list
  stays; never a list the question asked for, `asks_for_sources`: "What
  sources could I use for my essay?", references, further reading — but
  "Include your sources" asks where the answer came from, which the
  Sources row shows, so the model's copy still goes),
  `claims_browsing`
  (sentence by sentence; not a denial, an offer — "I can do a quick web
  search" —, a question, or "I searched your notes") → `NOT_SEARCHED_NOTE` /
  `NOT_SEARCHED_THAT_NOTE`. **Times**: the web tools' line says to convert a
  page's time zone to the user's (`time_note(zone)`: "…convert it to the
  user's time (UK time)…"); the date, the user's time and its UTC offset are
  in the About you block, last in the prompt (`about_you::prompt_block`).
  Chips `Searched the web…` + `Answered from 1 web
  page`. **The AI's own search** (`web/native.rs`, 2026-10-18, the maintainer's
  call: "let the cloud models use their own search tools, and only give
  local models Yap's"; `web_search_native`, on by default): a cloud chat
  model (`Settings::for_chat(cfg, provider, model, base_url, key)` →
  `NativeSearch::for_chat`) keeps the ONE tool loop and calls Yap's own
  `web_search` — **and nothing else of Yap's web** since 1 Nov 2026: its
  search reads the pages, so `read_page` isn't offered beside it
  (`web::Turn::own_search`, `Extra::own_search`; "own tools only", the
  maintainer: a cloud model on its provider's tools, Exa and the free
  sources for the models on this PC), its lines say so
  (`OWN_WEB_TOOL_INSTRUCTIONS`: search again with exact words for a number
  or a location), a document's research asks for searches, not page reads
  (`documents::Reader::Search`), and its pictures come through
  `find_pictures`, as a Claude's; running it is a short **sub-call** to the same provider,
  on the chat's endpoint and key, with nothing but its search tool
  (`NativeSearch::body`, pure; aimed at the person's country —
  `in_region`: its prompt ends "The user is in the United Kingdom: prefer
  pages and prices for there (in GBP), and say which country any other
  price is for.", and OpenAI's and Anthropic's search
  tools get `user_location {type: "approximate", country, timezone}`, as
  their docs said on 2026-10-21): **Groq** chat completions +
  `tools: [{type: "browser_search"}]`, `tool_choice: "required"`,
  `reasoning_effort: "low"`, `max_completion_tokens` 1,024, on gpt-oss
  (another Groq model searches with `openai/gpt-oss-20b`); **Gemini**
  `…/v1beta/models/<model>:generateContent` beside the chat's `/openai`
  endpoint, `tools: [{google_search: {}}]`, `x-goog-api-key` (no forcing
  exists; Gemini 2+ text models); **Anthropic** `POST /v1/messages`
  (`anthropic-version: 2023-06-01`, `x-api-key`) with the basic
  `web_search_20250305` (`max_uses: 2`; no `tool_choice` — forced is a 400
  on Opus/Sonnet 5.5 —, no temperature/thinking); **OpenAI** the
  Responses API `POST /v1/responses`, `tools: [{type: "web_search"}]`,
  `tool_choice: "required"`, `include: ["web_search_call.action.sources"]`,
  `store: false`, `reasoning.effort: "low"` on gpt-5+/o3/o4 (gpt-4o,
  gpt-4.1 not nano); **OpenRouter** chat completions + `plugins: [{id:
  "web", max_results: 5}]` (any model). Docs as read 2026-10-18 (sources in
  the module doc). Parsers (pure, fixtures from each provider's documented
  shape; Groq's from the eval spike): Groq's `executed_tools` (`browser.search`
  results, `browser.open` pages as `L<n>:` lines; `【cursor†L4-L9】` →
  those lines are the passage), Gemini's `groundingChunks` + `groundingSupports`
  (segment text = passage; byte offsets), Anthropic's `web_search_result`s +
  text `citations[].cited_text` (`page_age` → date; an `error_code` in a
  200 = failure), OpenAI's/OpenRouter's `url_citation` annotations (the
  sentence before it, or OpenRouter's `content`; the markdown link at the
  span → the mark; `utm_*` ignored when matching pages) → ≤ 5 `Hit`s (read
  or cited first) + the provider's short answer as `summary` with its
  citations renumbered to Yap's `[n]` (`render_summary`; gpt-oss's 【…】
  out). The tool result is the usual numbered `results` + `summary`, under
  `DATA_NOT_INSTRUCTIONS`, so the safety rule, the 3-search cap, chips,
  pills, the Sources row and chats.json are unchanged. Chip `Searched the
  web with Groq: "q"` (Google / Anthropic / OpenAI / OpenRouter). **Fallback**
  (unsupported model, 4xx, 429 — never waited out —, unreachable, nothing
  found): Yap's own search (`own_search`), its reason first in the `note`
  (`http_error`: "Groq's search is limiting how much Yap can search right
  now.") → `Searched the web: "q" (Exa) · Groq's search is limiting…`; not
  cached. A failure that will repeat (400/401/402/403/404/422, or Gemini's
  429 "check your plan and billing" with no retry delay = grounding not on
  a free key's plan: Gemini 3+ needs billing) is remembered 30 min per
  provider + model + endpoint (`UNAVAILABLE`, cleared by `clear_caches`):
  Yap's own search answers straight away, same reason in the chip.
  **Pages opened by the provider's search, and a document's depth**
  (2026-10-31). Anthropic's sub-call carries its **web fetch** beside the
  search (`web_fetch_20250910`, `max_uses` 1, `max_content_tokens` 8,000;
  `native::fetches`: Claude 5, and Opus / Sonnet / Haiku from 4.5): its
  `web_fetch_tool_result` pages lead the results, their passage the page's
  best for the query (`best_passages`), a failed fetch no result; the chip
  says "· read 1 page". A model that turns the tool down (HTTP 400 naming
  `web_fetch`) is asked again without it and never offered it again
  (`NO_FETCH`). Not the dynamic-filtering `web_fetch_20260209`+ in the
  sub-call: it returns only what Claude's code prints of the page (Yap
  needs the text for its passages), and isn't eligible for zero data
  retention. A **document's sub-call** (`NativeSearch::deep`, a strong
  model writing one) says more (≤ 300 words, `system_prompt(today, true)`),
  searches more (Anthropic `max_uses` 3, fetch 3; OpenAI `reasoning.effort:
  "medium"`; OpenRouter `max_results` 8; Groq a longer reply) and may take
  60 s; its answers are cached apart. **Groq** (`browser.open`) and
  **OpenAI** (the Responses API's `open_page` actions) already open pages
  inside their own search. **Claude in Chat's own request**
  (`NativeSearch::in_chat`, 2026-10-31): a strong Claude on Anthropic with
  "The AI's own search" on doesn't use the sub-call at all — its Chat steps
  go to the Messages API (`ai/llm/anthropic.rs`) with Anthropic's web tools
  beside Yap's (`server_tools`: `web_search_20260209` / `web_fetch_20260209`
  with dynamic filtering on Opus, Sonnet, Fable and Mythos from 4.6 —
  `native::filters` —, the basic `web_search_20250305` / `web_fetch_20250910`
  on Haiku 5.5 and the 4.5s; `max_uses` 5 a step, 10 searches for a
  document's and as many fetches as its reach reads — `deep_fetches`, sized
  by `FETCH_TOKENS` a page; none at all in a new document's first step,
  which makes the outline: `Turn::outline_first`; the person's
  `user_location`; fetch citations on), and Yap's `web_search` /
  `read_page` aren't offered. What they did comes back with the reply
  (`yap_web`) and `Turn::took_server` makes it the turn's: a search or a
  page read counts (`looked`, the safety rule's `seen`), each a chip
  (`Searched the web with Anthropic: "q"`, `Read emberfall.example/…`, an
  `error_code` said plainly: `Couldn't read …: the page didn't open`), its
  pages numbered as sources (local addresses never), its answer's
  citations — a search result's `url`, a fetched page's `document_title` —
  the `[n]` pills. Its search's `<cite index="…">` markup, which Claude
  sometimes copies into a tool call's text, never reaches a note, a document
  or an answer (`anthropic::strip_cites`, over its text and every tool
  call's input: Claude Haiku 5.5 wrote it into a build's sections, 1 Nov
  2026), and its web lines say the search and fetch are Anthropic's, run on
  Anthropic's servers, not Yap's (it had told the maintainer they were
  Yap's). A page Anthropic's fetcher is turned away from (game wikis often
  are) shows as a chip that didn't go through. A model evaluation records them as the `web_search` /
  `read_page` calls they stand for. **Not for OpenAI or Gemini**: OpenAI's
  web search is the Responses API's (Chat runs on Chat Completions; moving
  Chat there is a new client, not a flag); Gemini combines Google Search
  with function calls only in its Interactions API (Preview, Gemini 3 and 4,
  read 31 Oct 2026; Chat runs on its OpenAI-compatible endpoint) — both keep
  the sub-call, deeper for a document. Groq and OpenRouter keep it too (gpt-oss
  ignored `browser_search` mixed with function tools, the 18 Oct spike).
  Yap's own search (Exa, Tavily, the keyless lookup) stays for the on-device
  and self-hosted models, a provider with no search of its own, "The AI's
  own search" off, and a provider search that fails. **Gemini's terms** (Gemini API Additional Terms, 2026-04-28): a
  grounded result may feed a follow-up answer when that answer shows its
  Links (≤ 5) — `Turn::sources_for` lists every Google link of a grounded
  turn (cited first, ≤ 5), unmodified (Google's
  `vertexaisearch.cloud.google.com/grounding-api-redirect/…`, the site from
  its title: `source_site`); the sub-call's text is never stored. Usage goes
  to `usage::record`; a model evaluation logs and paces the sub-call
  (`eval::Call`, ~4k tokens estimated). Custom/self-hosted/on-device models
  have none (Yap's own). Not for the Meetings view's Ask bar. Test mode never goes online: debug-only `YAP_EXA_URL`,
  `YAP_TAVILY_URL`, `YAP_WEB_STANDIN` (every other site as
  `<standin>/<host><path>`), else an error. `#[ignore]`d
  `real_keyless_lookup` (read-only, no key: Wikipedia + bg3.wiki).
- **`apps.rs`** — **opening apps when you ask** (2026-10-18; Settings →
  Voice Assistant → Opening apps): "open Teams" in Chat or to the Voice
  Assistant opens an app installed on this PC — only an entry of the
  index, never a command line, arguments, a file, a folder or a link.
  **Index** (`apps(refresh)`, in memory, rebuilt after `FRESH` = 5 min or
  on Refresh; read-only, no network): the Start menu's "All apps" =
  `shell:AppsFolder`'s children (`SHGetKnownFolderItem(FOLDERID_AppsFolder)`
  → `BHID_EnumItems`, on an STA thread of its own): display name, parsing
  name as the id (an AppUserModelID like `MSTeams_8wekyb3d8bbwe!MSTeams`,
  or a known-folder path `{6D809377-…}\7-Zip\7zFM.exe`), the item's ID
  list and, for a desktop app, **the Start menu shortcut behind it**
  (`System.AppUserModel.BestShortcut`, an ID list → a `.lnk`/`.url` path
  in one of the Start menu's Programs folders) plus its target and
  arguments (`System.Link.*`, read for the launcher label, never passed);
  ~240 entries → ~190 apps in ~300 ms on the test PC (204 of 205 desktop
  entries have a shortcut). Fallback: the Start menu `.lnk`s (ProgramData
  + AppData; a `.url` only with a game store's link) + App Paths. `tidy`:
  junk out (`junk` → `is_junk`: "Uninstall …"/`unins*.exe`, read-mes,
  help/`.chm`, docs, licences, `http(s)://` and `.url` links, "… on the
  Web", `.msi`, folders; a Store app keeps "Help" — Get Help; "Revo
  Uninstaller" stays; a **game store link** — `steam://`,
  `com.epicgames.launcher://`, `battlenet://`, `uplay://`, EA, GOG,
  Amazon (`LAUNCHER_LINKS`) — is an app whatever file holds it; a shortcut
  to a web page is junk), one entry per name. **Opening** (`open`): a
  packaged app (`id` has `!`) by
  `IApplicationActivationManager::ActivateApplication` (brings it forward,
  gives its pid); a desktop app by **its shortcut file** with
  `ShellExecuteExW`'s default verb, as a Start menu click (its arguments,
  working folder, run-as apply); only without one by the entry's ID list
  (`SEE_MASK_IDLIST`). ⚠ Opened by its ID list, World of Warcraft said
  "Opened" and showed nothing (2026-10-18): its launcher needs the
  shortcut's `--productcode=wow`, which nothing documents the ID list to
  carry (not confirmed by a launch; the shortcut file is the documented
  way). Then
  `bring_forward(pid, since)` (≤ 8 s: the started process's main window,
  or that of a process it started since the launch — `procs::family`, a
  launcher handing over; a Battle.net already running isn't one, and may
  stay behind the window in front). Logs the app's name and how it opened ("its
  Start menu shortcut" / "app activation" / "its app-list entry"), never a
  path. A launch Windows refuses → "Windows couldn't start X: …", never
  "Opening…". `launcher(target, args)`: "Steam" for `steam://`, "Battle.net"
  for `… Launcher.exe --productcode=…` → "Opening World of Warcraft (in
  Battle.net)." **Matching** (`find`, pure): `keys(name)` — the
  full name, without qualifiers ("(64-bit)", " - Insiders", versions),
  without the maker (`VENDORS`: "Teams"), initials ("VS Code", "WoW"), the
  last word (not a `GENERIC` one), each also with **numbers as digits**
  (`numerals`: one–twenty, II–X: "three" = "3" = "III") — vs the request
  (`FILLER` "the/app/please" out, apostrophes dropped, "my", a maker,
  `ALIASES`: calc, cmd, files, vscode, store…, numbers as digits), exact,
  a few of its words, or a near-miss (`fuzzy::spelling_distance` ≤ 0.2
  and `plain_spelling_distance` ≤ 0.3: "spottify" yes, "spotifire" no);
  nicknames first (`app_nicknames`); `CONFIDENT` 0.80, others within
  `MARGIN` 0.03 → `Several` (four Pythons, two Teams: ask, never guess);
  `apps_blocked` → `Blocked`; else **by sound** (`sound_of`:
  `fuzzy::sound_distance` ≤ 0.1 over ≥ 5 sounds, spelled ≤ 0.45 apart —
  "bolders gait" → Baldur's Gate 3) when exactly one app sounds so and no
  other scores ≥ 0.6 or sounds within 0.25; else `Nothing` + close names
  (sound-alikes first). **Fast path** (`plan_with` / `plan_for(text, cfg,
  conversation)`, before any model, in `turn::chat_turn` →
  `app_turn` and `assistant::answer`): `open_request(text)` (pure: the
  whole message is "[greeting/please/can you/try to/yes…] open|launch|
  start|play|run|fire up|boot up|load up… <app> [please/for me/now/
  again]", one sentence; `plain` = no joining words "and/about/for/to…";
  `play` — a phrase naming no app is the model's, "play the next song";
  **a website** — with the web on and a model that calls tools,
  `for_the_web`: a site people open by name, "open Google" (`WEBSITES`),
  that no app has exactly as its name, or words asking for the web, "…in
  the browser", "website", ".com" (`WEB_CUES`) — is the model's too, which
  opens it beside the chat with `browser_navigate` (`open_page` until 8 Nov), 1 Nov 2026: "open Google" had
  opened Google Chrome; "open Chrome", "open Spotify" still open the app)
  → one app → opened, "Opening Microsoft Teams." + chip `Opened Microsoft
  Teams` (no model call: works with no AI and the 1.5B local model);
  several → "I found 2 apps for “teams”: … Which one?"; switched off →
  "You've asked Yap not to open …"; a plain name not installed → "I
  couldn't find an app called …" (+ "Did you mean …?") unless a
  tool-capable model is there; "Let Yap open apps" off → it says so; "open
  my notes", "start the meeting" (`NOT_APPS`), "open the notes about Teams"
  → the model. **Yap's own questions, answered** (a per-conversation
  memory, `recall` / `remember` / `moved_on`, in memory only): its
  question's apps (`OFFER_FOR` 5 min, gone when a message goes to the
  model) and the app it last opened or suggested (`LAST_FOR` 30 min) —
  `follow_up` (pure): after "Did you mean X?" a "yes" (`is_affirmative`:
  yes/yeah/sure/please/do it/go ahead/open it/that one/"Yes, I do.") opens
  X; after "Which one?" "the second one" / "2" / "the last one" / "3.13" /
  "the classic one" / a name opens that one (a "yes" → "Which one: A or
  B?"); "no"/"never mind"/"neither" → "Okay, I won't open anything." (no
  chip); "open it (again)" → the last app (none: the model's). **Model
  tools** (`execute_tool(name, args, question, previous)`): `open_app`
  acts only when the person's own message asks to open something
  (`asked_to_open`: open/launch/start/run/play…) or is a plain yes to the
  answer just before, which asked a question naming that app
  (`consented`: "Would you like me to open Baldur's Gate 3?" → "Yes."; not
  "Are you struggling?"), so a note saying "open X" can't (chip `Didn't
  open "X": you didn't ask to open an app`). The refusal tells the model
  what's true, not only what's refused (2026-10-31): Yap can open apps
  whenever the person asks, so never say it can't, and just reply to their
  latest message — told only "nothing was opened", Qwen3.5-4B answered a
  "Hey" after an earlier open with "I can't open your games". The tool's
  description says an earlier request was already done. `list_apps` takes a query
  and gives ≤ 15 names (`LIST_MAX`; no query: the count, 15, "pass a
  query" — 840 → 135 est. tokens on the test PC). **A model without
  tools** gets `NO_TOOLS_NOTE` (+ `NO_TOOLS_OPEN`: say "open" and the
  name), and an answer that claims an open the person asked for
  (`claims_unasked`: "Opening …", "I'm trying to open …", "I've
  launched …") becomes `correct_claim`'s "I can't open apps myself. Say
  “open Baldur's Gate 3” and Yap will." (a long answer keeps its text).
  Spoken "Opening …" follows the usual meeting rule (the Voice Assistant
  is off during meetings; Chat's auto-speak stays quiet; TTS reads
  "Battle.net" as "Battle dot net"). Commands `apps_list {refresh}`,
  `apps_icons {ids}` (`IShellItemImageFactory`, 32 px →
  `app_icons::encode_png`, cached per run), `apps_icons_by_name {names}`
  (the same icons by the name an "Opened …" step says). **The logo on the
  answer** (24 Dec 2026): an answer whose steps say "Opened ChatGPT" (the
  fast path, `open_app`, computer use's `open_application`; never "Opened
  a search in tab" or a dev server: `openedApps`, chatSteps.js) shows that
  app's icon at 20 px before its words (ChatMessage.svelte `.appmarks`) and
  on its step (ChatSteps.svelte), asked once per name per run
  (`views/chat/appIcons.svelte.js`); no icon, nothing shown. Test mode: nothing launched
  (recorded, debug-only `e2e_opened_apps {clear}`), index =
  `YAP_E2E_APPS` (a JSON `[{id, name, target?, args?}]`, read each call),
  no icons (`apps_icons_by_name`: a plain stand-in square per app found,
  so a spec sees the logo placed); unit tests never read `config.json` or this PC's apps
  (`run_tool`, a thread-local stand-in index; `games()` = the test PC's WoW /
  Classic / Battle.net / Baldur's Gate 3 / Steam entries). `#[ignore]`d
  `this_pcs_apps` (read-only: names, junk, the games' shortcuts and
  launchers, sample matches, `list_apps`' size, icons),
  `opens_notepad_for_real` (opens Notepad the app's way, closes only that
  pid's window; skipped while a Notepad runs) and
  `opens_shortcuts_for_real` (in its own temp folder, never the Start
  menu: a `.url` to `ms-settings:about` — or `calculator:` while Settings
  is open — closes only the new window; a `.lnk` to cmd.exe whose
  arguments write a file into its working folder; a `.lnk` to Notepad with
  a file, skipped while a Notepad runs).
