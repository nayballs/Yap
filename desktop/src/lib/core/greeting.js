// **Chat's start screen greeting** (views/chat/ChatThread.svelte, 16 Nov 2026,
// after the Claude app's new-chat screen): "Afternoon, Sam" by the local time,
// with the name About you gives (Settings → General → About you, `aboutName`;
// none: "Good afternoon"). Mostly plain; a small warm set late at night and
// very early, and now and then a weekend touch. One line per day and time band
// (`seedOf`), so it never changes from one render to the next. Pure.
//
// **The day itself** (25 Dec 2026, the maintainer: "Merry Christmas, Nathan…
// greetings on relevant season days… if you put down your birthday… happy
// birthday"): on a day that means something the line says so, all day long —
// your birthday (About you's `aboutBirthday`, "MM-DD", only ever used here),
// Christmas, New Year, Easter, Halloween, the solstices and equinoxes (by the
// hemisphere), a few your region keeps (Bonfire Night, Thanksgiving…) and the
// fun and geeky ones (May the Fourth, Pi Day, Towel Day, Friday the 13th).
// Every line is something a person would say to you out loud ("Merry Christmas,
// Sam", "Working late, Sam?"), never a caption ("Christmas morning, Sam":
// the maintainer, 25 Dec 2026). December's run-up has a festive line
// now and then. `occasionOf` picks the day's one; `place` says where you are.

/** The time bands, by the local hour: [band, from hour, to hour (exclusive)]. */
const BANDS = [
  ['late', 0, 5],
  ['early', 5, 7],
  ['morning', 7, 12],
  ['afternoon', 12, 18],
  ['evening', 18, 23],
  ['late', 23, 24],
];

/** Each band's lines: `named` with `{name}` in it, `plain` without a name. */
const LINES = {
  morning: [{ named: 'Morning, {name}', plain: 'Good morning' }],
  afternoon: [{ named: 'Afternoon, {name}', plain: 'Good afternoon' }],
  evening: [{ named: 'Evening, {name}', plain: 'Good evening' }],
  // Late at night (23:00–04:59): warm and short, never about sleep.
  late: [
    { named: 'Burning the midnight oil, {name}?', plain: 'Burning the midnight oil?' },
    { named: 'Still up, {name}?', plain: 'Still up?' },
    { named: 'Late one tonight, {name}?', plain: 'Late one tonight?' },
    { named: 'Working late, {name}?', plain: 'Working late?' },
  ],
  // Very early (05:00–06:59).
  early: [
    { named: 'Early start today, {name}?', plain: 'Early start today?' },
    { named: "You're up early, {name}", plain: "You're up early" },
    { named: 'Getting a head start, {name}?', plain: 'Getting a head start?' },
  ],
};

/**
 * Where the person is, for the days a region keeps and which half of the world
 * has summer in June: `{ region: 'GB', south: false }`. From the region About you
 * names, else the app's language ("en-GB"), and the PC's time zone. Pure but for
 * its defaults.
 */
export function greetPlace(regionCountry = '', language = typeof navigator !== 'undefined' ? navigator.language : '', timeZone = zoneNow()) {
  const fromLang = /^[a-z]{2,3}[-_]([A-Z]{2})\b/i.exec(String(language || ''))?.[1] ?? '';
  const region = String(regionCountry || fromLang || '').toUpperCase();
  return { region, south: SOUTH_REGIONS.has(region) || SOUTH_ZONES.test(String(timeZone || '')) };
}

function zoneNow() {
  try {
    return Intl.DateTimeFormat().resolvedOptions().timeZone || '';
  } catch {
    return '';
  }
}

/** Countries wholly or mostly south of the equator (their summer is December's). */
const SOUTH_REGIONS = new Set(['AU', 'NZ', 'ZA', 'AR', 'CL', 'UY', 'PY', 'BO', 'PE', 'BR', 'NA', 'BW', 'ZW', 'MZ', 'MG', 'LS', 'SZ', 'FJ']);
const SOUTH_ZONES = /^(Australia|Antarctica)\/|^Pacific\/(Auckland|Chatham|Fiji)$|^America\/(Argentina|Santiago|Montevideo|Asuncion|Sao_Paulo|La_Paz|Lima)|^Africa\/(Johannesburg|Maputo|Harare|Windhoek|Gaborone|Maseru)$|^Indian\/Antananarivo$/;

/** "MM-DD" from About you's birthday, or '' when it isn't a real day. */
export function birthdayOf(value) {
  const m = /^(\d{1,2})-(\d{1,2})$/.exec(String(value ?? '').trim());
  if (!m) return '';
  const month = Number(m[1]);
  const day = Number(m[2]);
  if (month < 1 || month > 12 || day < 1 || day > new Date(2024, month, 0).getDate()) return '';
  return `${String(month).padStart(2, '0')}-${String(day).padStart(2, '0')}`;
}

/** Easter Sunday of `year` (Western; the Anonymous Gregorian algorithm), local midnight. */
export function easterOf(year) {
  const a = year % 19;
  const b = Math.floor(year / 100);
  const c = year % 100;
  const d = Math.floor(b / 4);
  const e = b % 4;
  const f = Math.floor((b + 8) / 25);
  const g = Math.floor((b - f + 1) / 3);
  const h = (19 * a + b - d - g + 15) % 30;
  const i = Math.floor(c / 4);
  const k = c % 4;
  const l = (32 + 2 * e + 2 * i - h - k) % 7;
  const m = Math.floor((a + 11 * h + 22 * l) / 451);
  const month = Math.floor((h + l - 7 * m + 114) / 31);
  const day = ((h + l - 7 * m + 114) % 31) + 1;
  return new Date(year, month - 1, day);
}

/**
 * The day (local) of `year`'s equinox or solstice: which 0 March, 1 June,
 * 2 September, 3 December. Meeus' mean formulas (Astronomical Algorithms ch. 27,
 * years 2000–3000): within minutes, so the day is right but for a moment near midnight.
 */
export function seasonDay(year, which) {
  const at = seasonMoment(year, which);
  return new Date(at.getFullYear(), at.getMonth(), at.getDate());
}

/** The moment of `year`'s equinox or solstice (seasonDay's `which`), as a Date. */
export function seasonMoment(year, which) {
  const Y = (year - 2000) / 1000;
  const k = [
    [2451623.80984, 365242.37404, 0.05169, -0.00411, -0.00057],
    [2451716.56767, 365241.62603, 0.00325, 0.00888, -0.0003],
    [2451810.21715, 365242.01767, -0.11575, 0.00337, 0.00078],
    [2451900.05952, 365242.74049, -0.06223, -0.00823, 0.00032],
  ][which];
  const jde = k[0] + k[1] * Y + k[2] * Y ** 2 + k[3] * Y ** 3 + k[4] * Y ** 4;
  return new Date((jde - 2440587.5) * 86400000);
}

const sameDay = (a, b) => a.getFullYear() === b.getFullYear() && a.getMonth() === b.getMonth() && a.getDate() === b.getDate();
const plusDays = (d, n) => new Date(d.getFullYear(), d.getMonth(), d.getDate() + n);
/** The `nth` (1-based) `weekday` (0 Sunday) of `month` (0-based) in `year`; nth -1: the last. */
function nthWeekday(year, month, weekday, nth) {
  if (nth < 0) {
    const last = new Date(year, month + 1, 0);
    return plusDays(last, -((last.getDay() - weekday + 7) % 7));
  }
  const first = new Date(year, month, 1);
  return plusDays(first, ((weekday - first.getDay() + 7) % 7) + 7 * (nth - 1));
}

/** A line: `named` with `{name}` in it, `plain` without (`{year}`: the year). */
const L = (named, plain) => ({ named, plain });

/**
 * The days that change the line, first match wins. Each: `id`, `on(date, place)`,
 * and its lines — `all`, or by band (`morning`…; a band not listed takes `all`).
 */
const OCCASIONS = [
  {
    id: 'birthday',
    // 29 February's, on the 28th in a year without one.
    on: (d, p) => {
      if (!p.birthday) return false;
      const today = `${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
      const leap = new Date(d.getFullYear(), 1, 29).getMonth() === 1;
      return p.birthday === today || (p.birthday === '02-29' && !leap && today === '02-28');
    },
    all: [L('Happy birthday, {name}', 'Happy birthday'), L('Many happy returns, {name}', 'Many happy returns')],
  },
  {
    id: 'christmas',
    on: (d) => d.getMonth() === 11 && d.getDate() === 25,
    all: [L('Merry Christmas, {name}', 'Merry Christmas')],
    morning: [L('Merry Christmas, {name}', 'Merry Christmas'), L('Morning, {name}. Merry Christmas', 'Good morning, and Merry Christmas')],
    afternoon: [L('Merry Christmas, {name}', 'Merry Christmas'), L('Having a good Christmas, {name}?', 'Having a good Christmas?')],
    evening: [L('Merry Christmas, {name}', 'Merry Christmas'), L("Hope you've had a lovely Christmas, {name}", "Hope you've had a lovely Christmas")],
  },
  {
    id: 'christmas-eve',
    on: (d) => d.getMonth() === 11 && d.getDate() === 24,
    all: [L('Happy Christmas Eve, {name}', 'Happy Christmas Eve'), L('Nearly Christmas, {name}', 'Nearly Christmas')],
    evening: [L('Happy Christmas Eve, {name}', 'Happy Christmas Eve'), L('Not long now, {name}', 'Not long now')],
    late: [L('Not long now, {name}', 'Not long now')],
  },
  {
    id: 'boxing-day',
    on: (d, p) => d.getMonth() === 11 && d.getDate() === 26 && ['GB', 'AU', 'NZ', 'CA', 'ZA'].includes(p.region),
    all: [L('Happy Boxing Day, {name}', 'Happy Boxing Day')],
  },
  {
    id: 'new-year',
    on: (d) => d.getMonth() === 0 && d.getDate() === 1,
    all: [L('Happy New Year, {name}', 'Happy New Year'), L("Here's to {year}, {name}", "Here's to {year}")],
  },
  {
    id: 'new-years-eve',
    on: (d) => d.getMonth() === 11 && d.getDate() === 31,
    all: [L("Happy New Year's Eve, {name}", "Happy New Year's Eve"), L('Last day of the year, {name}', 'Last day of the year')],
    evening: [L("Happy New Year's Eve, {name}", "Happy New Year's Eve"), L('Big night tonight, {name}?', 'Big night tonight?')],
    late: [L('Counting down, {name}?', 'Counting down?')],
  },
  {
    id: 'easter',
    on: (d) => sameDay(d, easterOf(d.getFullYear())),
    all: [L('Happy Easter, {name}', 'Happy Easter')],
  },
  { id: 'halloween', on: (d) => d.getMonth() === 9 && d.getDate() === 31, all: [L('Happy Halloween, {name}', 'Happy Halloween')], evening: [L('Happy Halloween, {name}', 'Happy Halloween'), L('Trick or treat, {name}?', 'Trick or treat?')] },
  { id: 'valentines', on: (d) => d.getMonth() === 1 && d.getDate() === 14, all: [L("Happy Valentine's Day, {name}", "Happy Valentine's Day")] },
  { id: 'st-patricks', on: (d) => d.getMonth() === 2 && d.getDate() === 17, all: [L("Happy St Patrick's Day, {name}", "Happy St Patrick's Day")] },
  {
    id: 'pancake-day',
    on: (d, p) => ['GB', 'IE', 'AU', 'NZ'].includes(p.region) && sameDay(d, plusDays(easterOf(d.getFullYear()), -47)),
    all: [L('Happy Pancake Day, {name}', 'Happy Pancake Day')],
  },
  { id: 'bonfire-night', on: (d, p) => p.region === 'GB' && d.getMonth() === 10 && d.getDate() === 5, all: [L('Happy Bonfire Night, {name}', 'Happy Bonfire Night')] },
  { id: 'thanksgiving', on: (d, p) => p.region === 'US' && sameDay(d, nthWeekday(d.getFullYear(), 10, 4, 4)), all: [L('Happy Thanksgiving, {name}', 'Happy Thanksgiving')] },
  { id: 'thanksgiving-ca', on: (d, p) => p.region === 'CA' && sameDay(d, nthWeekday(d.getFullYear(), 9, 1, 2)), all: [L('Happy Thanksgiving, {name}', 'Happy Thanksgiving')] },
  { id: 'fourth-of-july', on: (d, p) => p.region === 'US' && d.getMonth() === 6 && d.getDate() === 4, all: [L('Happy Fourth of July, {name}', 'Happy Fourth of July')] },
  { id: 'canada-day', on: (d, p) => p.region === 'CA' && d.getMonth() === 6 && d.getDate() === 1, all: [L('Happy Canada Day, {name}', 'Happy Canada Day')] },
  { id: 'australia-day', on: (d, p) => p.region === 'AU' && d.getMonth() === 0 && d.getDate() === 26, all: [L('Happy Australia Day, {name}', 'Happy Australia Day')] },
  // The seasons turning, by the half of the world you're in.
  {
    id: 'spring',
    on: (d, p) => sameDay(d, seasonDay(d.getFullYear(), p.south ? 2 : 0)),
    all: [L('Happy first day of spring, {name}', 'Happy first day of spring')],
  },
  {
    id: 'longest-day',
    on: (d, p) => sameDay(d, seasonDay(d.getFullYear(), p.south ? 3 : 1)),
    all: [L("It's the longest day, {name}", "It's the longest day of the year"), L('Happy midsummer, {name}', 'Happy midsummer')],
  },
  {
    id: 'autumn',
    on: (d, p) => sameDay(d, seasonDay(d.getFullYear(), p.south ? 0 : 2)),
    all: [L('Happy first day of autumn, {name}', 'Happy first day of autumn')],
    fall: [L('Happy first day of fall, {name}', 'Happy first day of fall')],
  },
  {
    id: 'shortest-day',
    on: (d, p) => sameDay(d, seasonDay(d.getFullYear(), p.south ? 1 : 3)),
    all: [L("It's the shortest day, {name}", "It's the shortest day of the year"), L('Happy winter solstice, {name}', 'Happy winter solstice')],
  },
  // Just for fun, and the geeky days (25 Dec 2026, the maintainer: "May the Fourth be with you and geeky greetings").
  { id: 'leap-day', on: (d) => d.getMonth() === 1 && d.getDate() === 29, all: [L('Happy leap day, {name}', 'Happy leap day')] },
  { id: 'pi-day', on: (d) => d.getMonth() === 2 && d.getDate() === 14, all: [L('Happy Pi Day, {name}', 'Happy Pi Day')] },
  { id: 'first-contact-day', on: (d) => d.getMonth() === 3 && d.getDate() === 5, all: [L('Live long and prosper, {name}', 'Live long and prosper')] },
  { id: 'may-the-fourth', on: (d) => d.getMonth() === 4 && d.getDate() === 4, all: [L('May the Fourth be with you, {name}', 'May the Fourth be with you')] },
  { id: 'revenge-of-the-fifth', on: (d) => d.getMonth() === 4 && d.getDate() === 5, all: [L('Happy Revenge of the Fifth, {name}', 'Happy Revenge of the Fifth')] },
  { id: 'towel-day', on: (d) => d.getMonth() === 4 && d.getDate() === 25, all: [L("Don't forget your towel, {name}", "Don't forget your towel")] },
  { id: 'tau-day', on: (d) => d.getMonth() === 5 && d.getDate() === 28, all: [L('Happy Tau Day, {name}', 'Happy Tau Day')] },
  { id: 'sysadmin-day', on: (d) => sameDay(d, nthWeekday(d.getFullYear(), 6, 5, -1)), all: [L('Happy Sysadmin Day, {name}', 'Happy Sysadmin Day')] },
  // The 256th day of the year: 13 September, the 12th in a leap year.
  { id: 'programmers-day', on: (d) => sameDay(d, new Date(d.getFullYear(), 0, 256)), all: [L("Happy Programmers' Day, {name}", "Happy Programmers' Day")] },
  { id: 'pirate-day', on: (d) => d.getMonth() === 8 && d.getDate() === 19, all: [L('Ahoy there, {name}', 'Ahoy there')] },
  { id: 'hobbit-day', on: (d) => d.getMonth() === 8 && d.getDate() === 22, all: [L('Happy Hobbit Day, {name}', 'Happy Hobbit Day')], morning: [L('Time for second breakfast, {name}?', 'Time for second breakfast?')] },
  { id: 'ada-lovelace-day', on: (d) => sameDay(d, nthWeekday(d.getFullYear(), 9, 2, 2)), all: [L('Happy Ada Lovelace Day, {name}', 'Happy Ada Lovelace Day')] },
  { id: 'mole-day', on: (d) => d.getMonth() === 9 && d.getDate() === 23, all: [L('Happy Mole Day, {name}', 'Happy Mole Day')] },
  { id: 'fibonacci-day', on: (d) => d.getMonth() === 10 && d.getDate() === 23, all: [L('Happy Fibonacci Day, {name}', 'Happy Fibonacci Day')] },
  { id: 'friday-13th', on: (d) => d.getDay() === 5 && d.getDate() === 13, all: [L("It's Friday the 13th, {name}", "It's Friday the 13th")], late: null },
];

/** December's run-up (1st–23rd): now and then, a festive line instead of the plain one. */
const FESTIVE = [L("'Tis the season, {name}", "'Tis the season"), L('Feeling festive, {name}?', 'Feeling festive?')];

/**
 * The day's occasion at local time `date`, or null: `{ id, lines }`. `place` is
 * greetPlace()'s, with `birthday` ("MM-DD") when About you has one. A band an
 * occasion sets to null keeps the hour's own line (Friday the 13th at 2 am).
 */
export function occasionOf(date = new Date(), place = {}, band = greetingBand(date)) {
  for (const o of OCCASIONS) {
    if (!o.on(date, place)) continue;
    let lines = o[band] === undefined ? o.all : o[band];
    if (lines === null) return null;
    if (o.fall && (place.region === 'US' || place.region === 'CA')) lines = o.fall;
    return { id: o.id, lines: lines.map((l) => ({ named: l.named.replaceAll('{year}', String(date.getFullYear())), plain: l.plain.replaceAll('{year}', String(date.getFullYear())) })) };
  }
  return null;
}

/** Every occasion's id (for tests and the docs). */
export const occasionIds = () => OCCASIONS.map((o) => o.id);

const DAYS = ['Sunday', 'Monday', 'Tuesday', 'Wednesday', 'Thursday', 'Friday', 'Saturday'];

/** The name to greet: About you's, on one line, at most 40 characters (cut at a word). '' for none. */
export function greetName(name) {
  const one = String(name ?? '')
    .replace(/\s+/g, ' ')
    .trim();
  if (one.length <= 40) return one;
  const cut = one.slice(0, 40);
  const space = cut.lastIndexOf(' ');
  return (space > 0 ? cut.slice(0, space) : cut).trim();
}

/** The band of local time `date`: 'late' | 'early' | 'morning' | 'afternoon' | 'evening'. */
export function greetingBand(date = new Date()) {
  const h = date.getHours();
  return BANDS.find(([, from, to]) => h >= from && h < to)[0];
}

/**
 * The day and band a greeting is picked for: one night is one night — after
 * midnight it's still the evening before's ("2026-11-14:late" at 01:30 on the 15th).
 */
export function seedOf(date = new Date()) {
  const band = greetingBand(date);
  const d = new Date(date.getFullYear(), date.getMonth(), date.getDate() - (band === 'late' && date.getHours() < 5 ? 1 : 0));
  const day = `${d.getFullYear()}-${String(d.getMonth() + 1).padStart(2, '0')}-${String(d.getDate()).padStart(2, '0')}`;
  return `${day}:${band}`;
}

/** FNV-1a: a small, steady number from a string. */
function hash(s) {
  let h = 0x811c9dc5;
  for (let i = 0; i < s.length; i += 1) {
    h ^= s.charCodeAt(i);
    h = Math.imul(h, 0x01000193) >>> 0;
  }
  return h;
}

/**
 * The greeting for `name` (About you's, or '') at local time `date`:
 * `{ text, band }`, and `occasion` (its id) on a day that has one. `place`:
 * greetPlace()'s, with `birthday`; none (the default) keeps to the days every
 * region shares. The same day and band always give the same line.
 */
export function greetingFor(name, date = new Date(), place = {}) {
  const who = greetName(name);
  const band = greetingBand(date);
  const seed = seedOf(date);
  const occasion = occasionOf(date, { ...place, birthday: birthdayOf(place.birthday) }, band);
  if (occasion) {
    const line = occasion.lines[hash(`${seed}:${occasion.id}`) % occasion.lines.length];
    return { text: who ? line.named.replace('{name}', who) : line.plain, band, occasion: occasion.id };
  }
  let lines = LINES[band];
  // December's run-up, one day-and-band in three or so: "'Tis the season, Sam".
  if (date.getMonth() === 11 && date.getDate() <= 23 && band !== 'late' && hash(`${seed}:festive`) % 3 === 0) {
    lines = FESTIVE;
  }
  // A weekend's morning or afternoon, one day in three or so: "Happy Saturday, Sam".
  const day = date.getDay();
  if ((day === 0 || day === 6) && (band === 'morning' || band === 'afternoon') && hash(`${seed}:weekend`) % 3 === 0) {
    lines = [{ named: `Happy ${DAYS[day]}, {name}`, plain: `Happy ${DAYS[day]}` }];
  }
  const line = lines[hash(seed) % lines.length];
  return { text: who ? line.named.replace('{name}', who) : line.plain, band };
}

/** Every line a band can give, named and plain (for tests and the docs). */
export function greetingLines(band) {
  return (LINES[band] || []).map((l) => ({ ...l }));
}
