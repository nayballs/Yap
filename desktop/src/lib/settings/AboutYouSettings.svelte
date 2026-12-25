<script>
  // Settings → General → Language and region, and About you (ai/about_you.rs,
  // 2026-10-21): what Yap tells the AI models about the person, so an answer
  // fits where they are (a tester's "It keeps finding things in dollars…").
  // - "Region" (one picker since 2026-10-22, the maintainer: "all of that should be
  //   covered in the region selector only"): "Automatic: United Kingdom
  //   (from Windows)" — Windows' home location — or any country
  //   (cfg.regionCountry, '' = Automatic). Its currency, units, language and
  //   spelling follow it; the time zone is always the PC's. Its line says
  //   what follows: "Prices in £ · miles and °C · British spelling · UK time".
  // - "What should Yap call you?" (cfg.aboutName; dictation spells it too,
  //   its line says how: memory/vocab.rs `own_name`) and "Anything the AI
  //   should know about you" (cfg.aboutMe, ≤ 300 characters);
  // - "Your birthday" (cfg.aboutBirthday, "MM-DD", 25 Dec 2026): a day and a
  //   month, no year; only Chat's greeting reads it ("Happy birthday, Sam",
  //   core/greeting.js), never told to an AI model;
  // - "See what the AI is told": the block itself, as it reads now;
  // - where it goes, in one line, and the way to Privacy & data.
  // The spelling's off switch is in Language Models → Dictation cleanup
  // (RegionSpelling.svelte).
  //
  //   cfg:  Settings' config $state. Auto-save does the saving.
  //   goto: opens another Settings page ("privacy").
  import { invoke } from '@tauri-apps/api/core';
  import Group from '../ui/Group.svelte';
  import Row from '../ui/Row.svelte';
  import Select from '../ui/Select.svelte';
  import Input from '../ui/Input.svelte';
  import Textarea from '../ui/Textarea.svelte';

  let { cfg, goto = null } = $props();
  let status = $state(null);
  let showPrompt = $state(false);

  // Re-read as the fields change (Settings' copy, before its auto-save): what
  // follows from the region, and the prompt.
  $effect(() => {
    const overrides = {
      regionCountry: cfg.regionCountry ?? '',
      aboutName: cfg.aboutName ?? '',
      aboutMe: cfg.aboutMe ?? '',
    };
    let stale = false;
    invoke('about_you_status', { overrides })
      .then((s) => {
        if (!stale) status = s;
      })
      .catch(() => {});
    return () => {
      stale = true;
    };
  });

  const windowsCountry = $derived(status?.windows?.countryName);
  const regionOptions = $derived([
    {
      value: '',
      label: windowsCountry ? `Automatic: ${windowsCountry} (from Windows)` : "Automatic (Windows doesn't say)",
    },
    ...[...(status?.countries ?? [])]
      .sort((a, b) => a.name.localeCompare(b.name))
      .map((c) => ({ value: c.code, label: c.name })),
  ]);
  const follows = $derived(
    !status ? '…' : status.summary || 'Pick your country, so answers come with your prices and units',
  );

  // What dictation does with the name (ai/about_you.rs `nameHint`).
  const nameInDictation = $derived(
    status?.nameHint === 'fixed'
      ? 'Dictation spells it this way too, and fixes near-misses of it.'
      : status?.nameHint === 'prompt'
        ? 'Whisper models are told how to spell it when you dictate.'
        : '',
  );

  // The birthday as a day and a month ("MM-DD" in the config; '' none). Picking
  // one with the other unset waits for both; "Not set" in either clears it.
  const MONTHS = ['January', 'February', 'March', 'April', 'May', 'June', 'July', 'August', 'September', 'October', 'November', 'December'];
  const saved = $derived(/^(\d{2})-(\d{2})$/.exec(cfg.aboutBirthday ?? ''));
  let bMonth = $state('');
  let bDay = $state('');
  $effect(() => {
    // Follow the config (Settings opening, a Reset) when it holds a whole day.
    if (saved) {
      bMonth = String(Number(saved[1]));
      bDay = String(Number(saved[2]));
    }
  });
  const monthOptions = [{ value: '', label: 'Month' }, ...MONTHS.map((m, i) => ({ value: String(i + 1), label: m }))];
  // Every day the month can have (29 February included: greeted on the 28th in other years).
  const dayOptions = $derived([
    { value: '', label: 'Day' },
    ...Array.from({ length: bMonth ? new Date(2024, Number(bMonth), 0).getDate() : 31 }, (_, i) => ({ value: String(i + 1), label: String(i + 1) })),
  ]);
  function setBirthday() {
    if (bMonth && bDay && Number(bDay) > new Date(2024, Number(bMonth), 0).getDate()) bDay = '';
    cfg.aboutBirthday = bMonth && bDay ? `${bMonth.padStart(2, '0')}-${bDay.padStart(2, '0')}` : '';
  }

  const aboutMax = $derived(status?.aboutMax ?? 300);
  const aboutLen = $derived([...(cfg.aboutMe ?? '')].length);
</script>

<Group title="Language and region" id="settings-language">
  <Row
    label="Region"
    hint="Prices come in your currency, distances in your units and spelling your way. Times always follow this PC's clock."
    setting="region"
  >
    {#snippet desc()}<span data-testid="region-follows">{follows}</span>{/snippet}
    <Select bind:value={cfg.regionCountry} options={regionOptions} ariaLabel="Region" wide />
  </Row>
</Group>

<Group title="About you" id="settings-about-you" desc="What the AI keeps in mind when it answers. Optional.">
  <!-- Your name in dictation too (memory/vocab.rs `own_name`): never an entry to manage. -->
  <Row label="What should Yap call you?" setting="about-name" desc={nameInDictation}>
    <div class="name">
      <Input
        bind:value={cfg.aboutName}
        placeholder="Your first name"
        maxlength={status?.nameMax ?? 60}
        ariaLabel="What should Yap call you?"
      />
    </div>
  </Row>
  <Row
    label="Your birthday"
    setting="about-birthday"
    desc="Chat wishes you a happy birthday on the day. Only the day and month, kept on this PC and never told to the AI."
  >
    <div class="birthday" data-testid="about-birthday">
      <Select bind:value={bDay} options={dayOptions} onchange={(v) => { bDay = v ?? ''; setBirthday(); }} ariaLabel="Birthday: day" fill />
      <Select bind:value={bMonth} options={monthOptions} onchange={(v) => { bMonth = v ?? ''; setBirthday(); }} ariaLabel="Birthday: month" fill />
    </div>
  </Row>
  <Row setting="about-me">
    <div class="about">
      <div class="head">
        <span class="label" id="about-me-label">Anything the AI should know about you</span>
        <span class="count" class:full={aboutLen >= aboutMax}>{aboutLen}/{aboutMax}</span>
      </div>
      <Textarea
        bind:value={cfg.aboutMe}
        rows={3}
        maxlength={aboutMax}
        placeholder="I'm a teacher in Bristol and I run at weekends"
        ariaLabel="Anything the AI should know about you"
      />
      <p class="privacy">
        Kept on this PC, and sent only to the AI model you use with each question: never sent to Yap.
        <button type="button" class="set-link" aria-expanded={showPrompt} onclick={() => (showPrompt = !showPrompt)}>
          {showPrompt ? 'Hide what the AI is told' : 'See what the AI is told'}
        </button>
        {#if goto}
          · <button type="button" class="set-link" onclick={() => goto('privacy#leaves')}>Privacy & data</button>
        {/if}
      </p>
      {#if showPrompt && status}
        <p class="prompt" aria-label="What the AI is told">{status.prompt}</p>
      {/if}
    </div>
  </Row>
</Group>

<style>
  .about {
    display: flex;
    flex-direction: column;
    gap: 8px;
    width: 100%;
  }
  .name {
    width: var(--yap-select-w-wide);
  }
  .birthday {
    display: grid;
    grid-template-columns: 5fr 9fr;
    gap: 8px;
    width: var(--yap-select-w-wide);
  }
  .head {
    display: flex;
    justify-content: space-between;
    align-items: baseline;
    gap: 12px;
  }
  .label {
    font-size: 13.5px;
    font-weight: 560;
    color: var(--yap-fg);
  }
  .privacy,
  .count {
    margin: 0;
    font-size: 12.5px;
    line-height: 1.5;
    color: var(--yap-muted);
  }
  .count {
    font-variant-numeric: tabular-nums;
  }
  .count.full {
    color: var(--yap-danger);
    font-weight: 600;
  }
  .prompt {
    margin: 0;
    padding: 10px 12px;
    border: 1px solid var(--yap-border-subtle);
    border-radius: var(--yap-r);
    background: var(--yap-s2);
    font-size: 12.5px;
    line-height: 1.55;
    color: var(--yap-fg);
    white-space: pre-wrap;
  }
</style>
