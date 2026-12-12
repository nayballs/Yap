<script>
  // Settings → Privacy & data (2026-10-22 review; OpenWhispr's Privacy &
  // Data page, Claude's Privacy): what leaves this PC, feature by feature, as
  // it's set up right now; the dictation history (dictation/history.rs; was its own
  // History page — the list itself is Home's feed); the Local API
  // (integrations/bridge.rs); logs (Debug logging, was Advanced) and where Yap keeps its
  // data. The feature pages keep one short line and a link here.
  //
  //   cfg:  Settings' config $state (auto-save does the saving).
  //   goto: opens another Settings page.
  //   connections: Network connections (privacy/net.rs) open, one level down
  //         (bindable: Settings' `privacy#connections-list` opens it).
  import { invoke } from '@tauri-apps/api/core';
  import { listen } from '@tauri-apps/api/event';
  import { onMount } from 'svelte';
  import Group from '../ui/Group.svelte';
  import Row from '../ui/Row.svelte';
  import Toggle from '../ui/Toggle.svelte';
  import Button from '../ui/Button.svelte';
  import Select from '../ui/Select.svelte';
  import LinkRow from '../ui/LinkRow.svelte';
  import ConnectionsView from './ConnectionsView.svelte';
  import MeetingSearchSettings from './MeetingSearchSettings.svelte';
  import { askConfirm } from '../ui/contextMenu.svelte.js';
  import { toast } from '../ui/toast.svelte.js';
  import { showSaveError } from '../notices/saveErrors.js';
  import { account } from '../stores/account.svelte.js';
  import { PROVIDER_DESTINATIONS, sharedKey } from '../core/providers.js';

  // Where spoken replies' words go (voice/tts.rs `voicing`): ElevenLabs on
  // its own key, or OpenAI, Gemini or Groq once Language Models has theirs;
  // '' when the voice is made on this PC.
  function voiceGoesTo() {
    const p = cfg.ttsProvider;
    if (p === 'elevenlabs') return (cfg.ttsCloudKeys ?? {}).elevenlabs ? 'ElevenLabs' : '';
    if (!['openai', 'gemini', 'groq'].includes(p)) return '';
    const chat = cfg.llmScopes?.chat;
    const keyed = sharedKey(cfg, p) || (chat ? (chat.provider === p ? chat.apiKey : chat.apiKeys?.[p]) : '');
    return keyed ? PROVIDER_DESTINATIONS[p] : '';
  }

  let { cfg, goto = null, connections = $bindable(false) } = $props();

  // The network receipts' count for today (privacy/net.rs), for the link row.
  let net = $state(null);
  async function loadNet() {
    try {
      net = await invoke('connections_summary');
    } catch {
      net = null;
    }
  }
  const netValue = $derived(net ? `${net.today.count.toLocaleString()} today` : '');
  const netDesc = $derived(
    !net
      ? 'Every connection Yap made in the last 7 days, and why'
      : net.today.count
        ? `${net.today.leaving.toLocaleString()} left this PC today, ${net.today.local.toLocaleString()} stayed on it`
        : 'None today. Every connection Yap makes is listed here, and why'
  );

  let portable = $state(false);
  let logInfo = $state(null); // { dir, file } from log_info
  let historyCount = $state(null);
  // Dictations older than a day ("Keep history: 24 hours" deletes them; it
  // asks first). null: not counted yet.
  let olderThanDay = $state(null);
  // Keep history (dictation/history/keep.rs): 'always' | 'day' | 'never', from
  // historyEnabled (what an older Yap reads) and historyKeep.
  const keepOf = (c) => (c.historyEnabled === false ? 'never' : c.historyKeep === 'day' ? 'day' : 'always');
  const KEEP_HISTORY = [
    { value: 'always', label: 'Always' },
    { value: 'day', label: '24 hours' },
    { value: 'never', label: 'Never' },
  ];
  // What the select shows: the choice saved (set back while "24 hours" asks first).
  let keepShown = $state('always');
  $effect(() => {
    keepShown = keepOf(cfg);
  });
  const keepDesc = $derived(
    keepShown === 'day'
      ? 'Dictations older than 24 hours are deleted, with their audio'
      : keepShown === 'never'
        ? "New dictations aren't kept. Home shows nothing new"
        : 'Your dictations, kept only on this PC. They show in Home'
  );
  function applyKeep(v) {
    cfg.historyEnabled = v !== 'never';
    cfg.historyKeep = v;
  }
  /** Keep history changed: "24 hours" asks first when it deletes some now. */
  async function chooseKeep(v, e) {
    const was = keepOf(cfg);
    if (v === was) return;
    if (v !== 'day') return applyKeep(v);
    keepShown = was;
    // Picked before the count came (the page just opened): counted first.
    if (olderThanDay == null) await loadCount();
    if (olderThanDay === 0) return applyKeep(v);
    const n = olderThanDay;
    askConfirm({
      title: 'Keep history for 24 hours?',
      body: `${
        n == null
          ? 'Dictations older than a day go now'
          : `${n.toLocaleString()} ${n === 1 ? 'dictation is' : 'dictations are'} older than a day: ${n === 1 ? 'it goes' : 'they go'} now`
      }, with ${n === 1 ? 'its' : 'their'} audio. From now on, each goes a day after you say it. Your stats in Insights stay. This can't be undone.`,
      confirmLabel: 'Keep 24 hours',
      busyLabel: 'Deleting…',
      returnFocus: e?.target ?? null,
      run: () => {
        applyKeep('day');
        // The sweep runs as the setting saves; the count follows it.
        setTimeout(loadCount, 1500);
      },
    });
  }
  // Recent dictation audio (dictation/recent_audio.rs): { count, bytes }.
  let audio = $state(null);
  // Chat's screenshots (Snip to Chat, snip/images.rs): { count, bytes, folder }.
  let shots = $state(null);
  async function loadShots() {
    try {
      shots = await invoke('chat_images_usage');
    } catch {
      shots = null;
    }
  }
  // Screen recordings (recording.rs): { folder, custom, count, bytes }.
  let recs = $state(null);
  async function loadRecs() {
    try {
      recs = await invoke('recordings_usage');
    } catch {
      recs = null;
    }
  }
  const recsDesc = $derived(
    !recs ? 'Each recording is kept with its chat, on this PC' : recs.count ? `${recs.count} ${recs.count === 1 ? 'recording' : 'recordings'} · ${sizeText(recs.bytes)}` : 'None kept right now'
  );
  async function chooseRecsFolder() {
    try {
      const picked = await invoke('recordings_choose_folder');
      if (picked) {
        cfg.recordingDir = picked;
        await loadRecs();
      }
    } catch (err) {
      toast({ title: "Couldn't use that folder", description: String(err), variant: 'destructive' });
    }
  }
  async function defaultRecsFolder() {
    try {
      await invoke('recordings_default_folder');
      cfg.recordingDir = '';
      await loadRecs();
    } catch (err) {
      toast({ title: "Couldn't change the folder", description: String(err), variant: 'destructive' });
    }
  }
  function deleteRecs(e) {
    const btn = e?.currentTarget;
    askConfirm({
      title: 'Delete all screen recordings?',
      body: 'Every recording goes from this PC, its video and its frames. Your chats stay; their recordings show as removed.',
      confirmLabel: 'Delete recordings',
      busyLabel: 'Deleting…',
      returnFocus: btn,
      run: async () => {
        try {
          await invoke('recordings_delete_all');
          await loadRecs();
        } catch (err) {
          toast({ title: "Couldn't delete the recordings", description: String(err), variant: 'destructive' });
          return false;
        }
      },
    });
  }
  // Files attached to Chat's questions (chat/attachments.rs): { count, bytes, folder }.
  let chatFiles = $state(null);
  async function loadChatFiles() {
    try {
      chatFiles = await invoke('chat_attachments_usage');
    } catch {
      chatFiles = null;
    }
  }
  // "Delete meeting transcripts after" (config meetingTranscriptDays, notes/retention.rs;
  // 0 = keep them). The meetings' notes, summaries and tasks stay; their
  // audio goes with the transcript (or sooner: Settings → Meetings).
  const TRANSCRIPT_DAYS = [
    { value: 0, label: 'Never' },
    { value: 30, label: '30 days' },
    { value: 90, label: '90 days' },
    { value: 365, label: '365 days' },
  ];
  const transcriptOptions = $derived(
    TRANSCRIPT_DAYS.some((o) => o.value === (cfg.meetingTranscriptDays ?? 0))
      ? TRANSCRIPT_DAYS
      : [...TRANSCRIPT_DAYS, { value: cfg.meetingTranscriptDays, label: `${cfg.meetingTranscriptDays} days` }]
  );
  const transcriptDesc = $derived(
    cfg.meetingTranscriptDays
      ? `A meeting's transcript and audio go ${cfg.meetingTranscriptDays} days after it. Its notes, summary and tasks stay`
      : 'Kept until you delete the meeting'
  );
  // "Archive chats you haven't used in" (config chatArchiveDays; 0 = never: chat/auto_archive.rs).
  const ARCHIVE_DAYS = [
    { value: 0, label: 'Never' },
    { value: 7, label: '7 days' },
    { value: 30, label: '30 days' },
    { value: 90, label: '90 days' },
  ];
  const archiveDesc = $derived(
    cfg.chatArchiveDays
      ? `A chat moves to Archived ${cfg.chatArchiveDays} days after its last message. Nothing is deleted`
      : 'Chats stay in the list until you archive them'
  );
  // "Keep chat screenshots" (config chatImageDays; 0 = forever).
  const KEEP_SHOTS = [
    { value: 7, label: '7 days' },
    { value: 30, label: '30 days' },
    { value: 90, label: '90 days' },
    { value: 0, label: 'Forever' },
  ];
  const sizeText = (bytes) => {
    const mb = bytes / (1024 * 1024);
    return mb >= 1 ? `${mb.toFixed(mb >= 10 ? 0 : 1)} MB` : `${Math.max(1, Math.round(bytes / 1024))} KB`;
  };
  const chatFilesDesc = $derived(
    !chatFiles
      ? 'Files you attach in Chat are kept with their chat, on this PC'
      : chatFiles.count
        ? `${chatFiles.count} ${chatFiles.count === 1 ? 'file' : 'files'} · ${sizeText(chatFiles.bytes)}`
        : 'None kept right now'
  );
  const shotsDesc = $derived(
    !shots
      ? 'Snip to Chat keeps each screenshot with its chat, on this PC'
      : shots.count
        ? `${shots.count} ${shots.count === 1 ? 'screenshot' : 'screenshots'} · ${sizeText(shots.bytes)}`
        : 'None kept right now'
  );
  onMount(() => {
    invoke('is_portable')
      .then((p) => (portable = !!p))
      .catch(() => {});
    invoke('log_info')
      .then((i) => (logInfo = i))
      .catch(() => {});
    loadCount();
    loadShots();
    loadRecs();
    loadChatFiles();
    loadNet();
    const unNet = listen('yap-connections', loadNet);
    // A dictation saved, an entry deleted from Home, all cleared (dictation/history.rs).
    const un = listen('yap-history-changed', loadCount);
    // Reset app (privacy/reset.rs): the screenshots went too.
    const unReset = listen('yap-data-reset', loadShots);
    return () => {
      un.then((f) => f());
      unNet.then((f) => f());
      unReset.then((f) => f());
    };
  });
  async function loadAudio() {
    try {
      audio = await invoke('recent_audio_status');
    } catch {
      audio = null;
    }
  }
  async function loadCount() {
    loadAudio();
    try {
      const c = await invoke('history_counts');
      historyCount = typeof c?.entries === 'number' ? c.entries : null;
      olderThanDay = c?.olderThanDay || 0;
    } catch {
      historyCount = null;
    }
  }

  // Where the words go, by provider id (config: ppProvider, llmScopes.*):
  // providers.js's PROVIDER_DESTINATIONS.
  function goes(provider, what) {
    if (provider === 'ondevice') return 'Stays on this PC (the on-device model)';
    if (provider === 'local') return `${what} go to your own server`;
    return `${what} go to ${PROVIDER_DESTINATIONS[provider] || provider}`;
  }
  // The text before the cursor (ai/cleanup_context.rs): read for each
  // dictation by "Match the text around the cursor"; a sentence or two goes
  // to a cleanup model on this PC, or to one off it with the switch on.
  const LOOPBACK = /^https?:\/\/(localhost|127\.\d+\.\d+\.\d+|\[::1\])(:\d+)?(\/|$)/i;
  const cleanupHere = $derived(
    cfg.ppProvider === 'ondevice' || (['local', 'custom'].includes(cfg.ppProvider) && LOOPBACK.test((cfg.ppBaseUrl || '').trim()))
  );
  const cleanupDest = $derived(PROVIDER_DESTINATIONS[cfg.ppProvider] || 'the cleanup model');
  const cursorWhere = $derived(
    !cfg.postProcessEnabled
      ? 'Not used: AI cleanup is off'
      : cfg.smartSpacing === false
        ? 'Not read: “Match the text around the cursor” is off'
        : cleanupHere
          ? 'Read on this PC for each dictation. A sentence or two goes with it to the cleanup model on this PC, never sent'
          : cfg.cursorContextCloud
            ? `A sentence or two before the cursor goes to ${cleanupDest} with each dictation, for cleanup`
            : 'Read on this PC for each dictation, never sent'
  );
  const cursorDesc = $derived(
    cleanupHere
      ? 'Your cleanup runs on this PC: it gets the text before the cursor without sending anything'
      : `A sentence or two before where you dictate goes to ${cleanupDest} with each dictation, so cleanup can carry on from it. Off: only what you say goes`
  );

  // Meeting audio's days: its own, or the transcripts' when that's sooner
  // (meetings/audio.rs `keep_days`).
  const audioDays = $derived(
    cfg.meetingTranscriptDays ? Math.min(cfg.meetingAudioDays || 14, cfg.meetingTranscriptDays) : cfg.meetingAudioDays || 14
  );
  // Chat's own model when its tab is on, else the cleanup model's endpoint.
  const chat = $derived(cfg.llmScopes?.chat?.enabled ? cfg.llmScopes.chat : { provider: cfg.ppProvider });
  const leaves = $derived([
    { what: 'Your voice', where: 'Never leaves this PC: speech-to-text runs here', page: 'models' },
    {
      // dictation/recent_audio.rs: a day of dictation audio, on this PC only.
      what: 'Recent dictation audio',
      where:
        cfg.keepRecentAudio !== false && cfg.historyEnabled !== false
          ? 'Never leaves this PC: kept here for 24 hours, to run a dictation again'
          : 'Not kept: gone once a dictation is transcribed',
      page: 'privacy#recent-audio',
    },
    {
      // meetings/audio.rs: each meeting's audio, on this PC only.
      what: 'Meeting audio',
      where:
        cfg.meetingKeepAudio !== false
          ? `Never leaves this PC: kept here for ${audioDays} ${audioDays === 1 ? 'day' : 'days'}, to transcribe a meeting again and play its lines`
          : 'Never leaves this PC: deleted once a meeting is transcribed',
      page: 'meetings#meeting-audio',
    },
    {
      what: 'AI cleanup',
      where: cfg.postProcessEnabled ? goes(cfg.ppProvider, 'Your dictations, as text,') : 'Off',
      page: 'cleanup',
    },
    {
      // dictionary/screen_terms.rs: the window's text is read for each dictation and
      // never kept; only names a dictation seems to contain go with it to
      // a cleanup model.
      what: 'Names on screen',
      where: !cfg.screenNames
        ? 'Off'
        : cfg.postProcessEnabled && cfg.ppProvider && cfg.ppProvider !== 'ondevice'
          ? `Read on this PC for each dictation. ${goes(cfg.ppProvider, 'The names a dictation seems to contain')} with it, for cleanup`
          : 'Read on this PC for each dictation, never kept or sent',
      page: 'dictation#screen-names',
    },
    { what: 'Text before the cursor', where: cursorWhere, page: 'privacy#cursor-context' },
    // A transform on every dictation (dictation/transforms.rs): on the
    // Commands model, cleanup on or off. Only while one is picked.
    ...(cfg.autoTransform
      ? [
          {
            what: 'Transform on every dictation',
            where: goes(
              cfg.llmScopes?.voiceAgent?.enabled && cfg.llmScopes.voiceAgent.provider ? cfg.llmScopes.voiceAgent.provider : cfg.ppProvider,
              'Your dictations, as text,'
            ),
            page: 'commands#transform-every',
          },
        ]
      : []),
    {
      what: 'Chat and the Voice Assistant',
      where: chat.provider ? goes(chat.provider, 'Your questions, and the notes they need,') : 'Not set up',
      page: 'cleanup#chat',
    },
    {
      // search/: meetings, notes, chats and memory read and searched on
      // this PC; an answer's passages go with the question to Chat's model
      // (the row above).
      what: 'Search',
      where: cfg.searchByMeaning
        ? 'Your meetings, notes, chats and memory: read and searched by meaning on this PC. Only the passages a question needs go with it to Chat’s model'
        : 'Searched on this PC by their words. Only the passages a question needs go with it to Chat’s model',
      page: 'privacy#meeting-search',
    },
    {
      // snip.rs: kept on this PC; one leaves only inside a question you send.
      what: 'Screenshots',
      where: 'Kept on this PC. One goes to the AI model you use only with a question you send',
      page: 'privacy#chat-images',
    },
    {
      what: 'About you',
      where:
        (cfg.aboutName || '').trim() || (cfg.aboutMe || '').trim()
          ? 'Sent with each question, to the AI model you use'
          : 'Your region only, to the AI model you use',
      page: 'general#about-you',
    },
    {
      // memory.rs: kept on this PC, sent with questions to the model in use.
      what: 'Memory',
      where: 'Kept on this PC. What fits a question goes with it to the AI model you use',
      page: 'memory',
    },
    {
      what: 'Web search',
      where: cfg.webSearch
        ? cfg.webSearchNative !== false
          ? "Search words go to the AI model's provider, or Exa, Tavily or Wikipedia"
          : `Search words go to ${cfg.webSearchService === 'tavily' ? 'Tavily' : 'Exa'}, or Wikipedia`
        : 'Off',
      page: 'voice#web-search',
    },
    {
      what: 'Spoken replies',
      where: voiceGoesTo() ? `The words Yap speaks go to ${voiceGoesTo()}` : 'Made on this PC',
      page: 'voice#voice-provider',
    },
    {
      what: 'AI apps (MCP)',
      where: 'Only the apps you add, reading meetings and notes through Yap. Never dictations',
      page: 'mcp',
    },
    { what: 'Calendar', where: 'Read straight from your calendar. No Yap server in between', page: 'connectors' },
    {
      what: 'Account',
      where: account.status?.signedIn ? 'Signed in: your email, nothing you say or write' : 'Not signed in: Yap never contacts its account service',
      page: 'account',
    },
  ]);

  function clearHistory(e) {
    const btn = e?.currentTarget;
    askConfirm({
      title: 'Clear your dictation history?',
      body: 'Every saved dictation goes from this PC, with its audio. Your stats in Home and Insights stay: they’re numbers only, never what you said. This can’t be undone.',
      confirmLabel: 'Clear history',
      busyLabel: 'Clearing…',
      returnFocus: btn,
      run: async () => {
        try {
          await invoke('clear_history');
        } catch (err) {
          // Cleared here, but history.json still holds it until Yap can
          // save: said, with Try again.
          if (!showSaveError(err)) {
            toast({ title: "Couldn't clear the history", description: String(err), variant: 'destructive' });
            return false;
          }
        }
        await loadCount();
      },
    });
  }

  function deleteShots(e) {
    const btn = e?.currentTarget;
    askConfirm({
      title: 'Delete all chat screenshots?',
      body: 'Every screenshot Yap kept for Chat goes from this PC. Your chats stay; their pictures show as removed.',
      confirmLabel: 'Delete screenshots',
      busyLabel: 'Deleting…',
      returnFocus: btn,
      run: async () => {
        try {
          await invoke('chat_images_delete_all');
          await loadShots();
        } catch (err) {
          toast({ title: "Couldn't delete the screenshots", description: String(err), variant: 'destructive' });
          return false;
        }
      },
    });
  }

  function deleteChatFiles(e) {
    const btn = e?.currentTarget;
    askConfirm({
      title: 'Delete all chat files?',
      body: 'Every file you attached in Chat goes from this PC. Your chats stay; their files show as removed.',
      confirmLabel: 'Delete files',
      busyLabel: 'Deleting…',
      returnFocus: btn,
      run: async () => {
        try {
          await invoke('chat_attachments_delete_all');
          await loadChatFiles();
        } catch (err) {
          toast({ title: "Couldn't delete the files", description: String(err), variant: 'destructive' });
          return false;
        }
      },
    });
  }

  function clearAudio(e) {
    const btn = e?.currentTarget;
    askConfirm({
      title: 'Clear recent dictation audio?',
      body: 'The audio Yap kept to run dictations again goes from this PC. Your history stays.',
      confirmLabel: 'Clear audio',
      busyLabel: 'Clearing…',
      returnFocus: btn,
      run: async () => {
        try {
          await invoke('recent_audio_clear');
          await loadAudio();
        } catch (err) {
          toast({ title: "Couldn't clear the audio", description: String(err), variant: 'destructive' });
          return false;
        }
      },
    });
  }
  const audioDesc = $derived.by(() => {
    if (!audio) return 'Deletes the audio Yap kept';
    if (!audio.count) return 'Nothing kept right now';
    const mb = audio.bytes / (1024 * 1024);
    const size = mb >= 1 ? `${mb.toFixed(mb >= 10 ? 0 : 1)} MB` : `${Math.max(1, Math.round(audio.bytes / 1024))} KB`;
    return `${audio.count} ${audio.count === 1 ? 'dictation' : 'dictations'} · ${size}`;
  });

  // The Integrations view keeps its own copy of the Local API's switch.
  function onBridge(on) {
    window.dispatchEvent(new CustomEvent('yap-bridge-changed', { detail: { enabled: on } }));
  }

  let copied = $state(false);
  async function copyLogPath() {
    if (!logInfo?.file) return;
    try {
      await navigator.clipboard.writeText(logInfo.file);
      copied = true;
      setTimeout(() => (copied = false), 1500);
    } catch {
      toast({ title: "Couldn't copy", description: 'Something went wrong copying to the clipboard.', variant: 'destructive' });
    }
  }
  const logName = $derived((logInfo?.file || '').split(/[/\\]/).pop() || '');
</script>

{#if connections}
  <ConnectionsView onback={() => ((connections = false), loadNet())} />
{:else}
<div class="page-h">
  <h1>Privacy & data</h1>
  <p>What leaves this PC, what Yap keeps on it, and how to clear it.</p>
</div>

<Group title="What leaves this PC" id="settings-leaves" desc="As you've set Yap up now. Everything else stays here.">
  <div class="leaves" role="table" aria-label="What leaves this PC">
    {#each leaves as l (l.what)}
      <div class="leave" role="row">
        <span class="what" role="rowheader">{l.what}</span>
        <span class="where" role="cell">{l.where}</span>
        <span role="cell">
          {#if goto}
            <button type="button" class="open" aria-label={`${l.what} settings`} onclick={() => goto(l.page)}>
              <svg viewBox="0 0 24 24" fill="none" stroke="currentColor" stroke-width="2" stroke-linecap="round" stroke-linejoin="round" aria-hidden="true"><path d="m9 6 6 6-6 6" /></svg>
            </button>
          {/if}
        </span>
      </div>
    {/each}
  </div>
  <Row setting="cursor-context">
    <Toggle
      bind:checked={cfg.cursorContextCloud}
      label="Send the text before the cursor to cleanup"
      desc={cursorDesc}
      hint="Only with AI cleanup on a model off this PC, and only what “Match the text around the cursor” reads: never a password box, never kept. Network connections lists each one."
      disabled={cleanupHere}
    />
  </Row>
</Group>

<Group title="Network connections" id="settings-connections">
  <LinkRow label="Network connections" desc={netDesc} value={netValue} setting="connections" onclick={() => (connections = true)} />
</Group>

<Group title="History" id="settings-history">
  <Row
    label="Keep dictation history"
    desc={keepDesc}
    hint="Your stats in Home and Insights are kept either way: words, times and the apps you dictate into, never what you said. Turning history off keeps what's there until you clear it."
    setting="history"
  >
    <Select bind:value={keepShown} options={KEEP_HISTORY} ariaLabel="Keep dictation history" onchange={chooseKeep} />
  </Row>
  <Row
    label="Clear history"
    desc={historyCount != null ? `${historyCount} ${historyCount === 1 ? 'dictation' : 'dictations'} saved` : 'Removes every saved dictation'}
    setting="clear-history"
  >
    <Button variant="danger" size="sm" onclick={clearHistory}>Clear history…</Button>
  </Row>
  <Row setting="recent-audio">
    <Toggle
      bind:checked={cfg.keepRecentAudio}
      label="Keep recent dictation audio"
      desc="The last 24 hours, on this PC only, so you can run a dictation again from Home"
      hint="For a paste that didn't land, a dictation Yap couldn't transcribe, or one that came out wrong. Deleting a dictation deletes its audio. Only while history is on."
      disabled={cfg.historyEnabled === false}
      onchange={loadAudio}
    />
  </Row>
  <Row label="Clear recent audio" desc={audioDesc} setting="clear-recent-audio">
    <Button variant="secondary" size="sm" disabled={!audio?.count} onclick={clearAudio}>Clear audio…</Button>
  </Row>
</Group>

<!-- How long meeting transcripts are kept (notes/retention.rs), with their audio. -->
<Group title="Meetings" id="settings-meeting-transcripts">
  <Row
    label="Delete meeting transcripts after"
    desc={transcriptDesc}
    hint="What you typed in My thoughts, the summary and its tasks are never deleted. The meeting's audio goes with its transcript, or sooner if Settings → Meetings keeps it for fewer days. Ask across meetings forgets the deleted lines too."
    setting="meeting-transcripts"
  >
    <Select bind:value={cfg.meetingTranscriptDays} options={transcriptOptions} ariaLabel="Delete meeting transcripts after" />
  </Row>
</Group>

<MeetingSearchSettings {cfg} />

<!-- Chats not used in a while archived by themselves (chat/auto_archive.rs). -->
<Group title="Chats" id="settings-chats">
  <Row
    label="Archive chats you haven't used in"
    desc={archiveDesc}
    hint="Chat and Code chats alike, a project's keeping its project; never one that's working, an incognito chat or a meeting's Ask. Yap looks when it starts and once a day, and says what it archived, with Undo. A new message in an archived chat brings it back."
    setting="chat-archive"
  >
    <Select bind:value={cfg.chatArchiveDays} options={ARCHIVE_DAYS} ariaLabel="Archive chats you haven't used in" />
  </Row>
</Group>

<Group title="Chat screenshots" id="settings-chat-images">
  <Row
    label="Keep chat screenshots"
    desc={shotsDesc}
    hint="Snip to Chat keeps each screenshot with its chat, on this PC only. Deleting a chat deletes its screenshots; after this long they're removed, and the chat says so. A snip you never asked about goes after a day."
    setting="chat-images"
  >
    <Select bind:value={cfg.chatImageDays} options={KEEP_SHOTS} ariaLabel="Keep chat screenshots" onchange={() => setTimeout(loadShots, 1500)} />
  </Row>
  <Row
    label="Where they're kept"
    desc={shots?.folder || "In Yap's own folder on this PC"}
    hint="Never in your Pictures folder: a snip only goes there, or anywhere else, when you save it (Shift as you let go, or Save image in Chat)."
    setting="chat-images-folder"
  >
    <Button variant="secondary" size="sm" onclick={() => invoke('chat_images_open_folder').catch(() => {})}>Open folder</Button>
  </Row>
  <Row label="Delete all screenshots" desc={shotsDesc} setting="chat-images-delete">
    <Button variant="secondary" size="sm" disabled={!shots?.count} onclick={deleteShots}>Delete all…</Button>
  </Row>
</Group>

<Group title="Screen recordings" id="settings-recordings">
  <Row
    label="Keep recordings"
    desc={recsDesc}
    hint="Record the screen (Win+Alt+V, or Chat's +) keeps each recording with its chat: the video, and the stills Claude sees of it. After this long both are removed, and the chat says so. A recording you never sent goes after a day."
    setting="recordings-keep"
  >
    <Select bind:value={cfg.recordingDays} options={KEEP_SHOTS} ariaLabel="Keep recordings" onchange={() => setTimeout(loadRecs, 1500)} />
  </Row>
  <Row setting="recordings-voice">
    <Toggle
      bind:checked={cfg.recordingVoice}
      label="Record what I say while recording"
      desc="Your voice is in the video, and your words go with it, each at its moment, so Claude knows what you meant"
      hint="The microphone listens while the screen records (🎙 on the Yap bar). Your voice is kept in the video for as long as the recording is, and Yap transcribes it on this PC: Claude gets the words, never the sound. While you dictate or ask the Voice Assistant, it isn't transcribed."
    />
  </Row>
  <Row
    label="Where recordings go"
    desc={recs?.folder || "In Yap's own folder on this PC"}
    hint="New recordings' videos go here; ones made before a change stay where they were made. Their details and stills stay in Yap's own folder."
    setting="recordings-folder"
  >
    <div class="recbtns">
      <Button variant="secondary" size="sm" onclick={() => invoke('recordings_open_folder').catch(() => {})}>Open folder</Button>
      <Button variant="secondary" size="sm" onclick={chooseRecsFolder}>Change…</Button>
      {#if recs?.custom}
        <Button variant="ghost" size="sm" onclick={defaultRecsFolder}>Use Yap's folder</Button>
      {/if}
    </div>
  </Row>
  <Row label="Delete all recordings" desc={recsDesc} setting="recordings-delete">
    <Button variant="secondary" size="sm" disabled={!recs?.count} onclick={deleteRecs}>Delete all…</Button>
  </Row>
</Group>

<Group title="Chat files" id="settings-chat-files">
  <Row
    label="Keep chat files"
    desc={chatFilesDesc}
    hint="A file you attach in Chat (+ → Attach files, or dropped on it) is copied here with its text, read on this PC, and kept with its chat. Deleting the chat deletes its files; after this long they're removed, and the chat says so. A file you never sent goes after a day."
    setting="chat-files"
  >
    <Select bind:value={cfg.chatFileDays} options={KEEP_SHOTS} ariaLabel="Keep chat files" onchange={() => setTimeout(loadChatFiles, 1500)} />
  </Row>
  <Row label="Where they're kept" desc={chatFiles?.folder || "In Yap's own folder on this PC"} setting="chat-files-folder">
    <Button variant="secondary" size="sm" onclick={() => invoke('chat_attachments_open_folder').catch(() => {})}>Open folder</Button>
  </Row>
  <Row label="Delete all chat files" desc={chatFilesDesc} setting="chat-files-delete">
    <Button variant="secondary" size="sm" disabled={!chatFiles?.count} onclick={deleteChatFiles}>Delete all…</Button>
  </Row>
</Group>

<Group title="Local API" id="settings-local-api">
  <Row setting="local-api">
    <Toggle
      bind:checked={cfg.bridgeEnabled}
      label="Let apps on this PC use Yap's data"
      desc="Scripts and AI apps on this PC can read your notes, meetings and history while Yap runs"
      hint="Loopback only, with a token in ~/.yap/cli-bridge.json. AI apps added in AI apps (MCP) need it."
      onchange={onBridge}
    />
  </Row>
</Group>

<Group title="Logs and data" id="settings-logs">
  <Row setting="debug-logging">
    <Toggle
      bind:checked={cfg.debugLogging}
      label="Debug logging"
      desc={cfg.debugLogging ? 'Writing extra detail: turn it off when you’re done' : 'More detail in the log, for a bug report'}
      hint="Logs never hold API keys or what you dictate, type or ask. With Debug logging on they also hold your dictations and the AI’s text: turn it off, or skim the log, before sharing one."
    />
  </Row>
  <Row label="Log file" desc={logName || 'No log yet'} setting="logs">
    {#if logInfo?.file}
      <Button variant="ghost" size="sm" onclick={copyLogPath}>{copied ? 'Copied' : 'Copy path'}</Button>
    {/if}
    <Button variant="secondary" size="sm" onclick={() => invoke('open_logs_folder').catch(() => {})}>Open logs folder</Button>
  </Row>
  <Row label="Data folder" setting="data-folder">
    {#snippet desc()}
      Settings, notes, models and history live in
      {#if portable}the <code>Data</code> folder next to <code>yap.exe</code> (portable){:else}<code>%APPDATA%\yap</code>{/if}
    {/snippet}
  </Row>
</Group>

<!-- Download your data, Reset app (privacy/export.rs, reset.rs): a chunk of
     its own, so the main window's stays small. -->
{#await import('./YourData.svelte') then { default: YourData }}
  <YourData />
{/await}
{/if}

<style>
  .leaves {
    display: flex;
    flex-direction: column;
  }
  .leave {
    display: grid;
    grid-template-columns: 190px minmax(0, 1fr) 28px;
    align-items: center;
    column-gap: 16px;
    min-height: 44px;
    padding: 8px 0;
    border-top: 1px solid var(--yap-rule);
  }
  .leave:first-child {
    border-top: none;
  }
  .what {
    font-size: 13px;
    font-weight: 560;
    color: var(--yap-fg);
  }
  .where {
    font-size: 12.5px;
    line-height: 1.45;
    color: var(--yap-muted);
  }
  .open {
    display: inline-grid;
    place-items: center;
    width: 28px;
    height: 28px;
    border: none;
    border-radius: var(--yap-r);
    background: none;
    color: var(--yap-fg-62);
    cursor: pointer;
  }
  .open:hover {
    background: var(--yap-raised-soft);
    color: var(--yap-fg);
  }
  .open:focus-visible {
    outline: none;
    box-shadow: var(--yap-focus);
  }
  .open svg {
    width: 15px;
    height: 15px;
  }
  code {
    font-family: ui-monospace, Consolas, monospace;
    font-size: 11.5px;
    padding: 1px 5px;
    border-radius: 4px;
    background: var(--yap-raised-soft);
    border: 1px solid var(--yap-border-subtle);
    color: var(--yap-fg-80);
  }
  /* Screen recordings' folder: its buttons side by side. */
  .recbtns {
    display: flex;
    flex-wrap: wrap;
    justify-content: flex-end;
    gap: 6px;
  }
</style>
