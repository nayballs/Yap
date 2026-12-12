//! Running a call: which of Yap's tool sources a name belongs to, and the
//! call run there.

use serde_json::Value;

use super::Loop;
use crate::chat::tools::memory::{asked_to_remember, search_chats, MEMORY_TOOL_NAMES};
use crate::chat::tools::notes::execute;
use crate::chat::tools::{tool_error, tool_result, Extra};

/// **Where a tool call runs**: each of the sources a turn offers tools
/// from (`offer.rs`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Source {
    /// A connector's tool, or tool search's `find_tools` / `use_tool`
    /// (`tools/connectors.rs`): first, since its names (`<slug>__<tool>`)
    /// are never Yap's own.
    Connectors,
    /// `web_search`, `read_page` (`web.rs`'s per-turn `web::Turn`).
    Web,
    /// Pictures from the web looked at or shown (`chat/pictures.rs`).
    Pictures,
    /// Picture files on this PC without the web (`chat/pictures/local.rs`).
    Files,
    /// `share_files`: files shared into the conversation (`chat/shares.rs`).
    Share,
    /// `show_visual`, `save_page`: a visual in the answer itself, a page
    /// Yap keeps (`chat/made.rs`).
    Made,
    /// `look_at_screen` (`chat/see_screen.rs`).
    Screen,
    /// Computer use (`computer.rs`): `request_access`, `screenshot`, `zoom`…
    Computer,
    /// The browser beside the chat (`chat/pages.rs`: going, reading,
    /// looking, and — for the models that may — acting).
    Pages,
    /// `remember`, `forget` (memory.rs).
    Memory,
    /// `search_chats`.
    Chats,
    /// `search_notes`: Ask across meetings' search.
    NotesSearch,
    /// `read_project_file`, `search_project_files`: a big project's files
    /// (`chat/projects/knowledge.rs`).
    Project,
    /// `check_calendar` (`tools/calendar.rs`).
    Calendar,
    /// `open_app`, `list_apps` (`apps.rs`).
    Apps,
    /// `start_agent`, `agent_status`, `message_agent`, `stop_agent` (`tools/agents.rs`).
    Agents,
    /// `ask_user`, `suggest_next_step`, `mark_chapter`: the cards in the
    /// thread (`chat/cards.rs`).
    Cards,
    /// Every other name: the note and document tools (`tools/notes.rs`),
    /// which say so for a name they don't know.
    Notes,
}

impl Source {
    /// The source that runs `name` in a turn offering `extra` (`web`: the
    /// web is on; `claude_web`: a strong Claude's own web tools in Chat's
    /// request; `open_apps`: the app tools are offered). The first that
    /// takes it, in this order. Pure.
    pub(super) fn of(name: &str, web: bool, extra: &Extra<'_>, claude_web: bool, open_apps: bool) -> Source {
        if extra.connectors.is_some_and(|c| c.owns(name)) {
            Source::Connectors
        } else if web && crate::web::TOOL_NAMES.contains(&name) {
            Source::Web
        } else if web && !extra.without_pictures && extra.pictures.offers(name, claude_web || extra.own_search) {
            Source::Pictures
        } else if !web && crate::chat::pictures::file_offers(extra.files, name) {
            Source::Files
        } else if extra.share.offers(name) {
            Source::Share
        } else if extra.visuals && crate::chat::made::NAMES.contains(&name) {
            Source::Made
        } else if crate::chat::see_screen::offers(extra.screen, name) {
            Source::Screen
        } else if crate::computer::offers(extra.computer, name) {
            Source::Computer
        } else if web && crate::chat::pages::offers(extra.pictures, extra.act, name) {
            Source::Pages
        } else if extra.memory && MEMORY_TOOL_NAMES.contains(&name) {
            Source::Memory
        } else if extra.search_chats && name == "search_chats" {
            Source::Chats
        } else if name == "search_notes" {
            Source::NotesSearch
        } else if extra.project && crate::chat::projects::knowledge::NAMES.contains(&name) {
            Source::Project
        } else if extra.calendar.is_some() && name == crate::chat::tools::calendar::NAME {
            Source::Calendar
        } else if open_apps && crate::apps::TOOL_NAMES.contains(&name) {
            Source::Apps
        } else if extra.agents.is_some() && crate::chat::tools::agents::NAMES.contains(&name) {
            Source::Agents
        } else if extra.cards.offers(name) {
            Source::Cards
        } else {
            Source::Notes
        }
    }
}

impl Loop<'_> {
    /// Whether `name` is a member of the API's computer toolset in this
    /// turn (Claude on an Anthropic key: `computer.rs` `TOOLSET`).
    pub(super) fn toolset_member(&self, name: &str) -> bool {
        self.computer_toolset && crate::computer::MEMBERS.contains(&name) && crate::computer::takes_toolset(self.model)
    }

    /// **One call run** where its `source` says, with `args` as fixed
    /// (`args.rs`): its result, for the model. A picture or the screen
    /// looked at goes in `looks` while it fits in what the request has left
    /// (`room.rs`); what the page should see at once (a picture shown, a
    /// page brought up, the screen taken) goes to it as it happens.
    pub(super) async fn dispatch(&mut self, source: Source, name: &str, args: Value, looks: &mut Vec<crate::chat::pictures::Look>) -> Value {
        match source {
            Source::Connectors => {
                // (Named only while the turn offers connectors, `Source::of`.)
                let Some(turn) = self.extra.connectors else { return execute(name, &args) };
                let own = self.own;
                let ctx = crate::chat::tools::connectors::Ctx { question: self.question, own, outside: self.seen().any(), live: self.live };
                let ran = turn.execute(name, &args, ctx).await;
                // What a server returned is outside content from here on:
                // Yap's own actions lock, the page tools' typed words are
                // checked, and the connectors' writes ask (consent.rs).
                if ran.reached {
                    self.connector_seen = true;
                    if let Some(w) = self.web.as_deref_mut() {
                        w.mark_seen();
                    }
                }
                // Its pictures go with the next step while they fit, as a
                // page's shot does.
                let mut result = ran.result;
                let mut left_out = 0;
                for look in ran.looks {
                    if self.room.takes_picture(&self.messages, looks, &look) {
                        looks.push(look);
                    } else {
                        left_out += 1;
                    }
                }
                if left_out > 0 {
                    tracing::info!(provider = self.provider, left_out, "Chat: no room left in the model's context for a connector's picture");
                    result["note"] = Value::String(crate::chat::budget::NO_ROOM_TO_LOOK.to_string());
                }
                result
            }
            Source::Web | Source::Pictures | Source::Pages => {
                // Outside content the turn's web side doesn't record itself
                // (the page tools' addresses the model writes: pages::written).
                let outside = self.agent_seen || self.screen_seen || self.connector_seen;
                // (Named only with the web on, `Source::of`; without it a
                // name is the note tools', as any other.)
                let Some(turn) = self.web.as_deref_mut() else { return execute(name, &args) };
                match source {
                    Source::Web => turn.execute(name, &args).await,
                    Source::Pictures => {
                        // A picture from the web looked at or shown (chat/pictures.rs):
                        // a shown one goes to the page at once (the panel opens on it).
                        let run = crate::chat::pictures::execute(turn, name, &args, self.provider, self.base_url).await;
                        if let (Some(picture), Some(live)) = (run.shown, self.live) {
                            live.sink.send(crate::chat::stream::Event::Picture { picture });
                        }
                        // A picture looked at goes with every later step: only
                        // while it fits in what the request has left (budget.rs).
                        match run.look {
                            Some(look) if !self.room.takes_picture(&self.messages, looks, &look) => {
                                tracing::info!(provider = self.provider, "Chat: no room left in the model's context for the picture; not looked at");
                                crate::ai::eval::post_fix("look_no_room");
                                tool_error(crate::chat::budget::NO_ROOM_TO_LOOK.to_string(), Value::Null, "Didn't look at a picture: no room left in the model's context".to_string())
                            }
                            look => {
                                looks.extend(look);
                                run.result
                            }
                        }
                    }
                    _ => {
                        // The browser beside the chat (chat/pages.rs): a page
                        // opened, a shot in the steps, a card before an action
                        // that buys or pays — the page hears each at once; a
                        // shot goes with every later step while it fits.
                        // (Yap's web_search, or a strong Claude's own by the same name.)
                        let outside = outside || (crate::chat::pages::NAVIGATES.contains(&name) && crate::chat::pages::after_web_answer(self.extra.conversation));
                        let ctx = crate::chat::pages::Ctx {
                            gate: self.extra.pictures,
                            act: self.extra.act,
                            provider: self.provider,
                            base_url: self.base_url,
                            live: self.live,
                            outside,
                            search: Some(crate::chat::pages::WEB_SEARCH),
                            workspace: None,
                            conversation: self.extra.conversation,
                        };
                        let run = crate::chat::pages::execute(turn, name, &args, &ctx).await;
                        let mut result = run.result;
                        let mut left_out = 0;
                        for look in run.looks {
                            if self.room.takes_picture(&self.messages, looks, &look) {
                                looks.push(look);
                            } else {
                                left_out += 1;
                            }
                        }
                        if left_out > 0 {
                            tracing::info!(provider = self.provider, left_out, "Chat: no room left in the model's context for a page's shot");
                            crate::ai::eval::post_fix("look_no_room");
                            result["note"] = Value::String(crate::chat::budget::NO_ROOM_TO_LOOK.to_string());
                        }
                        result
                    }
                }
            }
            Source::Files => {
                // A picture file on this PC without the web (chat/pictures/
                // local.rs): shown, the page hears it at once; looked at, it
                // goes with the next step while it fits — outside content
                // from then on, as the screen's is.
                let Some(files) = self.extra.file_pictures else { return execute(name, &args) };
                let run = files.execute(name, &args, self.provider, self.base_url).await;
                if let (Some(picture), Some(live)) = (run.shown, self.live) {
                    live.sink.send(crate::chat::stream::Event::Picture { picture });
                }
                match run.look {
                    Some(look) if !self.room.takes_picture(&self.messages, looks, &look) => {
                        tracing::info!(provider = self.provider, "Chat: no room left in the model's context for the picture file; not looked at");
                        tool_error(crate::chat::budget::NO_ROOM_TO_LOOK.to_string(), Value::Null, "Didn't look at a picture: no room left in the model's context".to_string())
                    }
                    Some(look) => {
                        self.screen_seen = true;
                        looks.push(look);
                        run.result
                    }
                    None => run.result,
                }
            }
            Source::Share => {
                // Files shared into the conversation (chat/shares.rs): the
                // web turn's (a path, or one of its pictures), else the
                // picture files' (a path); the page hears each share at once.
                use crate::chat::shares::Offer;
                let run = match (self.extra.share, self.web.as_deref_mut(), self.extra.file_pictures) {
                    (Offer::Web, Some(turn), _) => {
                        let endpoints = turn.endpoints().clone();
                        crate::chat::shares::execute(&mut turn.pictures, Some(&endpoints), &args, Offer::Web).await
                    }
                    (Offer::Files, _, Some(files)) => files.share(&args).await,
                    _ => return execute(name, &args),
                };
                if let (Some(share), Some(live)) = (run.share, self.live) {
                    live.sink.send(crate::chat::stream::Event::Share { share });
                }
                run.result
            }
            Source::Made => {
                // A visual in the answer itself (chat/made.rs): kept with the
                // chat, the page hears it at once. Made after outside content,
                // a button in it fills the box rather than sending.
                let outside = self.seen().any();
                crate::chat::made::execute(name, self.extra.conversation, &args, outside)
            }
            Source::Screen => {
                // The screen as it is now (chat/see_screen.rs): its pictures
                // go with the next step while they fit, its text in the result.
                let run = crate::chat::see_screen::execute(&args, self.extra.screen, self.extra.screen_takes, self.provider, self.base_url).await;
                self.screen_seen |= run.seen;
                // Shown with the question, as it was taken.
                if !run.images.is_empty() {
                    if let Some(conv) = self.extra.conversation {
                        crate::chat::chats::add_question_images(conv, &run.images);
                    }
                    if let Some(live) = self.live {
                        live.sink.send(crate::chat::stream::Event::Screen { images: run.images.clone() });
                    }
                }
                let mut fits = true;
                for look in run.looks {
                    if self.room.takes_picture(&self.messages, looks, &look) {
                        looks.push(look);
                    } else {
                        fits = false;
                    }
                }
                if fits {
                    run.result
                } else {
                    tracing::info!(provider = self.provider, "Chat: no room left in the model's context for the screen");
                    tool_error(crate::chat::budget::NO_ROOM_TO_LOOK.to_string(), Value::Null, "Didn't look at your screen: no room left in the model's context".to_string())
                }
            }
            Source::Computer => {
                // Apps on the PC (computer.rs): a screenshot is outside content,
                // shown with the question as it was taken, its picture with the
                // next step while it fits.
                let ctx = crate::computer::Ctx { conversation: self.extra.conversation, live: self.live, provider: self.provider, base_url: self.base_url, unattended: self.live.is_some_and(|l| l.sink.unattended()), turn: &self.computer_turn };
                let run = crate::computer::execute(name, &args, &ctx).await;
                self.screen_seen |= run.seen;
                let live = self.live;
                crate::computer::show(&run, self.extra.conversation, &|e| {
                    if let Some(live) = live {
                        live.sink.send(e);
                    }
                });
                let mut fits = true;
                // The API's toolset: a member's picture goes in its own result.
                let own = self.toolset_member(name);
                for look in run.looks {
                    let pending: Vec<crate::chat::pictures::Look> = looks.iter().chain(self.toolset_looks.iter()).cloned().collect();
                    if !self.room.takes_picture(&self.messages, &pending, &look) {
                        fits = false;
                    } else if own {
                        self.toolset_looks.push(look);
                    } else {
                        looks.push(look);
                    }
                }
                if fits {
                    run.result
                } else {
                    self.toolset_looks.clear();
                    tracing::info!(provider = self.provider, "Chat: no room left in the model's context for a computer-use picture");
                    tool_error(crate::chat::budget::NO_ROOM_TO_LOOK.to_string(), Value::Null, "Didn't look: no room left in the model's context".to_string())
                }
            }
            Source::Memory => {
                if asked_to_remember(self.question) {
                    crate::memory::learn::tool(name, &args)
                } else {
                    tool_error(
                        format!("{name} only runs when the user's own message asks to remember or forget something. Don't call it again this turn."),
                        Value::Null,
                        "Didn't change Yap's memory: not asked to".to_string(),
                    )
                }
            }
            Source::Chats => search_chats(&args, self.extra.conversation).await,
            // Ask across meetings' search: passages, by meaning too.
            Source::NotesSearch => crate::chat::tools::notes::search_notes_tool(&args).await,
            // A big project's files: a part by its number, or a search —
            // each part numbered with the turn's sources (chat/projects/
            // sources.rs): after the web's, else after the calendar's and
            // the parts numbered so far (one numbering for the answer).
            Source::Project => {
                let Some(cites) = self.extra.project_cites else {
                    return crate::chat::projects::knowledge::execute(name, &args, self.extra.conversation, None).await;
                };
                let calendar = self.extra.calendar.map_or(0, |c| c.log.len());
                let mut web = self.web.as_deref_mut();
                let mut next = move || match web.as_deref_mut() {
                    Some(t) => t.reserve_number(),
                    None => calendar + cites.len() + 1,
                };
                let numbering = crate::chat::projects::knowledge::Numbering { cites, next: &mut next };
                crate::chat::projects::knowledge::execute(name, &args, self.extra.conversation, Some(numbering)).await
            }
            Source::Calendar => {
                // (Named only while the calendar's offered, `Source::of`.)
                let Some(cal) = self.extra.calendar else { return execute(name, &args) };
                // Its meetings numbered with the turn's web sources (one
                // numbering for the answer's citations), and the project's
                // parts without the web.
                let mut counter = cal.log.len() + self.extra.project_cites.map_or(0, crate::chat::projects::sources::Cites::len);
                let mut next = || match self.web.as_deref_mut() {
                    Some(t) => t.reserve_number(),
                    None => {
                        counter += 1;
                        counter
                    }
                };
                crate::chat::tools::calendar::run(&args, cal.log, cal.zone, cal.now, &mut next)
            }
            Source::Apps => {
                // Off the async runtime: the index, the launch.
                let (name, question, previous) = (name.to_string(), self.question.to_string(), self.previous.clone());
                tauri::async_runtime::spawn_blocking(move || crate::apps::execute_tool(&name, &args, &question, previous.as_deref()))
                    .await
                    .unwrap_or_else(|e| tool_result(false, Value::Null, format!("The app tool failed: {e}")))
            }
            Source::Agents => {
                // (Named only while agents are offered, `Source::of`.)
                let Some(turn) = self.extra.agents else { return execute(name, &args) };
                let seen = self.seen();
                let web_seen = seen.any();
                // What it was, for the ask-first card's one line of why.
                let outside = {
                    use crate::chat::tools::agents as a;
                    if self.agent_seen {
                        a::OUTSIDE_AGENT
                    } else if seen.connector {
                        a::OUTSIDE_CONNECTOR
                    } else if self.extra.web_question {
                        a::OUTSIDE_SELECTED
                    } else if seen.web {
                        a::OUTSIDE_WEB
                    } else if seen.screen {
                        a::OUTSIDE_SCREEN
                    } else {
                        ""
                    }
                };
                let ctx = crate::chat::tools::agents::Ctx {
                    question: self.question,
                    previous: self.previous.as_deref(),
                    conversation: self.extra.conversation,
                    turn,
                    web_seen,
                    outside,
                    live: self.live,
                    // What the request has left: an agent's words come in parts within it.
                    room: self.room.left(&self.messages, looks),
                };
                let ran = crate::chat::tools::agents::execute(name, &args, ctx).await;
                // An agent's own words: web content from here on (the safety rule).
                self.agent_seen |= ran.output_seen;
                // An agent started: its tab opens at once, as a page does.
                if let (Some(agent), Some(live)) = (ran.started, self.live) {
                    live.sink.send(crate::chat::stream::Event::Agent { agent });
                }
                ran.result
            }
            // A question waits for the person's answer on its card (asked
            // out loud: said and on the bar too); the box and a chapter go to
            // the page at once.
            // (Bypass permissions: one question a turn, `cards::ask::asked_already`.)
            Source::Cards if name == crate::chat::cards::ask::NAME && self.live.is_some_and(|l| l.sink.unattended()) && std::mem::replace(&mut self.asked_unattended, true) => {
                tracing::info!("Chat: a second question in a Bypass turn; left to the model");
                crate::chat::cards::ask::asked_already()
            }
            Source::Cards => crate::chat::cards::execute(name, &args, self.live, crate::chat::cards::by_voice(), crate::chat::cards::answers_in(self.extra.conversation)).await,
            // **A new document's outline, seen first** (chat/cards/outline.rs):
            // its card waits for Go or Edit before the document is made.
            Source::Notes if name == "create_document" && self.extra.cards.outline && self.extra.docs.is_some() => {
                let reviews = self.extra.docs.map_or(0, crate::chat::documents::Turn::reviewed);
                crate::chat::cards::outline::create(self.live, &args, crate::chat::cards::by_voice(), reviews, |a| execute(name, a)).await
            }
            Source::Notes => execute(name, &args),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_runs_where_the_turn_offers_it() {
        let none = Extra::default();
        // The web's tools only with the web on; else the note tools say they don't know it.
        assert_eq!(Source::of("web_search", true, &none, false, false), Source::Web);
        assert_eq!(Source::of("read_page", true, &none, false, false), Source::Web);
        assert_eq!(Source::of("web_search", false, &none, false, false), Source::Notes);
        // Memory and past chats only when offered.
        let memory = Extra { memory: true, search_chats: true, ..Default::default() };
        assert_eq!(Source::of("remember", false, &memory, false, false), Source::Memory);
        assert_eq!(Source::of("remember", false, &none, false, false), Source::Notes);
        assert_eq!(Source::of("search_chats", false, &memory, false, false), Source::Chats);
        assert_eq!(Source::of("search_chats", false, &none, false, false), Source::Notes);
        // The notes search, always; the note tools, everything else.
        assert_eq!(Source::of("search_notes", false, &none, false, false), Source::NotesSearch);
        assert_eq!(Source::of("edit_note", true, &memory, false, true), Source::Notes);
        assert_eq!(Source::of("create_document", true, &memory, false, true), Source::Notes);
        // A big project's tools while it's searched in parts.
        let project = Extra { project: true, ..Default::default() };
        assert_eq!(Source::of("read_project_file", false, &project, false, false), Source::Project);
        assert_eq!(Source::of("search_project_files", true, &project, false, false), Source::Project);
        assert_eq!(Source::of("read_project_file", false, &none, false, false), Source::Notes);
        // Apps while they're offered.
        assert_eq!(Source::of("open_app", false, &none, false, true), Source::Apps);
        assert_eq!(Source::of("open_app", false, &none, false, false), Source::Notes);
        // The cards in the thread while they're offered.
        let cards = Extra { cards: crate::chat::cards::Cards { ask: true, next_step: false, chapters: true, outline: false }, ..Default::default() };
        assert_eq!(Source::of("ask_user", false, &cards, false, false), Source::Cards);
        assert_eq!(Source::of("mark_chapter", true, &cards, false, false), Source::Cards);
        assert_eq!(Source::of("suggest_next_step", false, &cards, false, false), Source::Notes);
        assert_eq!(Source::of("ask_user", false, &none, false, false), Source::Notes);
        // Agents while they're offered.
        let agents = Extra { agents: Some(crate::chat::tools::AgentsTurn::default()), ..Default::default() };
        assert_eq!(Source::of("start_agent", false, &agents, false, false), Source::Agents);
        assert_eq!(Source::of("message_agent", true, &agents, false, true), Source::Agents);
        assert_eq!(Source::of("start_agent", false, &none, false, false), Source::Notes);
        // Pictures and pages with their gate and the web; the screen with its own gate.
        let look = Extra { pictures: crate::chat::pictures::Gate::Look, screen: crate::chat::pictures::Gate::Look, act: true, ..Default::default() };
        assert_eq!(Source::of(crate::chat::pictures::SHOW, true, &look, false, false), Source::Pictures);
        assert_eq!(Source::of(crate::chat::pictures::SHOW, false, &look, false, false), Source::Notes);
        assert_eq!(Source::of(crate::chat::see_screen::LOOK, false, &look, false, false), Source::Screen);
        assert_eq!(Source::of(crate::chat::see_screen::LOOK, false, &none, false, false), Source::Notes);
        // Picture files without the web: show (and look, for a model that reads images).
        let files = Extra { files: crate::chat::pictures::Gate::Look, ..Default::default() };
        assert_eq!(Source::of(crate::chat::pictures::SHOW, false, &files, false, false), Source::Files);
        assert_eq!(Source::of(crate::chat::pictures::LOOK, false, &files, false, false), Source::Files);
        assert_eq!(Source::of(crate::chat::pictures::FIND, false, &files, false, false), Source::Notes);
        assert_eq!(Source::of(crate::chat::pictures::LOOK, false, &Extra { files: crate::chat::pictures::Gate::Show, ..files }, false, false), Source::Notes);
        assert_eq!(Source::of(crate::chat::pictures::SHOW, true, &files, false, false), Source::Notes, "never with the web");
        // Files shared into the conversation (chat/shares.rs): while offered, with the web or without.
        use crate::chat::shares::{Offer, NAME as SHARE};
        assert_eq!(Source::of(SHARE, true, &Extra { share: Offer::Web, ..look }, false, false), Source::Share);
        assert_eq!(Source::of(SHARE, false, &Extra { share: Offer::Files, ..files }, false, false), Source::Share);
        assert_eq!(Source::of(SHARE, true, &look, false, false), Source::Notes);
        // The browser: every tool of it with the pages; acting only for a model that may.
        for name in crate::chat::pages::ALL {
            assert_eq!(Source::of(name, true, &look, false, false), Source::Pages, "{name}");
        }
        assert_eq!(Source::of(crate::chat::pages::act::CLICK, true, &Extra { act: false, ..look }, false, false), Source::Notes);
        assert_eq!(Source::of(crate::chat::pages::SCREENSHOT, true, &Extra { pictures: crate::chat::pictures::Gate::Show, ..look }, false, false), Source::Notes);
        // An older name: the tool it is now.
        assert_eq!(Source::of("open_page", true, &look, false, false), Source::Pages);
        assert_eq!(Source::of("click", true, &look, false, false), Source::Pages);
        assert_eq!(Source::of("click", true, &Extra { act: false, ..look }, false, false), Source::Notes);
        // `find_pictures` only where Yap's own page reads aren't offered.
        assert_eq!(Source::of(crate::chat::pictures::FIND, true, &look, false, false), Source::Notes);
        assert_eq!(Source::of(crate::chat::pictures::FIND, true, &look, true, false), Source::Pictures);
    }

    #[test]
    fn a_connectors_tool_runs_there_while_the_turn_offers_it() {
        use crate::chat::tools::connectors::{Offered, Surface, Turn, FIND, USE};
        let tool = |wire: &str, tokens: u64| Offered {
            wire: wire.into(),
            id: "c1".into(),
            connector: "Home lights".into(),
            tool: wire.split("__").nth(1).unwrap_or("").into(),
            title: None,
            description: "A tool.".into(),
            schema: serde_json::json!({ "type": "object" }),
            kind: crate::integrations::connectors::cache::Kind::Reads,
            setting: crate::integrations::connectors::store::Setting::Allow,
            hash: "h".into(),
            tokens,
        };
        let all = Turn::of(vec![tool("homelights__list_lights", 40)], 32_768, None, false, Surface::Chat, false, false, "custom").unwrap();
        let with = Extra { connectors: Some(&all), ..Default::default() };
        assert_eq!(Source::of("homelights__list_lights", true, &with, false, true), Source::Connectors);
        // Tool search's names only past the budget.
        assert_eq!(Source::of(FIND, false, &with, false, false), Source::Notes);
        let many = Turn::of((0..300).map(|i| tool(&format!("homelights__t{i}"), 40)).collect(), 32_768, None, false, Surface::Chat, false, false, "custom").unwrap();
        let searched = Extra { connectors: Some(&many), ..Default::default() };
        assert_eq!(Source::of(FIND, false, &searched, false, false), Source::Connectors);
        assert_eq!(Source::of(USE, false, &searched, false, false), Source::Connectors);
        // Not offered: the note tools say they don't know it; Yap's own names never go there.
        assert_eq!(Source::of("homelights__list_lights", true, &Extra::default(), false, true), Source::Notes);
        assert_eq!(Source::of("web_search", true, &with, false, false), Source::Web);
        assert_eq!(Source::of("search_notes", true, &with, false, false), Source::NotesSearch);
    }
}
