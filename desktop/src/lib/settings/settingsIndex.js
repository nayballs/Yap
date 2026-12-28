// Settings search (2026-10-22 review #3; Claude's search box at the top of
// its nav, OpenWhispr's command search): a static index of every setting,
// because only the open page is mounted. Each entry names the page, the
// section heading, the label and line the row shows, extra words people
// search with, and `anchor`, the row's [data-setting] on that page (or a
// group's id without "settings-"); `fallback`, the row to land on when that
// one only shows with something switched on (Prompt Studio, with cleanup
// on). `scope` opens one of Language Models' tabs first. `toggle` = a plain
// on/off config field the result can switch in place. `preview` = found only
// while that preview is on (`visibleIndex`: the connectors preview's page).
//
// desktop/e2e/settings-search.spec.js opens every entry and checks its row is
// there, so the index can't drift from the pages (a preview's entries:
// connectors.spec.js, with it on).
import { NAV_GROUPS, PAGE_LABELS } from './nav.js';
import { FEATURE_NAME, AGENT_NOTICES_LABEL } from '../core/codeChats.js';

/** The "Claude replied" / "Agent done" card's words people search with (both its rows). */
const AGENT_NOTICES_WORDS = 'claude replied agent done finished reply replies notification notifications notice notices card cards popup pop-up toast alert bar yap code code chat agents turn off stop disable';

/** @typedef {{ page: string, section: string, label: string, desc?: string, keywords?: string, anchor: string, fallback?: string, scope?: string, toggle?: string, preview?: string }} Entry */

/** @type {Entry[]} */
export const SETTINGS_INDEX = [
  // ---- General ----
  { page: 'general', section: 'Language and region', label: 'Region', desc: 'Prices, units and spelling follow your country', keywords: 'country currency units language location locale time zone', anchor: 'region' },
  { page: 'general', section: 'About you', label: 'What should Yap call you?', desc: 'Your first name, for the AI', keywords: 'name about you profile', anchor: 'about-name' },
  { page: 'general', section: 'About you', label: 'Your birthday', desc: 'Chat wishes you a happy birthday on the day', keywords: 'birthday birth date greeting', anchor: 'about-birthday' },
  { page: 'general', section: 'About you', label: 'Anything the AI should know about you', desc: 'A line or two the AI keeps in mind', keywords: 'about me personal profile context custom instructions', anchor: 'about-me' },
  { page: 'general', section: 'Startup and updates', label: 'Start Yap when you sign in', desc: 'Yap waits in the tray, ready for your hotkey', keywords: 'login startup boot windows autostart launch', anchor: 'autostart' },
  { page: 'general', section: 'Startup and updates', label: 'Check for updates automatically', desc: 'Downloads new versions in the background', keywords: 'update upgrade version auto-update nightly', anchor: 'update-checks', toggle: 'updateChecksEnabled' },
  { page: 'general', section: 'Appearance', label: 'Theme', desc: 'Light or dark, or follow Windows', keywords: 'dark mode light mode night theme colours colors appearance system windows black', anchor: 'theme' },
  { page: 'general', section: 'Appearance', label: 'Reading font', desc: 'For chats, notes and meeting notes', keywords: 'font typeface serif sans dyslexic opendyslexic appearance', anchor: 'reading-font' },
  { page: 'general', section: 'Appearance', label: 'Text size', desc: 'For chats, notes and meeting notes', keywords: 'font size larger smaller zoom appearance', anchor: 'text-size' },
  { page: 'general', section: 'Appearance', label: 'Message actions', desc: 'Copy, Fork and the rest under Chat’s messages: on hover or always', keywords: 'chat message buttons actions copy fork rewind pin read aloud time row hover always show hidden appearance', anchor: 'message-actions' },
  { page: 'general', section: 'Appearance', label: 'Motion', desc: 'Reduce sliding, fading and pulsing', keywords: 'animation reduced motion accessibility appearance', anchor: 'motion' },
  { page: 'general', section: 'Links', label: 'Open links in', desc: "Windows' default browser, or one you pick", keywords: 'browser links brave chrome firefox edge opera default open web pages', anchor: 'open-links-in' },
  { page: 'general', section: 'Markdown files', label: 'Open Markdown files with Yap', desc: "Pick Yap for .md files on Windows' Default apps page", keywords: 'markdown md file association default app open with windows documents plans editor', anchor: 'open-markdown-with' },
  { page: 'general', section: 'Markdown files', label: 'Open a Markdown file…', desc: 'A .md or .markdown file in a Yap window, saved as you type', keywords: 'markdown md file open document editor preview source plan', anchor: 'open-markdown-file' },
  { page: 'general', section: 'Yap bar', label: 'Show the Yap bar', desc: 'A small pill above the taskbar', keywords: 'bar pill overlay taskbar flow bar', anchor: 'bar' },
  { page: 'general', section: 'Yap bar', label: 'Hide in fullscreen apps', desc: 'Games and presentations stay clear', keywords: 'bar games fullscreen presentation video', anchor: 'bar-fullscreen', toggle: 'barHideFullscreen' },
  { page: 'general', section: 'Yap bar', label: 'Quick note button', desc: 'A button on the bar for the quick note', keywords: 'bar quick note scratchpad button jot', anchor: 'bar-quick-note', toggle: 'barQuickNote' },
  { page: 'general', section: 'Yap bar', label: 'Colours', desc: "The Yap bar's look: match Yap, light or dark", keywords: 'bar theme dark light colors match app', anchor: 'bar-colours' },
  { page: 'general', section: 'Yap bar', label: 'Position', desc: 'Where the bar and the dictation overlay sit', keywords: 'bar overlay top bottom placement', anchor: 'bar-position' },
  { page: 'general', section: 'Notifications', label: 'Show tips', desc: "Short tips, like push-to-talk's double-tap", keywords: 'tips hints coaching notifications nudge', anchor: 'tips', toggle: 'showTips' },
  { page: 'general', section: 'Notifications', label: 'Suggestions', desc: 'Words and snippets to save, languages to add, folders by company', keywords: 'notifications suggestions words snippets languages nudge folders company', anchor: 'notify-suggestions', toggle: 'notifySuggestions' },
  { page: 'general', section: 'Notifications', label: 'Feature tips', desc: 'What Yap just did for you, the first time', keywords: 'notifications tips features self-correction list email', anchor: 'notify-feature-tips', toggle: 'notifyFeatureTips' },
  { page: 'general', section: 'Notifications', label: 'Milestones', desc: 'Your dictation milestones', keywords: 'notifications milestones achievements', anchor: 'notify-milestones', toggle: 'notifyMilestones' },
  { page: 'general', section: 'Notifications', label: 'News', desc: "What's new after Yap updates", keywords: "notifications news what's new updates release notes", anchor: 'notify-news', toggle: 'notifyNews' },
  { page: 'general', section: 'Notifications', label: AGENT_NOTICES_LABEL, desc: 'The "Claude replied" and "Agent done" cards on the Yap bar', keywords: AGENT_NOTICES_WORDS, anchor: 'notify-agents', toggle: 'notifyAgents' },

  // ---- Dictation ----
  { page: 'dictation', section: 'Start and stop', label: 'Hotkey', desc: 'Press it in any app to start and stop dictating', keywords: 'shortcut key keyboard f9 dictation start stop copilot key', anchor: 'hotkey' },
  { page: 'dictation', section: 'Start and stop', label: 'Recording mode', desc: 'Toggle, or hold the key while you talk', keywords: 'push-to-talk push to talk toggle hold hands-free double-tap', anchor: 'recording-mode' },
  { page: 'dictation', section: 'Start and stop', label: 'Triple-tap for meeting notes', desc: 'Three quick taps of the dictation key start meeting notes (push-to-talk)', keywords: 'triple tap triple-tap meeting notes push-to-talk notetaker', anchor: 'triple-tap-meeting', fallback: 'recording-mode' },
  { page: 'dictation', section: 'My languages', label: 'Languages you speak', desc: 'Every language you dictate in', keywords: 'language languages multilingual bilingual french spanish german english auto-detect detect my languages', anchor: 'my-languages' },
  { page: 'dictation', section: 'My languages', label: 'Your speech model', desc: 'Which model understands which of your languages', keywords: 'language languages model whisper parakeet multilingual covers supports recommended', anchor: 'language-models', fallback: 'my-languages' },
  { page: 'dictation', section: 'My languages', label: 'Main shortcut', desc: 'Auto, or one of your languages', keywords: 'language auto-detect hotkey main fixed', anchor: 'main-language', fallback: 'my-languages' },
  { page: 'dictation', section: 'My languages', label: 'Language shortcuts', desc: 'A key for a language, or to dictate in one and paste another', keywords: 'language shortcut shortcuts hotkey translate translation translating dual-language bilingual', anchor: 'language-shortcuts' },
  { page: 'dictation', section: 'My languages', label: 'Write in Latin letters (Hinglish)', desc: 'Hindi typed the way it is in chats', keywords: 'hindi hinglish latin roman romanised romanized devanagari script transliterate india', anchor: 'hinglish', fallback: 'my-languages', toggle: 'hinglish' },
  { page: 'dictation', section: 'My languages', label: "Tell me when I speak a language I didn't pick", desc: 'Yap offers to add it', keywords: 'language nudge detect different language suggestion', anchor: 'language-nudge', fallback: 'my-languages', toggle: 'languageNudge' },
  { page: 'dictation', section: 'Microphone and sound', label: 'Microphone', desc: "Yap uses the first one that's connected", keywords: 'mic microphones input device audio headset order rank ranked priority usb plugged unplugged switch', anchor: 'microphone' },
  { page: 'dictation', section: 'Microphone and sound', label: 'Mic quiz', desc: 'Find which microphone hears you best', keywords: 'mic quiz test best microphone quality noise level bluetooth headset compare which help', anchor: 'mic-quiz' },
  { page: 'dictation', section: 'Microphone and sound', label: 'Keep the microphone ready', desc: 'Dictation starts instantly and catches your first word', keywords: 'mic microphone always open on in use privacy indicator bluetooth headset call quality hfp instant start first word pre-roll', anchor: 'keep-mic-ready', toggle: 'keepMicReady' },
  { page: 'dictation', section: 'Microphone and sound', label: 'Silence other apps while you dictate', desc: 'Music, videos and games go quiet', keywords: 'mute quiet volume music sound', anchor: 'quiet-other-apps', toggle: 'quietOtherApps' },
  { page: 'dictation', section: 'Microphone and sound', label: 'Pause music and videos while you dictate', desc: "What's playing pauses, then plays again", keywords: 'media spotify youtube pause', anchor: 'pause-media', toggle: 'pauseMedia' },
  { page: 'dictation', section: 'Sounds', label: 'Sounds', desc: 'Short sounds for what Yap is doing, and their volume', keywords: 'sound sounds cue beep volume chime chimes audio feedback', anchor: 'chime', toggle: 'soundEnabled' },
  { page: 'dictation', section: 'Sounds', label: 'Sound pack', desc: 'Classic, Soft, Crisp or Minimal', keywords: 'sound pack packs theme chime classic soft crisp minimal preview hear', anchor: 'sound-pack' },
  { page: 'dictation', section: 'Sounds', label: 'Sounds play on', desc: "The speakers or headset for Yap's sounds", keywords: 'output device speakers headset audio chime', anchor: 'chime-output' },
  { page: 'dictation', section: 'Sounds', label: 'Dictation starts', desc: 'A sound when Yap starts hearing you', keywords: 'sound start chime begin recording', anchor: 'sound-start', toggle: 'soundStart' },
  { page: 'dictation', section: 'Sounds', label: 'Dictation stops', desc: 'A sound when you finish', keywords: 'sound stop chime end recording', anchor: 'sound-stop', toggle: 'soundStop' },
  { page: 'dictation', section: 'Sounds', label: 'Hands-free', desc: 'A sound when a double-tap keeps push-to-talk recording', keywords: 'sound hands-free locked lock double-tap push-to-talk', anchor: 'sound-locked', toggle: 'soundLocked' },
  { page: 'dictation', section: 'Sounds', label: 'Dictation cancelled', desc: 'A sound when you cancel a dictation', keywords: 'sound cancel cancelled discard', anchor: 'sound-cancelled', toggle: 'soundCancelled' },
  { page: 'dictation', section: 'Sounds', label: 'Something went wrong', desc: "A sound when a dictation couldn't be pasted or transcribed", keywords: 'sound error failed paste blocked couldn’t paste alert', anchor: 'sound-error', toggle: 'soundError' },
  { page: 'dictation', section: 'Sounds', label: 'Taking longer than usual', desc: 'A sound when a dictation is slower than usual', keywords: 'sound slow taking longer waiting', anchor: 'sound-slow', toggle: 'soundSlow' },
  { page: 'dictation', section: 'Sounds', label: 'Meeting notes start and stop', desc: 'A sound as Yap starts and stops recording a meeting', keywords: 'sound meeting notes recording start stop', anchor: 'sound-meeting', toggle: 'soundMeeting' },
  { page: 'dictation', section: 'Sounds', label: 'A notice on the Yap bar', desc: 'A sound when a card comes up above the bar', keywords: 'sound notice notification card bar ding alert', anchor: 'sound-notice', toggle: 'soundNotice' },
  { page: 'dictation', section: 'Sounds', label: 'Calls start and end', desc: 'A soft sound as a call in Chat starts and ends', keywords: 'sound call talk voice start end hang up chime', anchor: 'sound-call', toggle: 'soundCall' },
  { page: 'dictation', section: 'While you dictate', label: 'Live preview on the Yap bar', desc: 'Your words show as you speak', keywords: 'partials streaming live transcription preview', anchor: 'live-preview', toggle: 'streamingPartials' },
  { page: 'dictation', section: 'While you dictate', label: 'Offer what you said after AI cleanup', desc: 'Use what I said on the Yap bar for a few seconds', keywords: 'raw transcript revert undo cleanup as said original words restore', anchor: 'as-said-offer', toggle: 'asSaidOffer' },
  { page: 'dictation', section: 'While you dictate', label: 'Cancel and finish buttons', desc: '✕ to cancel and ✓ to paste on the bar', keywords: 'cancel finish buttons bar stop', anchor: 'dictation-buttons' },
  { page: 'dictation', section: 'Typing into apps', label: 'Match the text around the cursor', desc: "Spaces, capitals and full stops fit where you're typing", keywords: 'smart spacing capitals paste pasting cursor', anchor: 'smart-spacing', toggle: 'smartSpacing' },
  { page: 'dictation', section: 'Typing into apps', label: "Spell names the way they're written on screen", desc: 'Names and terms in the window come out spelled as shown', keywords: 'names spelling screen window context proper nouns jargon terms accuracy deep context', anchor: 'screen-names', toggle: 'screenNames' },
  { page: 'dictation', section: 'Typing into apps', label: 'Leave the full stop off chat messages', desc: 'In Slack, Teams or WhatsApp, a short message ends without one', keywords: 'period full stop chat slack teams whatsapp discord', anchor: 'chat-full-stop', toggle: 'chatNoFullStop' },
  { page: 'dictation', section: 'Typing into apps', label: 'Append trailing space', desc: 'A space after each dictation', keywords: 'space paste pasting', anchor: 'trailing-space', toggle: 'appendTrailingSpace' },
  { page: 'dictation', section: 'Typing into apps', label: 'Press Enter after pasting', desc: 'Sends the message for you', keywords: 'auto-submit auto submit enter send paste', anchor: 'auto-submit', toggle: 'autoSubmit' },
  { page: 'dictation', section: 'Typing into apps', label: 'Send several messages: say “new message”', desc: 'In a chat app, one dictation goes as several messages, each sent', keywords: 'stacked messages new message next message split send chat slack whatsapp teams discord several', anchor: 'stacked-messages', toggle: 'stackedMessages' },
  { page: 'dictation', section: 'Typing into apps', label: 'Turn “at Sam” into a mention', desc: 'In Slack, Discord and Teams, a name on screen becomes an @mention', keywords: 'mention mentions at sign tag person slack discord teams notify', anchor: 'chat-mentions', toggle: 'chatMentions' },
  { page: 'dictation', section: 'Typing into apps', label: 'Tag files in AI chat boxes', desc: 'Say a file’s name in Cursor, Windsurf or VS Code’s chat and Yap tags it', keywords: 'file tag at mention cursor windsurf vs code copilot chat claude code codex ide editor code names variables symbols', anchor: 'file-tags', toggle: 'fileTags' },
  { page: 'dictation', section: 'Typing into apps', label: 'Say “press enter” to send', desc: 'Yap leaves the words out and presses the key after pasting', keywords: 'press enter voice command send return', anchor: 'voice-enter', toggle: 'voiceEnter' },
  { page: 'dictation', section: 'Typing into apps', label: 'Say “snip” to take a screenshot', desc: 'A dictation of just “snip” starts Snip to Chat', keywords: 'snip screenshot screen capture voice command picture image', anchor: 'snip-voice', toggle: 'snipVoice' },
  { page: 'dictation', section: 'Typing into apps', label: 'Then listen for my question', desc: 'After you say “snip”, ask about the screenshot out loud', keywords: 'snip screenshot question voice assistant listen ask', anchor: 'snip-listen', toggle: 'snipListen' },
  { page: 'dictation', section: 'Typing into apps', label: 'Send key', desc: 'Enter, Ctrl + Enter or Shift + Enter', keywords: 'auto-submit key enter ctrl shift', anchor: 'send-key' },
  { page: 'dictation', section: 'Typing into apps', label: 'Safer pasting into terminals', desc: 'One line, and Enter only when you say “press enter”', keywords: 'terminal powershell command line claude code codex paste pasting', anchor: 'terminal-mode', toggle: 'terminalMode' },
  { page: 'dictation', section: 'Typing into apps', label: 'Restore clipboard after paste', desc: "Puts back what you'd copied. Dictations never show up in Win+V history", keywords: 'clipboard copy paste win+v history', anchor: 'restore-clipboard', toggle: 'restoreClipboard' },
  { page: 'dictation', section: 'Typing into apps', label: 'Dictionary', desc: 'Words Yap should spell your way, and snippets', keywords: 'corrections snippets words spelling vocabulary jargon', anchor: 'dictionary' },

  // ---- Shortcuts ----
  { page: 'shortcuts', section: 'Global shortcuts', label: 'Dictate', desc: 'Start and stop dictating where you are typing', keywords: 'shortcut shortcuts hotkey keyboard dictation key mouse button side button add another second more', anchor: 'shortcut-dictation' },
  { page: 'shortcuts', section: 'Global shortcuts', label: 'Rewrite selected text', desc: 'Select text, press it and say how to change it', keywords: 'shortcut shortcuts hotkey edit rewrite commands', anchor: 'shortcut-rewrite' },
  { page: 'shortcuts', section: 'Global shortcuts', label: 'Language shortcuts', desc: 'A key for a language of yours, or to translate as you dictate', keywords: 'language languages shortcut shortcuts hotkey translate translation bilingual', anchor: 'shortcut-languages' },
  { page: 'shortcuts', section: 'Global shortcuts', label: 'Transforms', desc: 'Polish, Shorter, Translate and your own, each on a key', keywords: 'transform transforms shortcut shortcuts hotkey polish translate', anchor: 'shortcut-transforms' },
  { page: 'shortcuts', section: 'Global shortcuts', label: 'Ask the Voice Assistant', desc: 'Ask out loud from any app', keywords: 'shortcut shortcuts hotkey assistant voice', anchor: 'shortcut-assistant' },
  { page: 'shortcuts', section: 'Global shortcuts', label: 'Ask about the selection', desc: 'Select text in any app and ask about it, without changing it', keywords: 'shortcut shortcuts hotkey ask question selection selected text explain meaning summarise summarize lens command mode', anchor: 'shortcut-ask' },
  { page: 'shortcuts', section: 'Global shortcuts', label: 'Read aloud', desc: 'Select text in any app and press it to hear it', keywords: 'shortcut shortcuts hotkey read aloud speak selection text to speech tts dyslexia reading', anchor: 'shortcut-read' },
  { page: 'shortcuts', section: 'Global shortcuts', label: 'Use what I said', desc: 'Swap what Yap pasted for your words before AI cleanup', keywords: 'shortcut shortcuts hotkey raw transcript revert undo cleanup as said', anchor: 'shortcut-as-said' },
  { page: 'shortcuts', section: 'Global shortcuts', label: 'Paste last dictation', desc: 'Paste your latest dictation again where you are typing', keywords: 'shortcut shortcuts hotkey paste last transcript again repeat previous dictation', anchor: 'shortcut-paste-last' },
  { page: 'shortcuts', section: 'Global shortcuts', label: 'Copy last dictation', desc: 'Copy your latest dictation, kept out of clipboard history', keywords: 'shortcut shortcuts hotkey copy last transcript clipboard previous dictation', anchor: 'shortcut-copy-last' },
  { page: 'shortcuts', section: 'Global shortcuts', label: 'Send', desc: 'A key or mouse button that presses Enter where you are typing', keywords: 'shortcut shortcuts hotkey send enter submit return mouse button message', anchor: 'shortcut-send' },
  { page: 'shortcuts', section: 'Global shortcuts', label: 'Quick note', desc: 'Jot or dictate a note from any app', keywords: 'shortcut shortcuts hotkey quick note notes scratchpad jot notepad capture', anchor: 'shortcut-quick-note' },
  { page: 'shortcuts', section: 'Global shortcuts', label: 'Meeting notes', desc: 'Take notes on a call, press again to stop', keywords: 'shortcut shortcuts hotkey meeting win alt m', anchor: 'shortcut-meeting' },
  { page: 'shortcuts', section: 'Global shortcuts', label: 'Snip to Chat', desc: 'Drag a box over any screen, into Chat', keywords: 'shortcut shortcuts hotkey snip snipping screenshot screen capture picture image win alt s', anchor: 'shortcut-snip' },
  { page: 'shortcuts', section: 'Global shortcuts', label: 'Record the screen', desc: 'Record a box, a window or a screen into Chat', keywords: 'shortcut shortcuts hotkey record recording video screen capture film clip win alt v', anchor: 'shortcut-record' },
  { page: 'privacy', section: 'Screen recordings', label: 'Keep recordings', desc: 'How long screen recordings are kept', keywords: 'recording recordings video videos keep delete auto delete days storage', anchor: 'recordings-keep' },
  { page: 'privacy', section: 'Screen recordings', label: 'Record what I say while recording', desc: 'Your voice is in the video, and your words go with it, each at its moment', keywords: 'recording voice narration microphone mic transcribe transcript talk speak audio sound hear', anchor: 'recordings-voice', toggle: 'recordingVoice' },
  { page: 'privacy', section: 'Screen recordings', label: 'Where recordings go', desc: 'The folder new recordings are saved in', keywords: 'recording recordings video folder location save path explorer open change', anchor: 'recordings-folder' },
  { page: 'shortcuts', section: 'Mouse', label: "Your mouse's side buttons", desc: 'Dictate with one and send with the other, set up in one step', keywords: 'mouse side buttons button back forward thumb xbutton set up setup dictate send enter push to talk hold', anchor: 'side-buttons' },
  { page: 'shortcuts', section: 'Global shortcuts', label: 'Copy every snip to the clipboard', desc: 'Paste a snip anywhere with Ctrl+V', keywords: 'snip screenshot clipboard copy paste ctrl+v snipping tool', anchor: 'snip-copy', toggle: 'snipCopy' },

  // ---- Meetings ----
  { page: 'meetings', section: 'Call detection', label: 'Detect calls and offer to take notes', desc: 'Nothing records until you click Record notes', keywords: 'call detection teams zoom meet calls notetaker', anchor: 'call-detection', toggle: 'meetingDetection' },
  { page: 'meetings', section: 'Call detection', label: 'Ask about calls in', desc: 'Which call apps Yap asks about', keywords: 'apps teams zoom google meet slack huddle discord webex whatsapp signal telegram goto whereby jitsi', anchor: 'call-apps' },
  { page: 'meetings', section: 'Call detection', label: 'How Yap asks', desc: 'A pop-up, or quietly in the notification centre', keywords: 'pop-up popup quietly notification prompt', anchor: 'call-prompt-style' },
  { page: 'meetings', section: 'Call detection', label: 'Start notes automatically after 10 seconds', desc: 'The prompt counts down, and you can cancel', keywords: 'auto start countdown automatic', anchor: 'auto-start', toggle: 'meetingAutoStart' },
  { page: 'meetings', section: 'While a meeting records', label: 'Maximum length', desc: 'Yap stops and writes your action plan', keywords: 'maximum recording length limit hours stop', anchor: 'max-length' },
  { page: 'meetings', section: 'While a meeting records', label: 'When a call ends', desc: 'Ask, or stop and summarise', keywords: 'call ends stop summarise summary', anchor: 'call-end' },
  { page: 'meetings', section: 'While a meeting records', label: 'End notes when the meeting goes quiet', desc: 'After 10 minutes with nobody speaking', keywords: 'quiet silence idle auto stop', anchor: 'end-when-quiet', toggle: 'meetingEndWhenQuiet' },
  { page: 'meetings', section: 'While a meeting records', label: 'Hide Yap from screen sharing', desc: 'The notepad and the bar stay out of every capture', keywords: 'screen share sharing capture screenshot recording obs privacy', anchor: 'hide-from-capture', toggle: 'meetingHideFromCapture' },
  { page: 'meetings', section: 'While a meeting records', label: 'Tell speakers apart in meetings', desc: 'Speaker 1, 2, 3… for each voice', keywords: 'speakers diarization voices who said', anchor: 'speakers' },
  { page: 'meetings', section: 'While a meeting records', label: "Suggest who's speaking", desc: 'Names for the voices, for you to confirm', keywords: 'speaker names who said attendees identify', anchor: 'speaker-names', toggle: 'meetingSpeakerNames' },
  { page: 'meetings', section: 'Meeting audio', label: 'Keep meeting audio', desc: 'To transcribe a meeting again and play its lines', keywords: 'audio recording recordings keep save play playback transcribe again retranscribe crash recover', anchor: 'meeting-audio', toggle: 'meetingKeepAudio' },
  { page: 'meetings', section: 'Meeting audio', label: 'Keep it for', desc: 'How many days meeting audio stays', keywords: 'audio retention days delete old recordings storage disk space', anchor: 'meeting-audio-days' },
  { page: 'meetings', section: 'Meeting audio', label: 'Improve the transcript after the meeting', desc: 'Transcribed again in the background when it helps', keywords: 'refine refined improve better transcript transcribe again accuracy model after meeting failed', anchor: 'meeting-refine' },
  { page: 'meetings', section: 'Meeting audio', label: 'Delete all meeting audio', desc: 'Every meeting’s audio goes from this PC', keywords: 'audio delete clear recordings storage disk space privacy', anchor: 'clear-meeting-audio' },
  { page: 'meetings', section: 'Notepad', label: 'Open the notepad when a meeting starts', desc: 'Your notes, the live transcript and the summary', keywords: 'notepad notes window', anchor: 'open-notepad', toggle: 'meetingOpenNotepad' },
  { page: 'meetings', section: 'Notepad', label: 'Split the screen when joining', desc: "Moves the call's window left of the notepad", keywords: 'split screen window layout', anchor: 'split-screen' },
  { page: 'meetings', section: 'Notepad', label: 'Show live transcript', desc: 'The words appear in the notepad as people talk', keywords: 'live transcript notepad', anchor: 'live-transcript', toggle: 'meetingLiveTranscript' },
  { page: 'meetings', section: 'Notepad', label: 'Meeting shortcut', desc: 'Take notes on a call, and press again to stop', keywords: 'shortcut hotkey win alt m meeting', anchor: 'meeting-shortcut' },
  { page: 'meetings', section: 'Calendar', label: 'Remind me before scheduled meetings', desc: 'A card with Join & take notes', keywords: 'calendar reminder notify notification before meeting', anchor: 'meeting-reminder' },
  { page: 'meetings', section: 'Calendar', label: 'Prepare a brief before meetings', desc: 'Last time with these people, open items and the agenda', keywords: 'brief briefing prepare prep before meeting last time open items action items agenda calendar', anchor: 'meeting-brief', toggle: 'meetingBrief' },
  { page: 'meetings', section: 'Calendar', label: 'Calendars', desc: 'Meeting names and attendees', keywords: 'calendar google outlook ical connect', anchor: 'calendars' },
  { page: 'meetings', section: 'Folders by company', label: 'Folders by company', desc: 'Meetings with people from a company go in its folder', keywords: 'folder folders company client clients domain email file filing rule rules meetings attendees organisation organization', anchor: 'company-folders' },

  // ---- Commands ----
  { page: 'commands', section: 'Say its name', label: 'Answer to its name in any dictation', desc: '"Hey Yap, …" and the AI does what you ask', keywords: 'commands wake word hey yap agent ai', anchor: 'wake-word' },
  { page: 'commands', section: 'Say its name', label: 'Agent name', desc: 'The name Commands answer to', keywords: 'name jarvis wake word agent', anchor: 'agent-name' },
  { page: 'commands', section: 'Rewrite selected text', label: 'Rewrite shortcut', desc: 'Select text, press it and say how to change it', keywords: 'edit rewrite shortcut hotkey selection last dictation transform formal shorter translate', anchor: 'rewrite-shortcut' },
  { page: 'commands', section: 'Rewrite selected text', label: 'Rewrite your last dictation when nothing is selected', desc: 'Within a minute, in the same field', keywords: 'rewrite last dictation nothing selected transform formal shorter translate undo edit previous', anchor: 'rewrite-last', toggle: 'rewriteLastDictation' },
  { page: 'commands', section: 'Replies to what\'s on screen', label: 'Let Commands read the window in front when you ask for a reply', desc: '“Reply saying Thursday works” drafts from the email or chat you\'re in', keywords: 'screen window context reply respond answer email chat draft instruct mode read what on screen', anchor: 'commands-screen', toggle: 'commandsScreen' },
  { page: 'commands', section: 'Replies to what\'s on screen', label: 'With cloud models too', desc: 'The window\'s text goes to a cloud model too', keywords: 'screen window cloud privacy commands reply upload', anchor: 'commands-screen-cloud', toggle: 'commandsScreenCloud' },
  { page: 'commands', section: 'Ask about selected text', label: 'Answer questions about the selected text', desc: 'Ask “what does this mean?” and Yap answers, leaving the text as it is', keywords: 'ask question answer selection selected text explain meaning summarise summarize lens command mode replace', anchor: 'ask-about-selection', toggle: 'askAboutSelection' },
  { page: 'commands', section: 'Ask about selected text', label: 'Ask about the selection', desc: 'Its own shortcut: it always answers and never changes the text', keywords: 'ask question selection selected text shortcut hotkey explain lens command mode', anchor: 'ask-shortcut' },
  { page: 'commands', section: 'Transforms', label: 'Transforms', desc: 'Rewrite the selected text in one press: Polish, Shorter, Translate…', keywords: 'transform transforms polish shorter translate translation grammar prompt rewrite one key shortcut hotkey language', anchor: 'transforms' },
  { page: 'commands', section: 'Transforms', label: 'Run on every dictation', desc: 'A transform after cleanup, everywhere or in one kind of app', keywords: 'transform every dictation always automatic auto polish after cleanup each', anchor: 'transform-every' },
  { page: 'commands', section: 'Transforms', label: 'Add a transform', desc: 'Your own one-key rewrite', keywords: 'transform custom new create rewrite shortcut', anchor: 'transform-add' },
  { page: 'commands', section: 'Writing samples', label: 'Writing samples', desc: 'A few things you wrote, so rewrites sound like you', keywords: 'writing samples examples my voice style sound like me tone personal emails messages few-shot', anchor: 'writing-samples' },
  { page: 'commands', section: 'Model and prompt', label: 'Commands model and prompt', desc: 'Language Models → Commands', keywords: 'model prompt language model ai', anchor: 'commands-model' },

  // ---- Voice Assistant ----
  { page: 'voice', section: 'Assistant shortcut', label: 'Assistant shortcut', desc: 'Ask out loud from any app', keywords: 'shortcut hotkey assistant voice ask', anchor: 'assistant-shortcut' },
  { page: 'voice', section: 'Assistant shortcut', label: 'Clean up what you say in Chat', desc: 'Fillers and false starts taken out of spoken questions, your words kept', keywords: 'clean up cleanup filler um uh false starts spoken questions voice dictated chat assistant ai cleanup tidy', anchor: 'chat-clean-speech', toggle: 'chatCleanSpeech' },
  { page: 'voice', section: 'Assistant shortcut', label: 'Call button in Chat', desc: 'Talk with Yap hands-free, and talk over it', keywords: 'call talk voice mode hands-free conversation', anchor: 'call-button', toggle: 'callButton' },
  { page: 'voice', section: 'Assistant shortcut', label: 'Show the answer on the Yap bar', desc: 'Your question and its answer above the bar', keywords: 'answer card bar', anchor: 'answer-card', toggle: 'assistantAnswerCard' },
  { page: 'voice', section: 'Assistant shortcut', label: 'Let Yap’s AI see your screen when you ask about it', desc: '“What\'s this error?” takes a screenshot of the window you were in', keywords: 'screen screenshot window see look vision error page chart assistant', anchor: 'assistant-screen', toggle: 'assistantScreen' },
  { page: 'voice', section: 'Assistant shortcut', label: 'With cloud models too', desc: 'The window in front goes to a cloud model too', keywords: 'screen screenshot window cloud privacy upload assistant', anchor: 'assistant-screen-cloud', toggle: 'assistantScreenCloud' },
  { page: 'voice', section: 'Assistant shortcut', label: 'Let Yap’s AI use apps on your PC', desc: 'Claude sees the apps you allow on a card in Chat', keywords: 'computer use apps control mouse keyboard desktop automate screenshot claude', anchor: 'computer-use', toggle: 'computerUse' },
  { page: 'voice', section: 'Read aloud', label: 'Read aloud shortcut', desc: 'Select text in any app and hear it, word by word on the Yap bar', keywords: 'read aloud shortcut hotkey selection speak text to speech tts dyslexia reading karaoke', anchor: 'read-shortcut' },
  { page: 'voice', section: 'Opening apps', label: 'Let Yap open apps when you ask', desc: '“Open Spotify”', keywords: 'open apps launch start programs', anchor: 'open-apps', toggle: 'openApps' },
  { page: 'voice', section: 'Opening apps', label: 'Nicknames', desc: 'Say a nickname, and Yap opens that app', keywords: 'open apps alias nickname', anchor: 'app-nicknames' },
  { page: 'voice', section: 'Web search', label: 'Look things up on the web', desc: 'Chat and the Voice Assistant search when a question needs it', keywords: 'web search internet google exa tavily wikipedia weather open-meteo openstreetmap stack overflow github arxiv free', anchor: 'web-search', toggle: 'webSearch' },
  { page: 'voice', section: 'Web search', label: 'Search engine', desc: 'What a search you open uses: beside the chat, in its address bar, or in your browser', keywords: 'browser search engine duckduckgo google bing brave ecosia startpage', anchor: 'web-search-browser' },
  { page: 'voice', section: 'Spoken replies in Chat', label: 'Speak replies', desc: 'Yap reads its answers aloud', keywords: 'read aloud tts text to speech voice replies spoken', anchor: 'speak-replies' },
  { page: 'voice', section: 'Spoken replies in Chat', label: 'How much to read aloud', desc: 'A sentence or two, up to a minute or two, or the whole answer', keywords: 'read aloud spoken replies length long short whole answer voice', anchor: 'spoken-length' },
  { page: 'voice', section: 'Spoken replies in Chat', label: 'When to speak', desc: 'When you asked by voice, or always', keywords: 'read aloud spoken replies', anchor: 'speak-when' },
  { page: 'voice', section: 'Spoken replies in Chat', label: 'Talk back hands-free', desc: 'A dictated question is sent and the answer read out', keywords: 'hands-free conversation talk back', anchor: 'talk-back', toggle: 'talkBackHandsFree' },
  { page: 'voice', section: 'Voice', label: 'Speaks with', desc: 'A voice on this PC, ElevenLabs, or OpenAI, Gemini or Groq on your key', keywords: 'elevenlabs openai gemini groq orpheus voice tts cloud voice', anchor: 'voice-provider' },
  { page: 'voice', section: 'Voice', label: 'Voice', desc: "Kokoro's natural voices, or Windows' own", keywords: 'kokoro windows voices bella voice picker preview', anchor: 'voice' },
  { page: 'voice', section: 'Voice', label: 'Speed', desc: 'How fast Yap speaks', keywords: 'voice speed rate', anchor: 'voice-speed' },
  { page: 'voice', section: 'Voice', label: 'Volume', desc: 'How loud Yap speaks', keywords: 'voice volume loudness', anchor: 'voice-volume' },
  { page: 'voice', section: 'Voice', label: 'Turn other apps down while Yap speaks', desc: 'Music and videos go quieter while Yap talks', keywords: 'duck ducking lower music volume other apps spotify quieter speak', anchor: 'duck-other-apps', toggle: 'duckOtherApps' },
  { page: 'voice', section: 'Model', label: 'Assistant model', desc: "The same as Chat's", keywords: 'model chat language model ai', anchor: 'assistant-model' },

  // Memory (MemorySection.svelte)
  { page: 'memory', section: 'What Yap learns from', label: 'Search and reference past chats', desc: 'Yap looks through earlier chats when you mention one', keywords: 'memory chats history recall remember conversations', anchor: 'memory-search-chats', toggle: 'memorySearchChats' },
  { page: 'memory', section: 'What Yap learns from', label: 'Learn from my chats', desc: 'Lasting facts about you, kept when a chat goes quiet', keywords: 'memory learn remember facts personal chats', anchor: 'memory-learn-chats', toggle: 'memoryLearnChats' },
  { page: 'memory', section: 'What Yap learns from', label: 'Learn from meetings', desc: "Attendees and projects, from meetings' action plans", keywords: 'memory learn meetings attendees colleagues', anchor: 'memory-learn-meetings', toggle: 'memoryLearnMeetings' },
  { page: 'memory', section: 'What Yap learns from', label: 'Include sensitive topics in memory', desc: 'Health, religion, politics and the like', keywords: 'memory sensitive private health religion politics privacy', anchor: 'memory-sensitive', toggle: 'memorySensitive' },
  { page: 'memory', section: 'You', label: 'Profile', desc: 'Who you are: where you live, your work', keywords: 'memory about me profile personal facts agent', anchor: 'memory-profile' },
  { page: 'memory', section: 'You', label: 'Preferences', desc: "How you want Yap's AI to answer you", keywords: 'memory preferences style answers tone custom instructions', anchor: 'memory-preferences' },
  { page: 'memory', section: 'People', label: 'People', desc: 'The people you mention, and who they are to you', keywords: 'memory people family friends colleagues names contacts', anchor: 'memory-people' },
  { page: 'memory', section: 'Projects', label: 'Projects', desc: "What you're working on", keywords: 'memory projects work', anchor: 'memory-projects' },
  { page: 'memory', section: 'Topics', label: 'Topics', desc: 'Games, hobbies and things you come back to', keywords: 'memory topics interests hobbies games', anchor: 'memory-topics' },
  { page: 'memory', section: 'Tell Yap what to change', label: 'Tell Yap what to change', desc: 'Changes in your words, checked before they are kept', keywords: 'memory edit forget correct remember update', anchor: 'memory-tell' },
  { page: 'memory', section: 'Import, export and clear', label: 'Import memory from other AI providers', desc: 'What ChatGPT, Claude or Gemini remembers', keywords: 'memory import chatgpt claude gemini bring in', anchor: 'memory-import' },
  { page: 'memory', section: 'Import, export and clear', label: 'Import a file', desc: "Claude's memory export, or Yap's own: read on this PC", keywords: 'memory import file zip folder markdown claude export backup restore move another pc', anchor: 'memory-import-file' },
  { page: 'memory', section: 'Import, export and clear', label: 'Export memory', desc: 'A .zip of Markdown, a file per section', keywords: 'memory export download backup markdown zip', anchor: 'memory-export' },
  { page: 'memory', section: 'Import, export and clear', label: 'Copy for Claude', desc: 'Your memory as text for Claude or ChatGPT', keywords: 'memory copy clipboard claude chatgpt text paste share import', anchor: 'memory-copy-claude' },
  { page: 'memory', section: 'Import, export and clear', label: 'Clear all memory', desc: 'Forget everything Yap remembers', keywords: 'memory clear delete forget erase reset wipe', anchor: 'memory-clear' },

  // Skills (SkillsPage.svelte, chat/skills.rs)
  { page: 'skills', section: 'Routines', label: 'Routines', desc: 'Skills that run by themselves: on a schedule, after a meeting or before one', keywords: 'routine routines schedule scheduled automatic automation recurring daily weekly every morning after meeting before meeting run by itself cron timer', anchor: 'routines' },
  { page: 'skills', section: 'Routines', label: 'New routine', desc: 'A Skill, when it runs and where its answer goes', keywords: 'routine new add create schedule automatic recurring', anchor: 'routines-add' },
  { page: 'skills', section: 'Routines', label: 'Recent runs', desc: "Each routine's runs: its chat, and why one failed or was skipped", keywords: 'routine runs history log failed skipped missed run now', anchor: 'routines-runs', fallback: 'routines' },
  { page: 'skills', section: 'Your Skills', label: 'Your Skills', desc: 'Saved instructions you run with /name', keywords: 'skills slash commands saved prompts instructions custom my own templates', anchor: 'skills-yours' },
  { page: 'skills', section: 'Your Skills', label: 'New Skill', desc: 'A name, a /command and what it should do', keywords: 'skills create new add slash command prompt template', anchor: 'skills-add' },
  { page: 'skills', section: "Yap's Skills", label: "Yap's Skills", desc: '/prep, /standup, /todos and more: open one, or save a copy', keywords: 'skills slash commands saved prompts instructions decisions follow-up email todos stand-up standup prep summary', anchor: 'skills-builtin' },
  { page: 'skills', section: 'More Skills', label: 'More Skills', desc: '/tickets, /risks, /coach and more, one switch away', keywords: 'skills more extra tickets prd product requirements risks coach weekly recap decision log open questions one-to-one project update', anchor: 'skills-more' },
  { page: 'skills', section: 'Chat styles', label: 'Chat styles', desc: "How Chat's answers are written: Concise, Formal or your own", keywords: 'style styles tone concise explanatory formal normal writing answers length shorter create edit custom chat', anchor: 'chat-styles' },
  { page: 'skills', section: 'More Skills', label: 'Show in the / menu', desc: "Each Skill's switch: in the / menu and one-tap prompts, or not", keywords: 'skills slash menu show hide switch turn on off add remove list', anchor: 'skills-more' },

  // Yap Code (YapCodePage.svelte, agents.rs). ("jobs" in its words: what it was called until 7 Nov 2026.)
  { page: 'yap-code', section: FEATURE_NAME, label: FEATURE_NAME, desc: 'Let Chat and the Voice Assistant send agents, your own Claude Code, to work in your workspaces', keywords: 'yap code agents claude code agent task background folder automate coding run jobs', anchor: 'yap-code-enabled', toggle: 'agentsEnabled' },
  { page: 'yap-code', section: FEATURE_NAME, label: 'Work directly in Code chats', desc: "What you type in a Code chat goes straight to Claude Code in its workspace, as in Claude Code's own app", keywords: 'code chat direct directly claude code session agent relay hand over brief report own words', anchor: 'yap-code-direct', toggle: 'agentsDirect' },
  { page: 'yap-code', section: FEATURE_NAME, label: 'The workspace chat coordinates', desc: "A Code chat's own Claude plans and starts threads for the work, and never edits code itself, as in the Claude app's Projects", keywords: 'coordinate coordinator threads project workspace chat read only edit code delegate side chats', anchor: 'yap-code-coordinate', toggle: 'agentsCoordinate' },
  { page: 'yap-code', section: FEATURE_NAME, label: "Compact long chats while you're away", desc: 'A long Code chat left alone is summarised in the background, so your next message starts on the short version', keywords: 'compact compaction context summarise summarize away idle background long chat tokens session', anchor: 'yap-code-compact-away', toggle: 'agentsCompactAway' },
  { page: 'yap-code', section: FEATURE_NAME, label: "Carry on when your plan's limit resets", desc: "A Code chat stopped by your Claude plan's limit is told to carry on once the limit resets", keywords: 'limit usage rate limit resets reset carry on continue resume away plan session weekly', anchor: 'yap-code-carry-on', toggle: 'agentsCarryOn' },
  { page: 'yap-code', section: FEATURE_NAME, label: 'Keep Claude Code up to date', desc: 'Yap updates your Claude Code once a day, so new Claude models show up as soon as they are out', keywords: 'claude code update updates auto-update upgrade version newest latest models opus sonnet', anchor: 'yap-code-keep-updated', toggle: 'claudeCodeAutoUpdate' },
  { page: 'yap-code', section: FEATURE_NAME, label: "Yap's own harness for other models (preview)", desc: 'With Chat on your ChatGPT plan, a Code chat works directly through Yap’s own harness: it reads, searches and edits the workspace itself', keywords: 'harness chatgpt openai gpt astra model agent code chat preview own tools read files', anchor: 'yap-code-harness', toggle: 'agentsHarness' },
  { page: 'yap-code', section: FEATURE_NAME, label: 'Claude Code', desc: 'Found on this PC and signed in, or Sign in', keywords: 'claude code sign in login installed version status plan', anchor: 'yap-code-claude-code' },
  { page: 'yap-code', section: FEATURE_NAME, label: 'Clean up what you say in Code chats', desc: 'Fillers and false starts taken out of spoken questions and requests, your words kept', keywords: 'clean up cleanup filler um uh false starts spoken questions requests voice dictated code chats agents ai cleanup tidy', anchor: 'yap-code-clean-speech', toggle: 'agentsCleanSpeech' },
  { page: 'yap-code', section: 'Paying for agents', label: 'Pay with', desc: 'Your Claude plan, or an API key', keywords: 'agents pay billing plan subscription api key anthropic cost price', anchor: 'yap-code-pay' },
  { page: 'yap-code', section: 'Defaults', label: 'Model', desc: 'The Claude model an agent runs on', keywords: 'agents model opus sonnet haiku claude', anchor: 'yap-code-model' },
  { page: 'yap-code', section: 'Defaults', label: 'Effort', desc: 'How hard an agent thinks', keywords: 'agents effort thinking reasoning low medium high extra max', anchor: 'yap-code-effort' },
  { page: 'yap-code', section: 'Defaults', label: 'Most Chat may choose', desc: 'The biggest model and most effort Chat may pick for an agent', keywords: 'agents ceiling limit cap most biggest model effort size sizing cost opus sonnet haiku no limit', anchor: 'yap-code-ceiling' },
  { page: 'yap-code', section: 'Defaults', label: 'Mode', desc: 'The Mode a new chat starts in: Auto, Manual, Accept edits, Plan or Bypass permissions', keywords: 'agents mode permissions auto manual accept edits plan bypass default', anchor: 'yap-code-mode' },
  { page: 'yap-code', section: 'Files in Code chats', label: 'Open file links in', desc: "Yap's file view, VS Code, Cursor, another editor on this PC, or Windows' default app", keywords: 'file link links open editor code editor vs code vscode cursor zed sublime notepad++ notepad jetbrains intellij pycharm webstorm rider ide default app windows open with line path click right-click', anchor: 'yap-code-open-files' },
  { page: 'yap-code', section: 'Workspaces', label: 'Workspaces', desc: 'Where agents may work and Code chats are kept, and the most each may run in', keywords: 'agents workspaces folders projects directory code chats cap limit never above remove', anchor: 'yap-code-add-workspace' },
  { page: 'yap-code', section: 'Workspaces', label: 'Add workspace…', desc: 'Pick a folder on this PC agents may work in', keywords: 'agents add workspace folder project directory picker', anchor: 'yap-code-add-workspace' },
  { page: 'yap-code', section: 'Workspaces', label: 'Animate Code chats', desc: "A slow light along a Code chat's message box while its agent runs", keywords: 'code chat animation motion moving light border glow agent running', anchor: 'yap-code-animate', toggle: 'agentsAnimate' },
  { page: 'yap-code', section: 'Plugins', label: 'Plugins', desc: "Claude Code's installed plugins, switched on or off", keywords: 'plugins plugin claude code skills commands mcp servers marketplace enable disable manage', anchor: 'yap-code-plugins' },
  { page: 'yap-code', section: 'Asking and reports', label: 'Ask before sending an agent', desc: 'When it matters (a new workspace, or after the web), always, or never', keywords: 'agents ask confirm before start send card approve', anchor: 'yap-code-ask' },
  { page: 'yap-code', section: 'Asking and reports', label: 'Read agent reports aloud', desc: 'When you asked by voice, always, or never', keywords: 'agents report read aloud speak voice spoken', anchor: 'yap-code-speak' },
  { page: 'yap-code', section: 'Asking and reports', label: AGENT_NOTICES_LABEL, desc: 'The "Claude replied" and "Agent done" cards on the Yap bar', keywords: AGENT_NOTICES_WORDS, anchor: 'yap-code-notify', toggle: 'notifyAgents' },
  { page: 'yap-code', section: 'Asking and reports', label: 'Limits and taking a change back', desc: 'One agent a workspace, 3 at once; ask Claude, or rewind', keywords: 'agents limits at once concurrent undo rewind take back', anchor: 'yap-code-limits' },
  { page: 'yap-code', section: 'History', label: 'History', desc: 'Every agent: its status, folder, when and cost', keywords: 'agents history past list cost open', anchor: 'yap-code-history' },

  // ---- Speech-to-Text ----
  { page: 'models', section: 'Speech model', label: 'Speech model', desc: 'The model that turns your voice into text', keywords: 'speech to text transcription model parakeet whisper canary moonshine download', anchor: 'stt-model' },
  { page: 'models', section: 'Speakers in meetings', label: 'Speaker models', desc: 'For telling speakers apart in meetings', keywords: 'diarization speakers model', anchor: 'speakers' },
  { page: 'models', section: 'Language', label: 'Languages', desc: 'The languages you speak: Dictation → My languages', keywords: 'spoken language languages auto-detect multilingual', anchor: 'language' },
  { page: 'models', section: 'Language', label: 'Translate to English', desc: 'Output English whatever you speak', keywords: 'translation translate', anchor: 'translate' },
  { page: 'models', section: 'Performance', label: 'Speed', desc: 'Runs on the graphics card, or the processor when it is clearly faster on this PC', keywords: 'runs on gpu cpu processor graphics card directml vulkan performance speed fast benchmark measure', anchor: 'runs-on' },
  { page: 'models', section: 'Performance', label: 'Unload model when idle', desc: 'Free memory when not dictating', keywords: 'memory ram idle unload performance', anchor: 'unload' },

  // ---- Language Models ----
  { page: 'cleanup', scope: 'cleanup', section: 'Dictation cleanup', label: 'AI cleanup', desc: 'Remove filler words, fix grammar and punctuation', keywords: 'ai cleanup text cleanup grammar filler polish groq openai chatgpt plan claude plan subscription anthropic gemini api key model local on-device', anchor: 'cleanup-enable', toggle: 'postProcessEnabled' },
  // Your Claude plan in every scope (7 Nov 2026): the Claude tab's card, and
  // the fallback to the key (with cleanup on, on the plan, a key saved).
  { page: 'cleanup', scope: 'cleanup', section: 'Dictation cleanup', label: 'Clean up on your Claude plan', desc: 'Through Claude Code on this PC: your plan’s limits, slightly slower than an API key', keywords: 'claude plan subscription pro max claude code anthropic sign in cleanup dictation api key quickest slower', anchor: 'claude-plan', fallback: 'cleanup-enable' },
  { page: 'cleanup', scope: 'cleanup', section: 'Dictation cleanup', label: "If your plan can't answer, use my API key", desc: 'Signed out or at the limit: that cleanup goes to your Anthropic key', keywords: 'claude plan fallback api key anthropic limit signed out backup', anchor: 'claude-plan-fallback', fallback: 'cleanup-enable' },
  { page: 'cleanup', scope: 'cleanup', section: 'Dictation cleanup', label: 'Strength', desc: 'None, Light, Medium or High: how much cleanup changes', keywords: 'strength level how much light medium high none rephrase tighten concise shorter clearer filler punctuation words lists formatting', anchor: 'cleanup-strength' },
  { page: 'cleanup', scope: 'cleanup', section: 'Dictation cleanup', label: 'Smart routing', desc: 'A cleanup style per app, with cleanup on', keywords: 'profiles app rules routing per app', anchor: 'cleanup-enable' },
  { page: 'cleanup', scope: 'cleanup', section: 'Dictation cleanup', label: "Write in my region's spelling", desc: 'British, American or Canadian spelling', keywords: 'spelling british american english colour color', anchor: 'cleanup-spelling' },
  { page: 'cleanup', scope: 'cleanup', section: 'Dictation cleanup', label: 'Match the style to the app', desc: 'Emails formal, chats casual, AI prompts word for word, with cleanup on', keywords: 'styles tone tones formal casual very casual literal email chat slack whatsapp documents ai prompts terminal per app', anchor: 'cleanup-styles', fallback: 'cleanup-enable' },
  { page: 'cleanup', scope: 'cleanup', section: 'Dictation cleanup', label: 'Load the on-device model when Yap starts', desc: 'Off: it loads the first time you use it', keywords: 'on-device local model llamafile qwen load launch startup start memory ram vram gpu', anchor: 'local-load', fallback: 'cleanup-enable', toggle: 'localModelAtLaunch' },
  { page: 'cleanup', scope: 'cleanup', section: 'Dictation cleanup', label: 'Keep the engine up to date', desc: "The on-device models' engine (llama.cpp): Check now, Go back", keywords: 'on-device local model engine llama.cpp llamafile update updates build version check now go back previous cuda vulkan', anchor: 'local-engine', fallback: 'cleanup-enable' },
  { page: 'cleanup', scope: 'cleanup', section: 'Dictation cleanup', label: 'Read screenshots on this PC', desc: 'The on-device model answers about screenshots in Chat (a download)', keywords: 'on-device local model screenshot snip image images picture vision projector mmproj read qwen', anchor: 'local-vision', fallback: 'cleanup-enable' },
  { page: 'cleanup', scope: 'cleanup', section: 'Dictation cleanup', label: "Free its memory after it's unused for", desc: 'The on-device model stops when idle, and loads again when needed', keywords: 'on-device local model memory ram vram gpu idle unload free stop minutes', anchor: 'local-load', fallback: 'cleanup-enable' },
  { page: 'cleanup', scope: 'cleanup', section: 'Dictation cleanup', label: 'Prompt Studio', desc: 'View, customise and test the cleanup prompt, with cleanup on', keywords: 'prompt system prompt presets custom email notes slack code', anchor: 'prompt-studio', fallback: 'cleanup-enable' },
  { page: 'cleanup', scope: 'voiceAgent', section: 'Commands', label: 'Commands model', desc: 'The model that carries out Commands', keywords: 'commands agent model prompt chatgpt plan claude plan api key', anchor: 'scope-model' },
  { page: 'cleanup', scope: 'voiceAgent', section: 'Commands', label: 'Commands on your Claude plan', desc: 'Through Claude Code on this PC: your plan’s limits, slightly slower than an API key', keywords: 'claude plan subscription claude code anthropic commands rewrite api key quickest slower', anchor: 'claude-plan', fallback: 'scope-model' },
  { page: 'cleanup', scope: 'voiceAgent', section: 'Commands', label: "Commands: if your plan can't answer, use my API key", desc: 'Signed out or at the limit: that Command goes to your Anthropic key', keywords: 'claude plan fallback api key anthropic limit signed out commands', anchor: 'claude-plan-fallback', fallback: 'scope-model' },
  { page: 'cleanup', scope: 'noteFormatting', section: 'Note Formatting', label: 'Note formatting model', desc: 'Meeting summaries and note actions', keywords: 'notes meeting summary action plan model chatgpt plan claude plan api key', anchor: 'scope-model' },
  { page: 'cleanup', scope: 'chat', section: 'Chat & Voice Assistant', label: 'Chat model', desc: 'The model that answers in Chat and out loud', keywords: 'chat assistant model answers chatgpt plan openai gpt api key claude gemini groq', anchor: 'scope-model' },
  // Your Claude plan (ClaudePlanProvider.svelte): on Chat's Claude tab.
  { page: 'cleanup', scope: 'chat', section: 'Chat & Voice Assistant', label: 'Your Claude plan', desc: 'Chat with Claude on your own Claude plan, through Claude Code on this PC', keywords: 'claude plan subscription pro max claude code anthropic sign in login chat assistant', anchor: 'claude-plan', fallback: 'scope-model' },
  { page: 'cleanup', scope: 'chat', section: 'Chat & Voice Assistant', label: 'Sign in to Claude Code', desc: "Claude Code's own sign-in, in a terminal, for your Claude plan", keywords: 'claude code sign in login auth terminal plan subscription account', anchor: 'claude-plan-sign-in', fallback: 'scope-model' },
  { page: 'cleanup', scope: 'chat', section: 'Chat & Voice Assistant', label: 'Claude: your plan or an API key', desc: 'Which way Chat pays for Claude', keywords: 'claude anthropic plan api key switch way pay billing usage', anchor: 'claude-ways', fallback: 'scope-model' },
  { page: 'cleanup', scope: 'chat', section: 'Chat & Voice Assistant', label: 'Show the outline before writing', desc: 'A new document’s headings show in the chat first: Go, or Edit them', keywords: 'outline document plan review headings sections before writing edit approve go chat', anchor: 'chat-outline-review', toggle: 'chatOutlineReview' },
  { page: 'cleanup', scope: 'chat', section: 'Chat & Voice Assistant', label: 'Effort', desc: 'How hard the Chat model thinks before it answers', keywords: 'effort thinking think reasoning reason extra max low medium high', anchor: 'scope-effort', fallback: 'scope-model' },

  // ---- Connectors ----
  { page: 'connectors', section: 'Connectors', label: 'Google Calendar', desc: 'Reminders for Google meetings', keywords: 'calendar google connect', anchor: 'google-calendar' },
  { page: 'connectors', section: 'Connectors', label: 'Outlook Calendar', desc: 'Reminders for Outlook meetings', keywords: 'calendar outlook microsoft office ics', anchor: 'outlook-calendar' },
  { page: 'connectors', section: 'Connectors', label: 'Other calendar', desc: 'iCloud, Fastmail or any iCal link', keywords: 'calendar icloud fastmail ical ics webcal', anchor: 'other-calendar' },
  // The preview's own switch (connectors/ConnectorsPreview.svelte): on both pages.
  { page: 'connectors', section: 'Connectors', label: 'Connectors (preview)', desc: 'Tools from your apps and services for Chat and the Voice Assistant', keywords: 'connectors preview mcp servers tools apps services turn on enable', anchor: 'connectors-preview', toggle: 'connectorsPreview' },
  // The connectors preview's page (connectors/ConnectorsPage.svelte): found
  // only while it's on (`preview`; visibleIndex below).
  { page: 'connectors', section: 'Connectors', label: 'Your connectors', desc: 'The services and programs Chat and the Voice Assistant can use', keywords: 'connectors mcp servers tools yours sign in token tools permissions always allow ask first', anchor: 'your-connectors', preview: 'connectors' },
  { page: 'connectors', section: 'Connectors', label: 'Discover connectors', desc: 'Notion, Linear, GitHub, Atlassian and more', keywords: 'discover browse directory catalogue catalog notion linear github atlassian supabase sentry cloudflare airtable stripe zapier home assistant granola fireflies intercom', anchor: 'connectors-tabs', preview: 'connectors' },
  { page: 'connectors', section: 'Connectors', label: 'Add a custom connector', desc: 'A server at a link, with a token or a sign-in', keywords: 'add custom connector mcp server url link remote http token oauth', anchor: 'connector-add', preview: 'connectors' },
  { page: 'connectors', section: 'Connectors', label: 'Add a program on this PC', desc: 'A local MCP server, its command shown before it runs', keywords: 'program local stdio npx uvx docker command mcp server', anchor: 'connector-add', preview: 'connectors' },
  { page: 'connectors', section: 'Connectors', label: 'Import from Claude Desktop', desc: 'Its MCP servers, read from its settings', keywords: 'import claude desktop claude_desktop_config mcpservers json', anchor: 'connector-add', preview: 'connectors' },
  { page: 'connectors', section: 'Connectors', label: 'Let connectors work during meetings', desc: 'While a meeting records or a call is on; every change asks', keywords: 'connectors meetings calls recording during allow', anchor: 'connectors-in-meetings', toggle: 'connectorsInMeetings', preview: 'connectors' },
  { page: 'connectors', section: 'Connectors', label: 'Paste a connector setup', desc: 'An mcpServers block, a link or an npx line', keywords: 'paste json mcpservers setup config', anchor: 'connector-add', preview: 'connectors' },

  // ---- AI apps (MCP) ----
  { page: 'mcp', section: 'AI apps', label: 'Add Yap to your AI apps', desc: 'Claude, ChatGPT, Gemini, Cursor and more read your meetings and notes', keywords: 'mcp claude chatgpt codex gemini cursor claude code vs code windsurf ai apps', anchor: 'mcp-apps' },
  { page: 'mcp', section: 'AI apps', label: 'Let AI apps save notes to Yap', desc: 'A tool for saving notes', keywords: 'mcp write save notes', anchor: 'mcp-writes' },
  { page: 'mcp', section: 'AI apps', label: 'Let AI apps talk to your Code chats', desc: 'Messages straight to the Claude in a Code chat', keywords: 'mcp code chats claude message talk bridge', anchor: 'mcp-code-chats' },
  { page: 'mcp', section: 'All other apps', label: 'Command and JSON for other apps', desc: 'For any app that runs local MCP servers', keywords: 'mcp json command copy paste other apps', anchor: 'mcp-other' },

  // ---- Phone (Yap Link, link.rs) ----
  { page: 'phone', section: 'Your phone', label: 'Use Yap from your phone (on your home Wi-Fi)', desc: 'Ask out loud on your phone and hear the answer', keywords: 'phone mobile android iphone headset bluetooth link remote wifi wi-fi voice assistant', anchor: 'link-enabled', toggle: 'linkEnabled' },
  { page: 'phone', section: 'Pair a phone', label: 'Pair a phone', desc: 'A code to scan with your phone', keywords: 'pair pairing qr code scan phone link connect', anchor: 'link-pair', fallback: 'link-enabled' },
  { page: 'phone', section: 'Paired phones', label: 'Paired phones', desc: 'Your phones, and Remove', keywords: 'phones devices remove unpair revoke forget', anchor: 'link-phones' },
  { page: 'phone', section: 'Remote Control', label: 'Remote Control', desc: 'Use Yap Code from your paired phones: follow agents, allow their steps, send them work', keywords: 'remote control code agents phone approve allow steps yap code away', anchor: 'link-remote', toggle: 'linkRemoteControl' },
  { page: 'phone', section: 'Remote Control', label: 'Keep this PC awake while agents work', desc: 'While Remote Control is on', keywords: 'awake sleep power remote control agents', anchor: 'link-keep-awake', toggle: 'linkKeepAwake', fallback: 'link-remote' },

  // ---- Privacy & data ----
  { page: 'privacy', section: 'What leaves this PC', label: 'What leaves this PC', desc: 'Feature by feature, as Yap is set up', keywords: 'privacy cloud data sent private', anchor: 'leaves' },
  { page: 'privacy', section: 'What leaves this PC', label: 'Send the text before the cursor to cleanup', desc: 'A sentence or two, to a cleanup model off this PC', keywords: 'cursor context text before field sentence cleanup cloud privacy send', anchor: 'cursor-context', toggle: 'cursorContextCloud' },
  { page: 'privacy', section: 'Network connections', label: 'Network connections', desc: 'Every connection Yap made in the last 7 days, and why', keywords: 'network connections receipts internet traffic hosts cloud sent received requests online offline', anchor: 'connections' },
  { page: 'privacy', section: 'History', label: 'Keep dictation history', desc: 'Always, for 24 hours, or never', keywords: 'history dictations saved stats keep retention delete 24 hours day never auto-delete', anchor: 'history' },
  { page: 'privacy', section: 'History', label: 'Clear history', desc: 'Removes every saved dictation; your stats stay', keywords: 'delete erase history', anchor: 'clear-history' },
  { page: 'privacy', section: 'History', label: 'Keep recent dictation audio', desc: 'A day of it, to run a dictation again', keywords: 'audio recordings voice run again retry lost failed recent', anchor: 'recent-audio', toggle: 'keepRecentAudio' },
  { page: 'privacy', section: 'History', label: 'Clear recent audio', desc: 'Deletes the kept dictation audio', keywords: 'delete erase audio recordings voice', anchor: 'clear-recent-audio' },
  { page: 'privacy', section: 'Meetings', label: 'Delete meeting transcripts after', desc: 'Keeps their notes, summaries and tasks', keywords: 'retention delete transcripts meetings days 30 90 365 privacy audio old automatically', anchor: 'meeting-transcripts' },
  { page: 'privacy', section: 'Search by meaning', label: 'Search by meaning', desc: 'A small AI model on this PC finds what you meant', keywords: 'search semantic meaning embeddings embedding index ask across meetings find transcripts notes chats memory citations local', anchor: 'meeting-search' },
  { page: 'privacy', section: 'Search by meaning', label: 'Search model', desc: 'Download it, or see where it runs', keywords: 'search model embeddinggemma embedding download semantic', anchor: 'meeting-search-model' },
  { page: 'privacy', section: 'Search by meaning', label: 'Search index', desc: 'Passages read from your notes, chats and memory; rebuild or delete it', keywords: 'search index vectors rebuild delete size notes chats memory', anchor: 'meeting-search-index', fallback: 'meeting-search' },
  { page: 'privacy', section: 'Chats', label: "Archive chats you haven't used in", desc: '7, 30 or 90 days, or never', keywords: 'archive archived auto-archive auto archive automatically old unused inactive stale chats conversations tidy clean up list code chats days', anchor: 'chat-archive' },
  { page: 'privacy', section: 'Chat screenshots', label: 'Keep chat screenshots', desc: '7, 30 or 90 days, or forever', keywords: 'snip screenshot screenshots images pictures delete keep retention days', anchor: 'chat-images' },
  { page: 'privacy', section: 'Chat screenshots', label: "Where they're kept", desc: 'The folder, and Open folder', keywords: 'snip screenshot screenshots images pictures folder location where stored saved open explorer path', anchor: 'chat-images-folder' },
  { page: 'privacy', section: 'Chat screenshots', label: 'Delete all screenshots', desc: 'Every chat screenshot gone from this PC', keywords: 'snip screenshot screenshots images pictures delete clear remove all space disk', anchor: 'chat-images-delete' },
  { page: 'privacy', section: 'Chat files', label: 'Keep chat files', desc: '7, 30 or 90 days, or forever', keywords: 'files attached attachments attach pdf word documents text delete keep retention days', anchor: 'chat-files' },
  { page: 'privacy', section: 'Chat files', label: "Where they're kept", desc: 'The folder, and Open folder', keywords: 'files attached attachments pdf documents folder location where stored saved open explorer path', anchor: 'chat-files-folder' },
  { page: 'privacy', section: 'Chat files', label: 'Delete all chat files', desc: 'Every file attached in Chat gone from this PC', keywords: 'files attached attachments pdf documents delete clear remove all space disk', anchor: 'chat-files-delete' },
  { page: 'privacy', section: 'Local API', label: "Let apps on this PC use Yap's data", desc: 'The Local API for scripts and AI apps', keywords: 'local api bridge cli scripts http', anchor: 'local-api' },
  { page: 'privacy', section: 'Logs and data', label: 'Debug logging', desc: 'More detail in the log, for a bug report', keywords: 'debug logs diagnostics bug report troubleshooting', anchor: 'debug-logging', toggle: 'debugLogging' },
  { page: 'privacy', section: 'Logs and data', label: 'Log file', desc: 'Open the logs folder', keywords: 'logs folder', anchor: 'logs' },
  { page: 'privacy', section: 'Logs and data', label: 'Data folder', desc: 'Where Yap keeps settings, notes and models', keywords: 'appdata data folder files portable config', anchor: 'data-folder' },
  { page: 'privacy', section: 'Your data', label: 'Download your data', desc: 'Everything Yap keeps about you, in one .zip', keywords: 'export download backup takeout archive zip copy data history notes meetings chats memory dictionary settings gdpr', anchor: 'download-data' },
  { page: 'privacy', section: 'Your data', label: 'Delete some of your data', desc: 'Pick what goes: history, meetings, chats, memory, logs…', keywords: 'delete remove erase clear some part kind history audio meetings notes chats screenshots memory stats suggestions usage receipts connections index logs', anchor: 'delete-some-data' },
  { page: 'privacy', section: 'Your data', label: 'Reset app', desc: 'Clear everything and keep your settings', keywords: 'reset start fresh clear erase wipe delete everything all data factory clean', anchor: 'reset-app' },

  // ---- About ----
  { page: 'about', section: 'Updates', label: 'Updates', desc: 'Check for updates, release notes', keywords: 'update version check release notes', anchor: 'updates' },
  { page: 'about', section: 'Report a problem', label: 'Report a problem', desc: 'A diagnostic file you check before saving', keywords: 'bug report problem issue diagnostics diagnostic logs support crash help feedback github', anchor: 'report-problem' },
  { page: 'about', section: 'Learn more', label: "What's new", desc: "This version's changes", keywords: 'changelog patch notes release notes new features updated', anchor: 'whats-new' },
  { page: 'about', section: 'Learn more', label: 'Setup guide', desc: 'The first-run steps again', keywords: 'onboarding tutorial setup welcome', anchor: 'setup-guide' },
  { page: 'about', section: 'Learn more', label: 'Source code', desc: 'Yap on GitHub', keywords: 'github open source', anchor: 'github' },

  // ---- Account ----
  { page: 'account', section: 'Account', label: 'Account', desc: 'Sign in, devices, delete your account', keywords: 'sign in sign out login email google github discord phone devices', anchor: 'account' },
];

const PAGE_ORDER = [...NAV_GROUPS.flatMap((g) => g.items.map((i) => i.id)), 'account'];

/** Lower case, straight quotes, no stray punctuation at the edges. */
function norm(s) {
  return String(s || '')
    .toLowerCase()
    .replace(/[“”«»]/g, '"')
    .replace(/[‘’]/g, "'")
    .replace(/\s+/g, ' ')
    .trim();
}

/**
 * The forms of a word to look for: "paste" also finds "pasting" and
 * "pasted", "notes" finds "note".
 */
export function stems(word) {
  const w = word.replace(/^["'(]+|["'),.?!:;]+$/g, '');
  if (!w) return [];
  const out = new Set([w]);
  if (w.length > 4 && w.endsWith('e')) out.add(w.slice(0, -1));
  if (w.length > 5 && w.endsWith('ing')) out.add(w.slice(0, -3));
  if (w.length > 4 && w.endsWith('ed')) out.add(w.slice(0, -2));
  if (w.length > 3 && w.endsWith('s') && !w.endsWith('ss')) out.add(w.slice(0, -1));
  return [...out];
}

/** The query's words, each with its forms. */
function terms(query) {
  return norm(query)
    .split(' ')
    .map(stems)
    .filter((s) => s.length);
}

/** Where a word's forms first appear in a text, or -1. */
function find(text, forms) {
  let best = -1;
  for (const f of forms) {
    const i = text.indexOf(f);
    if (i >= 0 && (best < 0 || i < best)) best = i;
  }
  return best;
}

/**
 * The entries this Yap can show: a preview's (`preview: 'connectors'`) only
 * while it's on (`on.connectors`: connectors_list's `enabled`).
 * @param {{ connectors?: boolean }} [on]
 */
export function visibleIndex(on = {}) {
  return SETTINGS_INDEX.filter((e) => !e.preview || !!on[e.preview]);
}

/**
 * Search the index. Every word must be found somewhere in the entry (its
 * label, line, section, page or keywords); a match in the label counts most,
 * one at a word's start more than one inside it.
 * @returns {(Entry & { score: number })[]} best first
 */
export function searchSettings(query, index = visibleIndex()) {
  const ts = terms(query);
  if (!ts.length) return [];
  const out = [];
  index.forEach((e, i) => {
    const fields = [
      [norm(e.label), 6],
      [norm(e.keywords), 3],
      [norm(e.desc), 2],
      [norm(e.section), 1.5],
      [norm(PAGE_LABELS[e.page]), 1],
    ];
    let score = 0;
    for (const forms of ts) {
      let best = 0;
      for (const [text, w] of fields) {
        const at = find(text, forms);
        if (at < 0) continue;
        const wordStart = at === 0 || /[\s\-("“/]/.test(text[at - 1]);
        best = Math.max(best, w * (wordStart ? 1 : 0.5));
      }
      if (!best) return;
      score += best;
    }
    const label = norm(e.label);
    const q = norm(query);
    if (label.startsWith(q)) score += 4;
    else if (label.includes(q)) score += 2;
    out.push({ ...e, score, order: i });
  });
  return out.sort((a, b) => b.score - a.score || a.order - b.order);
}

/**
 * Results grouped by page: pages in the order of their best result; inside
 * a page, by section (in the order of each section's best result), so a
 * section's heading shows once; best first within a section.
 * @returns {{ page: string, label: string, results: (Entry & {score:number})[] }[]}
 */
export function groupResults(results) {
  const groups = new Map();
  for (const r of results) {
    if (!groups.has(r.page)) groups.set(r.page, { page: r.page, label: PAGE_LABELS[r.page] ?? r.page, sections: new Map() });
    const g = groups.get(r.page);
    if (!g.sections.has(r.section)) g.sections.set(r.section, []);
    g.sections.get(r.section).push(r);
  }
  return [...groups.values()]
    .map((g) => ({ page: g.page, label: g.label, results: [...g.sections.values()].flat() }))
    .sort(
      (a, b) =>
        Math.max(...b.results.map((r) => r.score)) - Math.max(...a.results.map((r) => r.score)) ||
        PAGE_ORDER.indexOf(a.page) - PAGE_ORDER.indexOf(b.page)
    );
}

/** How many results each page has (the nav's counts). */
export function countByPage(results) {
  const counts = {};
  for (const r of results) counts[r.page] = (counts[r.page] ?? 0) + 1;
  return counts;
}

/**
 * A text cut into plain and matched parts, for <mark>: every place one of
 * the query's words (in any of its forms) appears.
 * @returns {{ text: string, hit: boolean }[]}
 */
export function highlight(text, query) {
  const src = String(text || '');
  const low = src.toLowerCase().replace(/[“”]/g, '"').replace(/[‘’]/g, "'");
  const ranges = [];
  for (const forms of terms(query)) {
    for (const f of forms) {
      if (f.length < 2) continue;
      let i = low.indexOf(f);
      while (i >= 0) {
        ranges.push([i, i + f.length]);
        i = low.indexOf(f, i + f.length);
      }
    }
  }
  if (!ranges.length) return [{ text: src, hit: false }];
  ranges.sort((a, b) => a[0] - b[0] || b[1] - a[1]);
  const merged = [];
  for (const r of ranges) {
    const last = merged[merged.length - 1];
    if (last && r[0] <= last[1]) last[1] = Math.max(last[1], r[1]);
    else merged.push([...r]);
  }
  const parts = [];
  let at = 0;
  for (const [a, b] of merged) {
    if (a > at) parts.push({ text: src.slice(at, a), hit: false });
    parts.push({ text: src.slice(a, b), hit: true });
    at = b;
  }
  if (at < src.length) parts.push({ text: src.slice(at), hit: false });
  return parts;
}
