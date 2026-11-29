#!/usr/bin/env node
// Validates /content: JSON Schema (2020-12), referential integrity, i18n, source IDs,
// banned terms and STYLE_GUIDE idiomatic constraints that can be checked on static data.
// Usage: node tools/validate-content.mjs [--quiet]
import { readFileSync, readdirSync, existsSync, statSync } from 'node:fs';
import { join, relative, dirname } from 'node:path';
import { fileURLToPath } from 'node:url';
import Ajv2020 from 'ajv/dist/2020.js';
import addFormats from 'ajv-formats';

const ROOT = join(dirname(fileURLToPath(import.meta.url)), '..');
const CONTENT = join(ROOT, 'content');
const quiet = process.argv.includes('--quiet');
const errors = [];
const warn = [];
const err = (file, msg) => errors.push(`${relative(ROOT, file)}: ${msg}`);
const load = (p) => {
  try { return JSON.parse(readFileSync(p, 'utf8')); }
  catch (e) { err(p, `invalid JSON: ${e.message}`); return null; }
};
const walk = (dir) => readdirSync(dir).flatMap((n) => {
  const p = join(dir, n);
  return statSync(p).isDirectory() ? walk(p) : [p];
});

// ---------- schemas ----------
const ajv = new Ajv2020({ allErrors: true, strict: false });
addFormats(ajv);
const schemaDir = join(CONTENT, 'schema');
for (const f of readdirSync(schemaDir)) ajv.addSchema(load(join(schemaDir, f)), f);
const S = (name) => ajv.getSchema(name);
const check = (schemaName, file, doc) => {
  const v = S(schemaName);
  if (!v(doc)) for (const e of v.errors) err(file, `schema ${schemaName} ${e.instancePath || '/'} ${e.message}${e.params && e.params.allowedValues ? ' ' + JSON.stringify(e.params.allowedValues) : ''}`);
};

// ---------- sources ----------
const sourcesMd = readFileSync(join(ROOT, 'docs', 'SOURCES.md'), 'utf8');
const sourceIds = new Set([...sourcesMd.matchAll(/^\|\s*(S\d{2,3})\s*\|/gm)].map((m) => m[1]));
const checkSources = (file, ids, where) => {
  for (const id of ids || []) if (!sourceIds.has(id)) err(file, `${where}: unknown source ${id} (not in docs/SOURCES.md)`);
};

// ---------- manifest ----------
const manifestPath = join(CONTENT, 'manifest.json');
const manifest = load(manifestPath);
check('manifest.schema.json', manifestPath, manifest);

// ---------- feedback ----------
const feedbackPath = join(CONTENT, manifest.feedback);
const feedback = load(feedbackPath);
check('feedback.schema.json', feedbackPath, feedback);
for (const [code, m] of Object.entries(feedback.messages)) {
  const declared = new Set(m.placeholders || []);
  for (const lang of ['it', 'en']) {
    const used = new Set([...m[lang].matchAll(/\{(\w+)\}/g)].map((x) => x[1]));
    for (const u of used) if (!declared.has(u)) err(feedbackPath, `${code}.${lang}: placeholder {${u}} not declared`);
    for (const d of declared) if (!used.has(d)) err(feedbackPath, `${code}.${lang}: declared placeholder {${d}} unused`);
  }
}

// ---------- generators ----------
const gens = {}; // namespace -> doc
for (const rel of manifest.generators) {
  const p = join(CONTENT, rel);
  if (!existsSync(p)) { err(manifestPath, `generator file missing: ${rel}`); continue; }
  const doc = load(p);
  check('generators.schema.json', p, doc);
  checkSources(p, doc.sources, 'sources');
  if (gens[doc.namespace]) err(p, `duplicate namespace ${doc.namespace}`);
  gens[doc.namespace] = { ...doc, __file: p };
}
const table = (ref) => { // "ns:table"
  const [ns, t] = ref.split(':');
  return gens[ns]?.data?.[t];
};
const styleIds = new Set([...readFileSync(join(ROOT, 'docs', 'STYLE_GUIDE.md'), 'utf8').matchAll(/\[(C-\d{2})\]/g)].map((m) => m[1]));
for (const g of Object.values(gens)) {
  for (const gen of g.generators) {
    for (const c of gen.constraints) if (!styleIds.has(c)) err(g.__file, `${gen.id}: constraint ${c} not defined in STYLE_GUIDE.md`);
    for (const [pname, spec] of Object.entries(gen.params)) {
      if (spec.dataRef && !table(spec.dataRef)) err(g.__file, `${gen.id}.${pname}: dataRef ${spec.dataRef} not found`);
    }
  }
}

// ---------- music theory checks on generator data ----------
const PITCH = gens.pitch.data;
const BASE = { 1: 0, 2: 2, 3: 4, 4: 5, 5: 7, 6: 9, 7: 11, 8: 12, 9: 14, 10: 16, 11: 17, 12: 19, 13: 21 };
const PERFECT = new Set([1, 4, 5, 8, 11, 12]);
for (const [id, iv] of Object.entries(PITCH.intervals)) {
  const base = BASE[iv.number];
  const off = PERFECT.has(iv.number)
    ? { P: 0, A: 1, d: -1 }[iv.quality]
    : { M: 0, m: -1, A: 1, d: -2 }[iv.quality];
  if (off === undefined) err(gens.pitch.__file, `interval ${id}: quality ${iv.quality} invalid for number ${iv.number}`);
  else if (base + off !== iv.semitones) err(gens.pitch.__file, `interval ${id}: expected ${base + off} semitones, found ${iv.semitones}`);
}
const DEG = /^(b|#)?([1-9]|1[0-3])$/;
for (const [id, sc] of Object.entries(PITCH.scales)) {
  if (sc.degrees[0] !== '1') err(gens.pitch.__file, `scale ${id}: must start on 1`);
  for (const d of sc.degrees) if (!DEG.test(d)) err(gens.pitch.__file, `scale ${id}: bad degree ${d}`);
}
const NOTE = /^([A-G])(b|#)?(-?\d)$/;
const LETTER_PC = { C: 0, D: 2, E: 4, F: 5, G: 7, A: 9, B: 11 };
const midi = (n) => {
  const m = NOTE.exec(n);
  if (!m) return null;
  return 12 * (Number(m[3]) + 1) + LETTER_PC[m[1]] + (m[2] === '#' ? 1 : m[2] === 'b' ? -1 : 0);
};
for (const [id, k] of Object.entries(PITCH.keys)) if (!/^[A-G](b|#)?$/.test(k.tonic)) err(gens.pitch.__file, `key ${id}: bad tonic`);

// harmony
const H = gens.harmony.data;
const semis = (ivId) => PITCH.intervals[ivId]?.semitones;
const qualityPcs = {};
for (const [id, q] of Object.entries(H.qualities)) {
  for (const iv of q.intervals) if (semis(iv) === undefined) err(gens.harmony.__file, `quality ${id}: unknown interval ${iv}`);
  qualityPcs[id] = new Set(q.intervals.map((iv) => semis(iv) % 12));
  if ((id === 'dom11' || id === 'dom13') && qualityPcs[id].has(4) && qualityPcs[id].has(5))
    err(gens.harmony.__file, `quality ${id}: violates C-24 (major 3rd with natural 11)`);
}
for (const [id, v] of Object.entries(H.voicings)) {
  const pcs = qualityPcs[v.quality];
  if (!pcs) { err(gens.harmony.__file, `voicing ${id}: unknown quality ${v.quality}`); continue; }
  for (const o of v.offsets) if (!pcs.has(((o % 12) + 12) % 12)) err(gens.harmony.__file, `voicing ${id}: offset ${o} not a tone of ${v.quality}`);
  const sorted = [...v.offsets].sort((a, b) => a - b);
  if (sorted.join() !== v.offsets.join()) err(gens.harmony.__file, `voicing ${id}: offsets must ascend`);
  const s = new Set(v.offsets.map((o) => o % 12));
  if (s.has(4) && s.has(5) && ['dom11', 'dom13'].includes(v.quality)) err(gens.harmony.__file, `voicing ${id}: violates C-24`);
}
const RN = /^(b|#)?(VII|VI|V|IV|III|II|I|vii|vi|v|iv|iii|ii|i)(maj7|maj9|7#9|7b9|7sus4|9sus4|ø7|°7|7|9|11|13|6|sus2|sus4)?(\/(b|#)?(VII|VI|V|IV|III|II|I|vii|vi|v|iv|iii|ii|i))?$/;
for (const [id, p] of Object.entries(H.progressions)) {
  if (p.chords.length !== p.bars.length) err(gens.harmony.__file, `progression ${id}: chords/bars length mismatch`);
  for (const c of p.chords) {
    const rn = typeof c === 'string' ? c : c.rn;
    if (!RN.test(rn)) err(gens.harmony.__file, `progression ${id}: bad numeral ${rn}`);
    if (typeof c === 'object' && !DEG.test(c.bass)) err(gens.harmony.__file, `progression ${id}: bad slash bass ${c.bass}`);
  }
}

// rhythm meters + cells
const R = gens.rhythm.data;
for (const [id, c] of Object.entries(R.cells)) {
  const len = { triplet: 3, '16th': 4, '8th': 2 }[c.grid];
  if (!new RegExp(`^[x.>]{${len}}$`).test(c.slots)) err(gens.rhythm.__file, `cell ${id}: slots must be ${len} of [x.>]`);
}
for (const [id, m] of Object.entries(R.meters)) {
  const [num, den] = m.signature.split('|')[0].split('/').map(Number);
  if (m.type !== 'changing') {
    const pulsesPerBar = den === 8 ? num : num; // grouping counted in the pulse unit
    const sum = m.grouping.reduce((a, b) => a + b, 0);
    if (sum !== pulsesPerBar) err(gens.rhythm.__file, `meter ${id}: grouping sums to ${sum}, expected ${pulsesPerBar}`);
    if (m.type === 'irregular' && m.grouping.some((g) => g !== 2 && g !== 3)) err(gens.rhythm.__file, `meter ${id}: C-42 groups must be 2 or 3`);
  }
}

// grooves (C-01..C-06, C-42)
const G = gens.groove.data.patterns;
for (const [id, p] of Object.entries(G)) {
  const f = gens.groove.__file;
  const meter = R.meters[p.meter];
  if (!meter) { err(f, `pattern ${id}: unknown meter ${p.meter}`); continue; }
  const lanes = p.lanes;
  const lens = new Set(Object.values(lanes).map((s) => s.length));
  if (lens.size !== 1) { err(f, `pattern ${id}: lanes have different lengths`); continue; }
  const n = [...lens][0];
  const perPulse = p.grid === '16th' ? 4 : p.grid === 'triplet' ? 3 : 1;
  const pulses = meter.grouping.reduce((a, b) => a + b, 0);
  if (n !== pulses * perPulse) err(f, `pattern ${id}: ${n} steps, expected ${pulses * perPulse}`);
  if (p.style === 'click') continue;
  const hit = (lane, i) => (lanes[lane] || '')[i] === 'x';
  const hits = (lane) => [...(lanes[lane] || '')].flatMap((ch, i) => (ch === 'x' ? [i] : []));
  if (!hit('kick', 0)) err(f, `pattern ${id}: C-03 kick missing on the one`);
  if (meter.type === 'simple' && p.meter === '4-4') {
    const b2 = 1 * perPulse, b3 = 2 * perPulse, b4 = 3 * perPulse;
    if (p.style === 'halftime') {
      if (!hit('snare', b3) || hit('snare', b2) || hit('snare', b4)) err(f, `pattern ${id}: C-02 half-time snare must be on 3 only`);
    } else if (!hit('snare', b2) || !hit('snare', b4)) err(f, `pattern ${id}: C-01 backbeat on 2 and 4 missing`);
  }
  if (meter.type === 'irregular') {
    const lastStart = (pulses - meter.grouping[meter.grouping.length - 1]) * perPulse;
    if (!hit('snare', lastStart)) err(f, `pattern ${id}: C-42 snare must be on the first pulse of the last group (step ${lastStart})`);
  }
  const snareHits = new Set(hits('snare'));
  const ghosts = hits('ghost');
  if (ghosts.some((i) => snareHits.has(i))) err(f, `pattern ${id}: C-04 ghost note on a backbeat slot`);
  if (ghosts.length > 6) err(f, `pattern ${id}: C-04 more than 6 ghost notes`);
  if (hits('open').length > 1) err(f, `pattern ${id}: C-05 more than one open hat`);
  if (hits('open').some((i) => hit('hat', i))) err(f, `pattern ${id}: open and closed hat on the same step`);
  if (p.style === 'shuffle') {
    for (let b = 0; b < pulses; b++) if (hit('hat', b * 3 + 1)) err(f, `pattern ${id}: C-05 shuffle hat on middle triplet`);
  }
  const instruments = new Set(Object.keys(lanes).map((l) => ({ ghost: 'snare', open: 'hat' }[l] || l)));
  if (instruments.size > 4) err(f, `pattern ${id}: C-06 more than 4 layers`);
}

// bass templates (C-10, C-11, C-13 tokens)
const B = gens.bass.data.templates;
const BASS_TOKEN = /^(\.|-|x|ca|(b|#)?([1-9]|1[0-3])-?)$/;
for (const [id, t] of Object.entries(B)) {
  const f = gens.bass.__file;
  const tok = t.steps.trim().split(/\s+/);
  if (tok.length !== 16) { err(f, `template ${id}: ${tok.length} steps, expected 16`); continue; }
  for (const k of tok) if (!BASS_TOKEN.test(k)) err(f, `template ${id}: bad token ${k}`);
  const silent = tok.filter((k) => k === '.' || k === '-').length;
  if (silent / 16 < 0.35) err(f, `template ${id}: C-11 only ${silent}/16 silent slots (< 35%)`);
  const anticip = t.tags.includes('anticipation');
  if (!t.continuesChord) {
    if (anticip ? !(tok[0] === '-' && tok[15] === '1') : tok[0] !== '1')
      err(f, `template ${id}: C-10 root must be on the one${anticip ? ' (anticipated: slot 0 "-", slot 15 "1")' : ''}`);
  }
  tok.forEach((k, i) => { if (k === 'ca' && i !== 15) err(f, `template ${id}: C-13 'ca' only on the last 16th`); });
}

// tunings
for (const [id, t] of Object.entries(gens.tuner.data.tunings)) {
  const f = gens.tuner.__file;
  const ms = t.strings.map(midi);
  if (ms.some((m) => m === null)) { err(f, `tuning ${id}: bad note name`); continue; }
  for (let i = 1; i < ms.length; i++) if (ms[i] <= ms[i - 1]) err(f, `tuning ${id}: strings must ascend low to high`);
  const lowHz = 440 * 2 ** ((ms[0] - 69) / 12);
  if (lowHz < 30) err(f, `tuning ${id}: lowest string ${lowHz.toFixed(1)} Hz below tuner range (30 Hz)`);
  const expected = t.instrument === 'guitar' ? 6 : [4, 5];
  if (t.instrument === 'guitar' ? ms.length !== 6 : !expected.includes(ms.length)) err(f, `tuning ${id}: wrong string count`);
}

// composition (EV-01): clefs, ranges, instruments, key signatures, briefs (C-23, C-51, C-52)
if (gens.composition) {
  const C = gens.composition.data;
  const f = gens.composition.__file;
  const LETTERS = 'CDEFGAB';
  const step = (n) => { const m = NOTE.exec(n); return m ? Number(m[3]) * 7 + LETTERS.indexOf(m[1]) : null; }; // diatonic index
  for (const [id, c] of Object.entries(C.clefs)) {
    const l = c.lines.map(step), sp = c.spaces.map(step);
    if (l.length !== 5 || sp.length !== 4 || [...l, ...sp].includes(null)) { err(f, `clef ${id}: needs 5 lines and 4 spaces`); continue; }
    for (let i = 1; i < 5; i++) if (l[i] - l[i - 1] !== 2) err(f, `clef ${id}: lines must be a third apart (${c.lines[i - 1]} → ${c.lines[i]})`);
    for (let i = 0; i < 4; i++) if (sp[i] !== l[i] + 1) err(f, `clef ${id}: space ${c.spaces[i]} is not between ${c.lines[i]} and ${c.lines[i + 1]}`);
  }
  if (C.clefs.treble && C.clefs.bass && (step(C.clefs.treble.lines[0]) - 2 !== step('C4') || step(C.clefs.bass.lines[4]) + 2 !== step('C4')))
    err(f, 'clefs: middle C must sit one ledger line below treble and above bass');
  for (const [id, r] of Object.entries(C.ranges)) {
    if (midi(r.low) === null || midi(r.high) === null || midi(r.low) >= midi(r.high)) err(f, `range ${id}: low must be below high`);
    if (!['treble', 'bass', 'grand'].includes(r.clef)) err(f, `range ${id}: unknown clef ${r.clef}`);
    if (r.clef !== 'grand') { // C-51: at most 3 ledger lines either side; guitar may reach written E3 (open low E)
      const cl = C.clefs[r.clef];
      const below = id.startsWith('guitar') ? step(cl.lines[0]) - step('E3') : 6;
      if (cl && (step(cl.lines[0]) - step(r.low) > below || step(r.high) - step(cl.lines[4]) > 6)) err(f, `range ${id}: C-51 more than 3 ledger lines`);
    }
  }
  for (const [id, ins] of Object.entries(C.instruments)) {
    if (midi(ins.low) === null || midi(ins.high) === null || midi(ins.low) >= midi(ins.high)) err(f, `instrument ${id}: bad range`);
    const expectShift = id === 'guitar' || id === 'bass' ? 12 : 0;
    if (ins.writtenOffset !== expectShift) err(f, `instrument ${id}: C-52 writtenOffset must be ${expectShift}`);
    if (ins.defaultTuning && !gens.tuner.data.tunings[ins.defaultTuning]) err(f, `instrument ${id}: unknown tuning ${ins.defaultTuning}`);
  }
  const SHARPS = ['F#', 'C#', 'G#', 'D#', 'A#', 'E#', 'B#'];
  const FLATS = ['Bb', 'Eb', 'Ab', 'Db', 'Gb', 'Cb', 'Fb'];
  const pc = (n) => ((midi(`${n}4`) % 12) + 12) % 12;
  for (const [tonic, k] of Object.entries(C.keySignatures)) {
    const n = k.sharps || k.flats;
    if (k.sharps && k.flats) err(f, `key ${tonic}: both sharps and flats`);
    const order = k.sharps ? SHARPS : FLATS;
    if (k.accidentals.length !== n || k.accidentals.some((a, i) => a !== order[i])) err(f, `key ${tonic}: accidentals must be the first ${n} of ${order.join(' ')}`);
    if (k.sharps && (pc(k.accidentals[n - 1]) + 1) % 12 !== pc(tonic)) err(f, `key ${tonic}: tonic must be a half step above the last sharp`);
    if (k.flats > 1 && pc(k.accidentals[n - 2]) !== pc(tonic)) err(f, `key ${tonic}: tonic must be the second-to-last flat`);
    if ((pc(tonic) + 9) % 12 !== pc(k.relativeMinor)) err(f, `key ${tonic}: relative minor ${k.relativeMinor} is not a minor third below`);
  }
  for (const [id, b] of Object.entries(C.briefs)) {
    if (!gens.harmony.data.progressions[b.progression]) err(f, `brief ${id}: unknown progression ${b.progression}`);
    if (!PITCH.scales[b.scale]) err(f, `brief ${id}: unknown scale ${b.scale}`);
    if (b.template && !gens.bass.data.templates[b.template]) err(f, `brief ${id}: unknown bass template ${b.template}`);
    for (const c of b.checks) if (!styleIds.has(c)) err(f, `brief ${id}: check ${c} not defined in STYLE_GUIDE.md`);
    if (b.task === 'bassline' && !b.checks.includes('C-10')) err(f, `brief ${id}: bass-line briefs must check C-10`);
    if (b.task === 'riff' && !(b.checks.includes('C-30') && b.checks.includes('C-31'))) err(f, `brief ${id}: riff briefs must check C-30 and C-31`);
    if (b.task === 'riff' && b.bars > 2) err(f, `brief ${id}: C-31 riffs are 1–2 bars`);
  }
}

// ---------- modules / units / lessons ----------
const lessonIds = new Map(); // id -> {file, lesson, unit}
const unitIds = new Map();
const levelIds = new Map();
const pendingLessonPrereqs = [];
const pendingUnitPrereqs = [];
const pendingLevelPrereqs = [];
const checkParams = (file, where, gen, params) => {
  const [ns, gid] = gen.ref.split('.');
  const lib = gens[ns];
  const def = lib?.generators.find((g) => g.id === gid);
  if (!def) { err(file, `${where}: unknown generator ${gen.ref}`); return; }
  for (const [k, v] of Object.entries(gen.params)) {
    const spec = def.params[k];
    if (!spec) { err(file, `${where}: param '${k}' not declared by ${gen.ref}`); continue; }
    const arr = spec.type.endsWith('[]');
    const vals = arr ? v : [v];
    if (arr && !Array.isArray(v)) { err(file, `${where}: param '${k}' must be an array`); continue; }
    if (arr && v.length === 0) err(file, `${where}: param '${k}' is empty`);
    const base = spec.type.replace('[]', '');
    for (const x of vals) {
      const ok = base === 'integer' ? Number.isInteger(x) : base === 'number' ? typeof x === 'number' : base === 'boolean' ? typeof x === 'boolean' : typeof x === 'string';
      if (!ok) { err(file, `${where}: param '${k}' value ${JSON.stringify(x)} is not ${base}`); continue; }
      if (spec.enum && !spec.enum.includes(x)) err(file, `${where}: param '${k}' value ${x} not in ${spec.enum.join('|')}`);
      if (spec.min !== undefined && x < spec.min) err(file, `${where}: param '${k}' ${x} < min ${spec.min}`);
      if (spec.max !== undefined && x > spec.max) err(file, `${where}: param '${k}' ${x} > max ${spec.max}`);
      if (spec.dataRef && !(x in (table(spec.dataRef) || {}))) err(file, `${where}: param '${k}' value ${x} not found in ${spec.dataRef}`);
    }
  }
  for (const [lo, hi] of [['bpmMin', 'bpmMax'], ['lengthMin', 'lengthMax'], ['centsMin', 'centsMax'], ['startBpm', 'endBpm']]) {
    if (gen.params[lo] !== undefined && gen.params[hi] !== undefined && gen.params[lo] > gen.params[hi]) err(file, `${where}: ${lo} > ${hi}`);
  }
  if (['rhythm.cells', 'rhythm.listen_repeat', 'composition.rhythm_notate'].includes(gen.ref) && gen.params.pool) {
    const meter = R.meters[gen.params.meter || '4-4'];
    for (const cid of [...gen.params.pool, ...(gen.params.focus || [])]) {
      const cell = R.cells[cid];
      if (!cell || !meter) continue;
      const okGrid = meter.pulse === 'eighth' ? cell.grid === '8th' : cell.grid !== '8th';
      if (!okGrid) err(file, `${where}: cell ${cid} (${cell.grid}) not allowed in ${meter.pulse}-pulse meter ${gen.params.meter || '4-4'}`);
    }
    for (const cid of gen.params.focus || []) if (!gen.params.pool.includes(cid)) err(file, `${where}: focus cell ${cid} not in pool`);
  }
  if (gen.ref === 'pitch.scale_degree' && gen.params.degrees && gen.params.scale) {
    const sc = PITCH.scales[gen.params.scale];
    for (const d of gen.params.degrees) if (sc && !sc.degrees.includes(d)) err(file, `${where}: degree ${d} not in scale ${gen.params.scale}`);
  }
};

let lessonCount = 0, exerciseCount = 0;
const perModule = {};
for (const m of manifest.modules) {
  const modPath = join(CONTENT, m.path);
  if (!existsSync(modPath)) { err(manifestPath, `module file missing: ${m.path}`); continue; }
  const mod = load(modPath);
  check('module.schema.json', modPath, mod);
  if (mod.id !== m.id) err(modPath, `module id ${mod.id} != manifest ${m.id}`);
  perModule[m.id] = { levels: mod.levels.length, units: 0, lessons: 0, exercises: 0 };
  const orders = new Set();
  for (const lvl of mod.levels) {
    if (orders.has(lvl.order)) err(modPath, `duplicate level order ${lvl.order}`);
    orders.add(lvl.order);
    if (levelIds.has(lvl.id)) err(modPath, `duplicate level id ${lvl.id}`);
    levelIds.set(lvl.id, lvl);
    pendingLevelPrereqs.push([modPath, lvl]);
    let checkpointFound = false;
    for (const uid of lvl.units) {
      const uPath = join(dirname(modPath), 'units', `${uid}.json`);
      if (!existsSync(uPath)) { err(modPath, `unit file missing: units/${uid}.json`); continue; }
      const unit = load(uPath);
      check('unit.schema.json', uPath, unit);
      if (unit.id !== uid) err(uPath, `unit id ${unit.id} != file name ${uid}`);
      if (unit.module !== m.id) err(uPath, `unit module ${unit.module} != ${m.id}`);
      if (unit.level !== lvl.id) err(uPath, `unit level ${unit.level} != ${lvl.id}`);
      if (unitIds.has(uid)) err(uPath, `duplicate unit id`);
      unitIds.set(uid, unit);
      pendingUnitPrereqs.push([uPath, unit]);
      perModule[m.id].units++;
      const lorders = new Set();
      for (const lesson of unit.lessons || []) {
        lessonCount++; perModule[m.id].lessons++;
        if (lessonIds.has(lesson.id)) err(uPath, `duplicate lesson id ${lesson.id}`);
        lessonIds.set(lesson.id, { file: uPath, lesson, unit });
        if (lorders.has(lesson.order)) err(uPath, `${lesson.id}: duplicate order`);
        lorders.add(lesson.order);
        checkSources(uPath, lesson.sources, lesson.id);
        pendingLessonPrereqs.push([uPath, lesson]);
        if (lesson.id === lvl.checkpoint) {
          checkpointFound = true;
          if (!lesson.checkpoint) err(uPath, `${lesson.id}: is the level checkpoint but lacks "checkpoint": true`);
        }
        const exIds = new Set();
        let scored = 0;
        for (const ex of lesson.exercises || []) {
          exerciseCount++; perModule[m.id].exercises++;
          const where = `${lesson.id}/${ex.id}`;
          if (exIds.has(ex.id)) err(uPath, `${where}: duplicate exercise id`);
          exIds.add(ex.id);
          if (ex.type !== 'concept_card') scored++;
          if (ex.generator) checkParams(uPath, where, ex.generator, ex.generator.params);
          for (const code of ex.feedback || []) if (!feedback.messages[code]) err(uPath, `${where}: unknown feedback code ${code}`);
          if (ex.type === 'multiple_choice') {
            const n = (ex.choices || []).filter((c) => c.correct).length;
            if (n !== 1) err(uPath, `${where}: multiple_choice needs exactly one correct choice (found ${n})`);
          }
        }
        if (scored === 0) err(uPath, `${lesson.id}: needs at least one scored exercise`);
      }
    }
    if (!checkpointFound) err(modPath, `level ${lvl.id}: checkpoint lesson ${lvl.checkpoint} not found in its units`);
  }
}
for (const [f, l] of pendingLessonPrereqs) for (const p of l.prerequisites) if (!lessonIds.has(p)) err(f, `${l.id}: unknown prerequisite lesson ${p}`);
for (const [f, u] of pendingUnitPrereqs) for (const p of u.prerequisites) if (!unitIds.has(p)) err(f, `${u.id}: unknown prerequisite unit ${p}`);
for (const [f, l] of pendingLevelPrereqs) for (const p of l.prerequisites) if (!levelIds.has(p)) err(f, `${l.id}: unknown prerequisite level ${p}`);

// prerequisite cycles (lessons)
const visiting = new Set(), done = new Set();
const dfs = (id, stack) => {
  if (done.has(id)) return;
  if (visiting.has(id)) { err(lessonIds.get(id).file, `prerequisite cycle: ${[...stack, id].join(' -> ')}`); return; }
  visiting.add(id);
  for (const p of lessonIds.get(id)?.lesson.prerequisites || []) if (lessonIds.has(p)) dfs(p, [...stack, id]);
  visiting.delete(id); done.add(id);
};
for (const id of lessonIds.keys()) dfs(id, []);

// ---------- banned terms (content only) ----------
const BANNED = [
  'vulfpeck', 'vulf', 'bach', 'mozart', 'beethoven', 'chopin', 'haydn', 'handel', 'vivaldi', 'brahms', 'schubert',
  'sonata', 'symphony', 'sinfonia', 'fugue', 'fuga', 'chorale', 'corale', 'figured bass', 'basso continuo',
  'basso numerato', 'counterpoint', 'contrappunto', 'cantata', 'minuet', 'minuetto', 'concerto', 'orchestra',
  'classical', 'classica', 'classico', 'harpsichord', 'clavicembalo',
];
const bannedRe = new RegExp(`\\b(${BANNED.join('|')})\\b`, 'i');
for (const f of walk(CONTENT).filter((p) => p.endsWith('.json') && !p.includes(`${'/'}schema${'/'}`))) {
  const text = readFileSync(f, 'utf8');
  text.split('\n').forEach((line, i) => {
    const m = bannedRe.exec(line);
    if (m) err(f, `line ${i + 1}: banned term "${m[1]}"`);
  });
}

// ---------- source citations in docs ----------
const docsDir = join(ROOT, 'docs');
for (const f of walk(docsDir).filter((p) => p.endsWith('.md') && !p.endsWith('SOURCES.md'))) {
  const text = readFileSync(f, 'utf8');
  for (const m of text.matchAll(/\[(S\d{2,3}(?:\s*[,–-]\s*S\d{2,3})*)\]/g)) {
    const parts = m[1].split(/\s*,\s*/);
    for (const part of parts) {
      const range = part.split(/\s*[–-]\s*/);
      const ids = range.length === 2
        ? Array.from({ length: Number(range[1].slice(1)) - Number(range[0].slice(1)) + 1 }, (_, i) => `S${String(Number(range[0].slice(1)) + i).padStart(2, '0')}`)
        : [part];
      for (const id of ids) if (!sourceIds.has(id)) err(f, `cites unknown source ${id}`);
    }
  }
}

// ---------- report ----------
if (!quiet) {
  console.log(`content ${manifest.contentVersion} (schema ${manifest.schemaVersion})`);
  for (const [id, s] of Object.entries(perModule)) console.log(`  ${id.padEnd(10)} levels ${s.levels}  units ${s.units}  lessons ${s.lessons}  exercises ${s.exercises}`);
  console.log(`  total lessons ${lessonCount}, exercises ${exerciseCount}, generators ${Object.values(gens).reduce((a, g) => a + g.generators.length, 0)}, feedback codes ${Object.keys(feedback.messages).length}, sources ${sourceIds.size}`);
}
for (const w of warn) console.warn(`WARN ${w}`);
if (errors.length) {
  for (const e of errors) console.error(`ERROR ${e}`);
  console.error(`\nFAIL: ${errors.length} error(s)`);
  process.exit(1);
}
console.log('PASS: all content valid');
